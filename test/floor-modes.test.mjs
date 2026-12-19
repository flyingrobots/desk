import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { mousePress, testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { parseHandBid } from '../dist/agents.js';
import { openAgents } from '../dist/node-agents.js';
import {
  appendChatMessage,
  bidPromptWithContext,
  MAX_ARGUMENT_PROMPT_BYTES,
  promptWithContext,
  readChatContext,
  searchChatHistory,
} from '../dist/node-chat.js';
import { stageSlots } from '../dist/ui/torus-knot.js';

const execFileAsync = promisify(execFile);

function fakeDraftEngine() {
  let onDraft;
  return {
    subscribeToDraft(handler) {
      onDraft = handler;
      return { dispose() {} };
    },
    dispatch(command) {
      if (command.type === 'prompt.submit') return { type: 'prompt.submitted', text: command.text };
      onDraft({ type: 'draft.changed', text: command.text, revision: 1n });
    },
  };
}

function screenText(runtime, rows = 24) {
  return Array.from({ length: rows }, (_, row) => runtime.frame.getRow(row).map(({ char }) => char).join('')).join('\n');
}

test('parseHandBid distinguishes [HAND] with optional reason from [PASS]', () => {
  assert.deepEqual(parseHandBid('[PASS]'), { hand: false });
  assert.deepEqual(parseHandBid('  [pass] nothing to add '), { hand: false });
  assert.deepEqual(parseHandBid('[HAND] I can check the parser'), { hand: true, reason: 'I can check the parser' });
  assert.deepEqual(parseHandBid('[HAND]'), { hand: true });
});

test('F4 cycles floor modes, shows a Bijou notification, and updates the bottom HUD', async (t) => {
  const ctx = initDefaultContext();
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine()), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(120, 24);
  const bottom = () => runtime.frame.getRow(23).map(({ char }) => char).join('');
  assert.equal(runtime.model.floorMode, 'bid');
  assert.match(bottom(), /F4 Bid/u);

  const expected = [
    ['parallel', /F4 Parallel/u, /Floor: Parallel queue/u],
    ['call', /F4 Call/u, /Floor: Call on hand/u],
    ['rotation', /F4 Rotate/u, /Floor: Turn-taking/u],
    ['bid', /F4 Bid/u, /Floor: Bid & call/u],
  ];
  for (const [mode, hudPattern, toastPattern] of expected) {
    await runtime.press('\x1b[14~');
    await runtime.pulse(0.25);
    assert.equal(runtime.model.floorMode, mode);
    assert.match(bottom(), hudPattern);
    assert.match(screenText(runtime), toastPattern);
  }
});

test('Bid & call mode lets agents raise hands, speak sequentially, chime in, and stop at the safety cap', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const spoken = [];
  const bidRounds = [];
  let roundCount = 0;
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    bid(profile) {
      const round = ++roundCount;
      bidRounds.push({ id: profile.id, round });
      return {
        promise: Promise.resolve({ hand: true, reason: 'Chime in' }),
        dispose() {},
      };
    },
    start(profile, _prompt, emit, priorTurn) {
      const turnId = priorTurn ?? 'turn-1';
      spoken.push({ id: profile.id, priorTurn });
      emit({ type: 'agent.ended', response: `Reply from ${profile.id}` });
      return { turnId, dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'ihello\r') await runtime.press(key);
  await runtime.settle();
  for (let i = 0; i < 10; i += 1) {
    await runtime.pulse(4);
    await runtime.settle();
  }
  // Open-floor safety cap bounds agent-to-agent follow-ups to 6 replies per user prompt.
  assert.equal(spoken.length, 6);
  assert.ok(bidRounds.length >= 2);
});

test('Parallel queue mode drafts all agents at once and skips [PASS] replies', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy', 'local'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const started = [];
  const pending = new Map();
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    start(profile, _prompt, emit) {
      started.push(profile.id);
      pending.set(profile.id, emit);
      return { turnId: 'parallel-1', dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  await runtime.press('\x1b[14~');
  assert.equal(runtime.model.floorMode, 'parallel');

  for (const key of 'ihello\r') await runtime.press(key);
  await runtime.settle();
  assert.deepEqual(started, ['codex', 'agy', 'local']);

  pending.get('agy')({ type: 'agent.ended', declined: true });
  pending.get('codex')({ type: 'agent.ended', response: 'First ready.' });
  pending.get('local')({ type: 'agent.ended', response: 'Second ready.' });
  await runtime.settle();
  assert.match(screenText(runtime), /\[AI\] codex/u);
  assert.deepEqual(runtime.model.raisedHands, ['local']);

  await runtime.pulse(6);
  await runtime.settle();
  assert.match(screenText(runtime), /\[AI\] local/u);
  assert.deepEqual(runtime.model.raisedHands, []);
});

test('Call on hand mode shows raised hands on stage and lets the user click a slot to call on an agent', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const called = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    bid(profile) {
      return {
        promise: Promise.resolve({ hand: profile.id === 'agy' }),
        dispose() {},
      };
    },
    start(profile, _prompt, emit) {
      called.push(profile.id);
      emit({ type: 'agent.ended', response: 'Called on!' });
      return { turnId: 'call-1', dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  await runtime.press('\x1b[14~');
  await runtime.press('\x1b[14~');
  assert.equal(runtime.model.floorMode, 'call');

  for (const key of 'ihello\r') await runtime.press(key);
  await runtime.settle();
  assert.deepEqual(runtime.model.raisedHands, ['agy']);
  assert.deepEqual(called, []);
  assert.match(screenText(runtime), /✋/u);

  const agySlot = stageSlots(100, 24, 2)[1];
  await runtime.step(mousePress('left', agySlot.left + 2, agySlot.top + 1));
  await runtime.settle();
  assert.deepEqual(called, ['agy']);
  assert.match(screenText(runtime), /Called on!/u);
});

test('Full chat history is preserved and DESK_CHAT_SEARCH returns matching entries to the agent', async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-chat-search-'));
  const config = join(root, 'agents.json');
  const log = join(root, 'chat.jsonl');
  const previousConfig = process.env.DESK_AGENTS_CONFIG;
  const previousLog = process.env.DESK_CHAT_LOG;
  const previousState = process.env.XDG_STATE_HOME;
  process.env.DESK_AGENTS_CONFIG = config;
  process.env.DESK_CHAT_LOG = log;
  process.env.XDG_STATE_HOME = root;
  t.after(async () => {
    if (previousState === undefined) delete process.env.XDG_STATE_HOME;
    else process.env.XDG_STATE_HOME = previousState;
    if (previousConfig === undefined) delete process.env.DESK_AGENTS_CONFIG;
    else process.env.DESK_AGENTS_CONFIG = previousConfig;
    if (previousLog === undefined) delete process.env.DESK_CHAT_LOG;
    else process.env.DESK_CHAT_LOG = previousLog;
    await rm(root, { recursive: true, force: true });
  });

  for (let i = 0; i < 25; i += 1) {
    await appendChatMessage(log, {
      turn: `t-${i}`,
      role: i % 2 === 0 ? 'user' : 'assistant',
      agent: i % 2 === 0 ? 'codex' : 'agy',
      text: i === 3 ? 'Secret launch code: nebula-42' : `Message ${i}`,
    });
  }
  const all = await readChatContext(log);
  assert.equal(all.length, 25);
  const hits = await searchChatHistory(log, { query: 'nebula', agent: 'agy' });
  assert.equal(hits.length, 1);
  assert.match(hits[0].text, /nebula-42/u);

  const script = [
    'let input = "";',
    'process.stdin.on("data", chunk => input += chunk);',
    'process.stdin.on("end", () => {',
    '  if (!input.includes("DESK_CHAT_SEARCH_RESULT")) {',
    '    process.stdout.write("DESK_CHAT_SEARCH " + JSON.stringify({ query: "nebula" }));',
    '  } else {',
    '    const marker = "DESK_CHAT_SEARCH_RESULT ";',
    '    const idx = input.indexOf(marker);',
    '    const jsonLine = input.slice(idx + marker.length).split("\\n")[0];',
    '    const data = JSON.parse(jsonLine);',
    '    process.stdout.write("Found: " + data.matches[0].text);',
    '  }',
    '});',
  ].join('\n');
  await writeFile(config, JSON.stringify({ agents: [{ id: 'searcher', command: process.execPath, args: ['-e', script] }] }));
  const agents = await openAgents();
  const profile = agents.profiles.find(({ id }) => id === 'searcher');
  const ended = await new Promise((resolve) => {
    agents.start(profile, 'Find the nebula code', (event) => {
      if (event.type === 'agent.ended') resolve(event);
    });
  });
  assert.equal(ended.error, undefined);
  assert.equal(ended.response, 'Found: Secret launch code: nebula-42');
});

test('Bid & call enforces MAX_OPEN_FLOOR_REPLIES even when three agents leave extra raised hands', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy', 'local'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const spoken = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    bid() {
      return { promise: Promise.resolve({ hand: true }), dispose() {} };
    },
    start(profile, _prompt, emit, priorTurn) {
      spoken.push(profile.id);
      emit({ type: 'agent.ended', response: `Reply ${spoken.length}` });
      return { turnId: priorTurn ?? 'turn-3-agents', dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'ihello\r') await runtime.press(key);
  await runtime.settle();
  for (let i = 0; i < 12; i += 1) {
    await runtime.pulse(4);
    await runtime.settle();
  }
  assert.equal(spoken.length, 6);
  assert.deepEqual(runtime.model.raisedHands, []);
});

test('Switching away from Parallel via F4 clears pending parallelQueue so Turn-taking does not stall', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const pending = new Map();
  const started = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    start(profile, prompt, emit) {
      started.push({ id: profile.id, prompt });
      if (prompt === 'first') {
        pending.set(profile.id, emit);
      } else {
        emit({ type: 'agent.ended', response: 'Second turn reply' });
      }
      return { turnId: `turn-${started.length}`, dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  await runtime.press('\x1b[14~');
  assert.equal(runtime.model.floorMode, 'parallel');

  for (const key of 'ifirst\r') await runtime.press(key);
  await runtime.settle();
  pending.get('codex')({ type: 'agent.ended', response: 'First ready' });
  pending.get('agy')({ type: 'agent.ended', response: 'Queued second ready' });
  await runtime.settle();
  assert.deepEqual(runtime.model.raisedHands, ['agy']);

  // Cycle F4 twice: parallel -> call -> rotation
  await runtime.press('\x1b[14~');
  await runtime.press('\x1b[14~');
  assert.equal(runtime.model.floorMode, 'rotation');
  assert.deepEqual(runtime.model.raisedHands, []);

  // Wait for flash to expire, then submit a new prompt in rotation mode
  await runtime.pulse(6);
  await runtime.settle();
  for (const key of 'isecond\r') await runtime.press(key);
  await runtime.settle();
  assert.equal(runtime.model.queuedMessages.length, 0);
  assert.ok(started.some((entry) => entry.prompt === 'second'));
});

test('Parallel queue mode surfaces agent failures via streams, toast, and error view when all fail', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const pending = new Map();
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    start(profile, _prompt, emit) {
      pending.set(profile.id, emit);
      return { turnId: 'parallel-err', dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  await runtime.press('\x1b[14~');
  assert.equal(runtime.model.floorMode, 'parallel');

  for (const key of 'ihello\r') await runtime.press(key);
  await runtime.settle();
  pending.get('codex')({ type: 'agent.ended', error: 'codex endpoint unreachable' });
  pending.get('agy')({ type: 'agent.ended', error: 'agy endpoint unreachable' });
  await runtime.settle();

  assert.match(runtime.model.project.streams.get('codex') ?? '', /codex endpoint unreachable/u);
  assert.match(runtime.model.project.streams.get('agy') ?? '', /agy endpoint unreachable/u);
  assert.equal((runtime.model.project.streams.get('codex') ?? '').split('codex endpoint unreachable').length - 1, 1);
  assert.equal((runtime.model.project.streams.get('agy') ?? '').split('agy endpoint unreachable').length - 1, 1);
  assert.equal(runtime.model.view, 'agent-output');
  assert.equal(runtime.model.agentRun?.error, 'agy endpoint unreachable');
});

test('Bid & Call modes persist user turn before bidding even if all agents pass', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const recorded = [];
  const bidPriorTurns = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    async recordUserTurn(prompt) {
      recorded.push(prompt);
      return 'persisted-turn-1';
    },
    bid(_profile, _prompt, priorTurn) {
      bidPriorTurns.push(priorTurn);
      return { promise: Promise.resolve({ hand: false }), dispose() {} };
    },
    start() {
      throw new Error('should not start when all agents pass');
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'iunanswered prompt\r') await runtime.press(key);
  await runtime.settle();
  assert.deepEqual(recorded, ['unanswered prompt']);
  assert.deepEqual(bidPriorTurns, ['persisted-turn-1', 'persisted-turn-1']);
});

test('Ctrl+X still stops active work while F9 project editor is focused', async (t) => {
  const ctx = initDefaultContext();
  let disposed = false;
  const project = {
    async read() { return { files: [], history: [], ticks: [] }; },
    async contribute() { return { files: [], history: [], ticks: [] }; },
  };
  const openJim = () => ({
    key() {},
    draw() { return []; },
    resize() {},
    dispose() {},
  });
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles: [{ id: 'codex', command: 'codex', args: [], input: 'stdin' }],
    defaultAgent: 'codex',
    project,
    start() {
      return { turnId: 'run-1', dispose() { disposed = true; } };
    },
  }, [], undefined, 0, undefined, undefined, undefined, openJim), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  // Switch to rotation mode and start an agent run that stays running
  await runtime.press('\x1b[14~');
  await runtime.press('\x1b[14~');
  await runtime.press('\x1b[14~');
  for (const key of 'ihello\r') await runtime.press(key);
  await runtime.settle();
  assert.equal(runtime.model.agentRun?.running, true);

  // Open F9 project editor
  await runtime.press('\x1b[20~');
  await runtime.settle();
  assert.equal(runtime.model.focus.active, 'jim');

  // Ctrl+X must cancel the active agent run even while focused in Jim
  await runtime.press('\x18');
  await runtime.settle();
  assert.equal(disposed, true);
  assert.equal(runtime.model.agentRun?.running, false);
  assert.equal(runtime.model.agentRun?.error, 'Stopped');
});

test('DESK_CHAT_SEARCH follow-up invocations are captured with their actual prompt and output', async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-search-capture-'));
  const config = join(root, 'agents.json');
  const log = join(root, 'chat.jsonl');
  const previousConfig = process.env.DESK_AGENTS_CONFIG;
  const previousLog = process.env.DESK_CHAT_LOG;
  const previousState = process.env.XDG_STATE_HOME;
  process.env.DESK_AGENTS_CONFIG = config;
  process.env.DESK_CHAT_LOG = log;
  process.env.XDG_STATE_HOME = root;
  t.after(async () => {
    if (previousState === undefined) delete process.env.XDG_STATE_HOME;
    else process.env.XDG_STATE_HOME = previousState;
    if (previousConfig === undefined) delete process.env.DESK_AGENTS_CONFIG;
    else process.env.DESK_AGENTS_CONFIG = previousConfig;
    if (previousLog === undefined) delete process.env.DESK_CHAT_LOG;
    else process.env.DESK_CHAT_LOG = previousLog;
    await rm(root, { recursive: true, force: true });
  });

  await appendChatMessage(log, { turn: 't-0', role: 'assistant', agent: 'agy', text: 'Signal word: pulsar-7' });
  const script = [
    'let input = "";',
    'process.stdin.on("data", chunk => input += chunk);',
    'process.stdin.on("end", () => {',
    '  if (!input.includes("DESK_CHAT_SEARCH_RESULT")) {',
    '    process.stdout.write("DESK_CHAT_SEARCH " + JSON.stringify({ query: "pulsar" }));',
    '  } else {',
    '    process.stdout.write("Answer: pulsar-7");',
    '  }',
    '});',
  ].join('\n');
  await writeFile(config, JSON.stringify({ agents: [{ id: 'searcher', command: process.execPath, args: ['-e', script] }] }));

  const captured = [];
  const agents = await openAgents((attempt) => {
    const record = { id: attempt.id, turn: attempt.turn, prompt: attempt.prompt.toString('utf8'), stdout: '', ended: undefined };
    captured.push(record);
    return {
      stdout(bytes) { record.stdout += bytes.toString('utf8'); },
      stderr() {},
      ended(result) { record.ended = result; },
    };
  });
  const profile = agents.profiles.find(({ id }) => id === 'searcher');
  const ended = await new Promise((resolve) => {
    agents.start(profile, 'Find pulsar', (event) => {
      if (event.type === 'agent.ended') resolve(event);
    });
  });
  assert.equal(ended.error, undefined);
  assert.equal(ended.response, 'Answer: pulsar-7');
  assert.equal(captured.length, 2);
  assert.equal(captured[0].turn, captured[1].turn);
  assert.notEqual(captured[0].id, captured[1].id);
  assert.match(captured[0].stdout, /^DESK_CHAT_SEARCH /u);
  assert.match(captured[1].prompt, /DESK_CHAT_SEARCH_RESULT /u);
  assert.equal(captured[1].stdout, 'Answer: pulsar-7');
  assert.equal(captured[0].ended?.code, 0);
  assert.equal(captured[1].ended?.code, 0);
});

test('DESK_CHAT_SEARCH rejects a third search instead of falling through as a normal reply', async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-search-limit-'));
  const config = join(root, 'agents.json');
  const log = join(root, 'chat.jsonl');
  const previousConfig = process.env.DESK_AGENTS_CONFIG;
  const previousLog = process.env.DESK_CHAT_LOG;
  const previousState = process.env.XDG_STATE_HOME;
  process.env.DESK_AGENTS_CONFIG = config;
  process.env.DESK_CHAT_LOG = log;
  process.env.XDG_STATE_HOME = root;
  t.after(async () => {
    if (previousState === undefined) delete process.env.XDG_STATE_HOME;
    else process.env.XDG_STATE_HOME = previousState;
    if (previousConfig === undefined) delete process.env.DESK_AGENTS_CONFIG;
    else process.env.DESK_AGENTS_CONFIG = previousConfig;
    if (previousLog === undefined) delete process.env.DESK_CHAT_LOG;
    else process.env.DESK_CHAT_LOG = previousLog;
    await rm(root, { recursive: true, force: true });
  });

  const script = 'process.stdin.resume(); process.stdin.on("end", () => process.stdout.write(\'DESK_CHAT_SEARCH {"query":"loop"}\'));';
  await writeFile(config, JSON.stringify({ agents: [{ id: 'looper', command: process.execPath, args: ['-e', script] }] }));

  let invocations = 0;
  const agents = await openAgents(() => {
    invocations += 1;
    return { stdout() {}, stderr() {}, ended() {} };
  });
  const profile = agents.profiles.find(({ id }) => id === 'looper');
  const ended = await new Promise((resolve) => {
    agents.start(profile, 'Search forever', (event) => {
      if (event.type === 'agent.ended') resolve(event);
    });
  });
  assert.match(ended.error ?? '', /2-search/u);
  assert.equal(invocations, 3);
  const history = await readChatContext(log);
  assert.ok(history.every((entry) => !entry.text.startsWith('DESK_CHAT_SEARCH')));
});

test('Call on hand cancels active speech before starting the next manually called speaker', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const speechCalls = [];
  const speech = {
    engines: ['test-voice'],
    canInstallKokoro: false,
    speak(source, text, _engine, signal, level, caption) {
      let finish;
      const entry = { source, text, signal, caption, level, done: () => finish() };
      speechCalls.push(entry);
      return new Promise((resolve) => {
        finish = resolve;
        signal.addEventListener('abort', () => resolve(), { once: true });
      });
    },
  };
  let bidOnce = false;
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    bid(profile) {
      const hand = !bidOnce || profile.id === 'agy';
      return { promise: Promise.resolve({ hand }), dispose() {} };
    },
    start(profile, _prompt, emit) {
      bidOnce = true;
      emit({ type: 'agent.ended', response: `Reply from ${profile.id}` });
      return { turnId: 'call-speech-1', dispose() {} };
    },
  }, [], speech), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  await runtime.press('\x1b[14~');
  await runtime.press('\x1b[14~');
  assert.equal(runtime.model.floorMode, 'call');

  for (const key of 'ihello\r') await runtime.press(key);
  await runtime.settle();
  assert.deepEqual(runtime.model.raisedHands, ['codex', 'agy']);

  // Call on codex (1): codex replies and starts speaking.
  await runtime.press('1');
  await runtime.settle();
  assert.equal(speechCalls.length, 1);
  assert.equal(speechCalls[0].source, 'desk-codex');
  assert.equal(speechCalls[0].signal.aborted, false);
  const firstSpeechId = runtime.model.flash?.speechId;
  assert.notEqual(firstSpeechId, undefined);

  // While codex is still speaking, call on agy (now slot 1).
  await runtime.press('1');
  await runtime.settle();
  assert.equal(speechCalls[0].signal.aborted, true);
  assert.equal(speechCalls.length, 2);
  assert.equal(speechCalls[1].source, 'desk-agy');
  assert.equal(speechCalls[1].signal.aborted, false);
  assert.notEqual(runtime.model.flash?.speechId, firstSpeechId);

  // Late caption from codex is ignored; agy caption & completion align.
  speechCalls[0].caption('stale codex caption');
  await runtime.settle();
  assert.equal(runtime.model.flash?.caption, undefined);
  speechCalls[1].caption('Reply from agy');
  await runtime.settle();
  assert.equal(runtime.model.flash?.caption, 'Reply from agy');
  speechCalls[1].done();
  await runtime.settle();
  assert.equal(runtime.model.flash?.speechId, undefined);
});

test('Call on hand clears remaining raised hands after the 6th reply and rejects a 7th call', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy', 'local'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const called = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    bid() {
      return { promise: Promise.resolve({ hand: true }), dispose() {} };
    },
    start(profile, _prompt, emit, priorTurn) {
      called.push(profile.id);
      emit({ type: 'agent.ended', response: `Reply ${called.length}` });
      return { turnId: priorTurn ?? 'call-cap-turn', dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  await runtime.press('\x1b[14~');
  await runtime.press('\x1b[14~');
  assert.equal(runtime.model.floorMode, 'call');

  for (const key of 'ihello\r') await runtime.press(key);
  await runtime.settle();
  for (let i = 0; i < 6; i += 1) {
    assert.ok(runtime.model.raisedHands.length > 0, `expected raised hands before reply ${i + 1}`);
    await runtime.press('1');
    await runtime.settle();
  }
  assert.equal(called.length, 6);
  assert.deepEqual(runtime.model.raisedHands, []);

  // Neither pressing a number key nor clicking a stage slot can launch a 7th reply.
  await runtime.press('1');
  const slot = stageSlots(100, 24, 3)[0];
  await runtime.step(mousePress('left', slot.left + 2, slot.top + 1));
  await runtime.settle();
  assert.equal(called.length, 6);
});

test('Local preview keeps unaddressed prompts inside Desk across open-floor modes', async (t) => {
  const ctx = initDefaultContext();
  const profiles = [
    { id: 'codex', command: 'codex', args: [], input: 'stdin' },
    { id: 'local', command: '', args: [], input: 'stdin', transport: 'openai', baseUrl: 'http://127.0.0.1:1234/v1' },
  ];
  const bids = [];
  const starts = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    bid(profile) {
      bids.push(profile.id);
      return { promise: Promise.resolve({ hand: true }), dispose() {} };
    },
    start(profile, prompt, emit) {
      starts.push({ id: profile.id, prompt });
      emit({ type: 'agent.ended', response: 'Direct reply' });
      return { turnId: 'direct-1', dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  assert.equal(runtime.model.settings.agent, undefined);

  for (const mode of ['bid', 'parallel', 'call']) {
    assert.equal(runtime.model.floorMode, mode);
    if (runtime.model.editorLayer === undefined) await runtime.press('i');
    for (const key of 'private note\r') await runtime.press(key);
    await runtime.settle();
    assert.equal(runtime.model.flash?.text, 'private note');
    assert.deepEqual(bids, []);
    assert.deepEqual(starts, []);
    await runtime.pulse(5);
    await runtime.press('\x1b[14~');
  }

  // Explicit addressing still overrides Local preview for one prompt.
  if (runtime.model.editorLayer === undefined) await runtime.press('i');
  for (const key of '@codex hello\r') await runtime.press(key);
  await runtime.settle();
  assert.deepEqual(starts, [{ id: 'codex', prompt: 'hello' }]);
});

test('Bid & call mode clears @agent invitations when reaching the 6-reply safety cap', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy', 'local'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const spoken = [];
  const nextSpeaker = ['codex', 'agy', 'local', 'codex', 'agy', 'codex'];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    bid(profile) {
      const wantHand = profile.id === nextSpeaker[spoken.length];
      return {
        promise: Promise.resolve(wantHand ? { hand: true, reason: 'Chime in' } : { hand: false }),
        dispose() {},
      };
    },
    start(profile, _prompt, emit, priorTurn) {
      const turnId = priorTurn ?? 'turn-1';
      spoken.push(profile.id);
      const isSixthByFirst = spoken.length === 6 && profile.id === 'codex';
      const response = isSixthByFirst ? 'Final point\n@agy' : `Reply ${spoken.length} from ${profile.id}`;
      emit({ type: 'agent.ended', response });
      return { turnId, dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'ihello\r') await runtime.press(key);
  await runtime.settle();
  for (let i = 0; i < 12; i += 1) {
    await runtime.pulse(4);
    await runtime.settle();
  }
  assert.equal(spoken.length, 6);
  assert.equal(spoken[5], 'codex');
});

test('Parallel queue mode does not stall when Agents.start completes synchronously', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const prompts = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    start(profile, prompt, emit) {
      prompts.push({ id: profile.id, prompt });
      emit({ type: 'agent.ended', response: `${profile.id}:${prompt}` });
      return { turnId: `sync-${prompts.length}`, dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  await runtime.press('\x1b[14~');
  assert.equal(runtime.model.floorMode, 'parallel');

  for (const key of 'ifirst\r') await runtime.press(key);
  await runtime.settle();
  await runtime.pulse(6);
  await runtime.settle();
  await runtime.pulse(6);
  await runtime.settle();

  for (const key of 'isecond\r') await runtime.press(key);
  await runtime.settle();
  assert.equal(runtime.model.queuedMessages.length, 0);
  assert.ok(prompts.some((entry) => entry.prompt === 'second'));
});

test('Bid failures stay distinct from deliberate passes and surface in Desk', async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-bid-error-'));
  const config = join(root, 'agents.json');
  const log = join(root, 'chat.jsonl');
  const previousConfig = process.env.DESK_AGENTS_CONFIG;
  const previousLog = process.env.DESK_CHAT_LOG;
  const previousState = process.env.XDG_STATE_HOME;
  process.env.DESK_AGENTS_CONFIG = config;
  process.env.DESK_CHAT_LOG = log;
  process.env.XDG_STATE_HOME = root;
  t.after(async () => {
    if (previousState === undefined) delete process.env.XDG_STATE_HOME;
    else process.env.XDG_STATE_HOME = previousState;
    if (previousConfig === undefined) delete process.env.DESK_AGENTS_CONFIG;
    else process.env.DESK_AGENTS_CONFIG = previousConfig;
    if (previousLog === undefined) delete process.env.DESK_CHAT_LOG;
    else process.env.DESK_CHAT_LOG = previousLog;
    await rm(root, { recursive: true, force: true });
  });

  await writeFile(config, JSON.stringify({
    agents: [
      { id: 'broken', command: '/nonexistent-desk-binary-xyz', args: [] },
      { id: 'passer', command: process.execPath, args: ['-e', 'process.stdin.resume(); process.stdin.on("end", () => process.stdout.write("[PASS]"))'] },
      { id: 'slow', command: process.execPath, args: ['-e', 'setTimeout(() => {}, 10000)'] },
    ],
  }));
  const loaded = await openAgents();
  const brokenRes = await loaded.bid(loaded.profiles[0], 'hello').promise;
  assert.equal(brokenRes.hand, false);
  assert.ok(typeof brokenRes.error === 'string' && brokenRes.error.length > 0);

  const passRes = await loaded.bid(loaded.profiles[1], 'hello').promise;
  assert.deepEqual(passRes, { hand: false });

  const slowBid = loaded.bid(loaded.profiles[2], 'hello');
  slowBid.dispose();
  const cancelRes = await slowBid.promise;
  assert.deepEqual(cancelRes, { hand: false });

  // Desk shows failed bidders when all fail instead of silently clearing the exchange.
  const ctx = initDefaultContext();
  const profiles = ['codex', 'local'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    bid(profile) {
      return {
        promise: Promise.resolve({ hand: false, error: `${profile.id} unavailable` }),
        dispose() {},
      };
    },
    start() {
      throw new Error('should not start when all bidders failed');
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'ihello\r') await runtime.press(key);
  await runtime.settle();
  assert.match(runtime.model.project.streams.get('codex') ?? '', /codex unavailable/u);
  assert.match(runtime.model.project.streams.get('local') ?? '', /local unavailable/u);
  assert.equal(runtime.model.view, 'agent-output');
  assert.equal(runtime.model.agentRun?.error, 'local unavailable');
});

test('Context-continuity invoke.mjs records DESK_CHAT_SEARCH follow-ups in separate directories without EEXIST', async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-cc-search-'));
  const evidence = join(root, 'evidence');
  const config = join(root, 'profiles.json');
  const log = join(root, 'chat.jsonl');
  const control = join(root, 'control.json');
  t.after(() => rm(root, { recursive: true, force: true }));

  await appendChatMessage(log, { turn: 't-0', role: 'assistant', agent: 'agy', text: 'Signal word: quasar-9' });
  const script = [
    'let input = "";',
    'process.stdin.on("data", chunk => input += chunk);',
    'process.stdin.on("end", () => {',
    '  if (!input.includes("DESK_CHAT_SEARCH_RESULT")) {',
    '    process.stdout.write("DESK_CHAT_SEARCH " + JSON.stringify({ query: "quasar" }));',
    '  } else {',
    '    process.stdout.write("Answer: quasar-9");',
    '  }',
    '});',
  ].join('\n');
  await writeFile(config, JSON.stringify({
    agents: [{ id: 'searcher', command: process.execPath, args: ['-e', script], input: 'stdin' }],
  }));
  await writeFile(control, JSON.stringify({ scene: 'search-followup', agent: 'searcher', request: 'Find quasar' }));
  await import('node:fs/promises').then(({ mkdir }) => mkdir(evidence, { recursive: true, mode: 0o700 }));

  const worker = fileURLToPath(new URL('../experiments/context-continuity/invoke.mjs', import.meta.url));
  await execFileAsync(process.execPath, [worker, control, evidence], {
    env: { ...process.env, DESK_AGENTS_CONFIG: config, DESK_CHAT_LOG: log, XDG_STATE_HOME: root },
    timeout: 30_000,
  });

  const sha = (bytes) => createHash('sha256').update(bytes).digest('hex');
  const result = JSON.parse(await readFile(join(evidence, 'result.json'), 'utf8'));
  assert.equal(result.error, undefined);
  assert.equal(result.response, 'Answer: quasar-9');

  const initialAttempt = JSON.parse(await readFile(join(evidence, 'attempt.json'), 'utf8'));
  const followupDir = join(evidence, 'followup-1');
  const followupAttempt = JSON.parse(await readFile(join(followupDir, 'attempt.json'), 'utf8'));
  const followupExit = JSON.parse(await readFile(join(followupDir, 'exit.json'), 'utf8'));
  const [initialStdout, followupPrompt, followupStdout, followupHistory] = await Promise.all([
    readFile(join(evidence, 'stdout.bin')),
    readFile(join(followupDir, 'prompt.txt')),
    readFile(join(followupDir, 'stdout.bin')),
    readFile(join(followupDir, 'history-prefix.jsonl')),
  ]);

  assert.equal(initialAttempt.turn, followupAttempt.turn);
  assert.notEqual(initialAttempt.invocation, followupAttempt.invocation);
  assert.match(initialStdout.toString('utf8'), /^DESK_CHAT_SEARCH /u);
  assert.match(followupPrompt.toString('utf8'), /DESK_CHAT_SEARCH_RESULT /u);
  assert.equal(followupStdout.toString('utf8'), 'Answer: quasar-9');
  assert.equal(sha(followupPrompt), followupAttempt.prompt.sha256);
  assert.equal(sha(followupHistory), followupAttempt.history.sha256);
  assert.equal(followupExit.code, 0);
  assert.equal(followupExit.exhausted, false);
});

test('Bid & call honors @earthling handoff and clears remaining raised hands instead of dispatching next speaker', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const spoken = [];
  let allowSecondPrompt = false;
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    bid() {
      return { promise: Promise.resolve({ hand: true }), dispose() {} };
    },
    start(profile, prompt, emit, priorTurn) {
      spoken.push({ id: profile.id, prompt });
      const response = !allowSecondPrompt && profile.id === 'codex'
        ? 'Your call.\n@earthling'
        : `Reply from ${profile.id}`;
      emit({ type: 'agent.ended', response });
      return { turnId: priorTurn ?? `handoff-${spoken.length}`, dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  for (const key of 'ihello\r') await runtime.press(key);
  await runtime.settle();
  assert.deepEqual(spoken, [{ id: 'codex', prompt: 'hello' }]);
  assert.deepEqual(runtime.model.raisedHands, []);

  // Expire the reply flash and verify agy is never dispatched while Earthling owns the turn.
  for (let i = 0; i < 6; i += 1) {
    await runtime.pulse(4);
    await runtime.settle();
  }
  assert.deepEqual(spoken, [{ id: 'codex', prompt: 'hello' }]);
  assert.match(runtime.frame.getRow(23).map(({ char }) => char).join(''), /Next Earthling/u);

  // Submitting a new prompt clears the handoff and resumes normal bidding.
  allowSecondPrompt = true;
  for (const key of 'inext\r') await runtime.press(key);
  await runtime.settle();
  assert.ok(spoken.some((entry) => entry.prompt === 'next'));
});

test('Argument-transport prompts bound multibyte CJK history by UTF-8 bytes while preserving stdin full history', async (t) => {
  const cjk = '漢'.repeat(1800);
  const history = Array.from({ length: 60 }, (_, index) => ({
    turn: `cjk-${index}`,
    role: index % 2 === 0 ? 'user' : 'assistant',
    agent: index % 2 === 0 ? 'earthling' : 'codex',
    text: `entry-${index} ${cjk}`,
  }));

  // Stdin keeps the existing character-bounded full history (all 60 CJK entries fit under 120k chars).
  const stdinPrompt = promptWithContext('Latest', history, 'codex', undefined, true, 'none');
  const stdinPayload = JSON.parse(stdinPrompt.split('\n\n').at(-1));
  assert.equal(stdinPayload.history.length, 60);
  assert.ok(Buffer.byteLength(stdinPrompt, 'utf8') > 300_000);

  // Argument transport bounds the complete assembled prompt to <= MAX_ARGUMENT_PROMPT_BYTES (< Linux 128 KiB MAX_ARG_STRLEN).
  const argPrompt = promptWithContext('Latest', history, 'agy', undefined, true, 'none', MAX_ARGUMENT_PROMPT_BYTES);
  const argBytes = Buffer.byteLength(argPrompt, 'utf8');
  assert.ok(argBytes <= MAX_ARGUMENT_PROMPT_BYTES, `expected <= ${MAX_ARGUMENT_PROMPT_BYTES} bytes, got ${argBytes}`);
  assert.ok(argBytes < 131_072);
  const argPayload = JSON.parse(argPrompt.split('\n\n').at(-1));
  assert.ok(argPayload.history.length > 0 && argPayload.history.length < 60);
  assert.equal(argPayload.omittedMessages, 60 - argPayload.history.length);
  assert.equal(argPayload.totalMessages, 60);
  assert.match(argPayload.history.at(-1).text, /^entry-59 /u);

  const argBidPrompt = bidPromptWithContext('Latest', history, 'agy', MAX_ARGUMENT_PROMPT_BYTES);
  assert.ok(Buffer.byteLength(argBidPrompt, 'utf8') <= MAX_ARGUMENT_PROMPT_BYTES);

  // Even a single oversized multibyte message (> 128 KiB) is dropped for argument transport.
  const huge = [{ turn: 'huge-0', role: 'assistant', agent: 'codex', text: '漢'.repeat(50_000) }];
  const hugeArgPrompt = promptWithContext('Short', huge, 'agy', undefined, true, 'none', MAX_ARGUMENT_PROMPT_BYTES);
  assert.ok(Buffer.byteLength(hugeArgPrompt, 'utf8') <= MAX_ARGUMENT_PROMPT_BYTES);
  const hugePayload = JSON.parse(hugeArgPrompt.split('\n\n').at(-1));
  assert.equal(hugePayload.history.length, 0);
  assert.equal(hugePayload.omittedMessages, 1);

  // Real subprocess spawn with input: 'argument' succeeds and receives a UTF-8 bounded argv prompt.
  const root = await mkdtemp(join(tmpdir(), 'desk-cjk-arg-'));
  const config = join(root, 'agents.json');
  const log = join(root, 'chat.jsonl');
  const previousConfig = process.env.DESK_AGENTS_CONFIG;
  const previousLog = process.env.DESK_CHAT_LOG;
  const previousState = process.env.XDG_STATE_HOME;
  process.env.DESK_AGENTS_CONFIG = config;
  process.env.DESK_CHAT_LOG = log;
  process.env.XDG_STATE_HOME = root;
  t.after(async () => {
    if (previousState === undefined) delete process.env.XDG_STATE_HOME;
    else process.env.XDG_STATE_HOME = previousState;
    if (previousConfig === undefined) delete process.env.DESK_AGENTS_CONFIG;
    else process.env.DESK_AGENTS_CONFIG = previousConfig;
    if (previousLog === undefined) delete process.env.DESK_CHAT_LOG;
    else process.env.DESK_CHAT_LOG = previousLog;
    await rm(root, { recursive: true, force: true });
  });

  await writeFile(log, history.map((entry) => JSON.stringify(entry)).join('\n') + '\n');
  await writeFile(config, JSON.stringify({
    agents: [{
      id: 'cjk-arg',
      command: process.execPath,
      args: ['-e', 'process.stdout.write(String(Buffer.byteLength(process.argv[1], "utf8")))', '--'],
      input: 'argument',
    }],
  }));
  const agents = await openAgents();
  const profile = agents.profiles.find(({ id }) => id === 'cjk-arg');
  const ended = await new Promise((resolve) => {
    agents.start(profile, 'Check CJK bound', (event) => {
      if (event.type === 'agent.ended') resolve(event);
    }, undefined, true);
  });
  assert.equal(ended.error, undefined);
  const receivedBytes = Number(ended.response);
  assert.ok(Number.isFinite(receivedBytes) && receivedBytes > 0 && receivedBytes <= MAX_ARGUMENT_PROMPT_BYTES);
});

test('Bid & call finishes pending raised-hand replies before dispatching a queued prompt', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const starts = [];
  let finishFirst;
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    bid(profile, prompt) {
      const wantHand = (prompt === 'first' && (
        (starts.length === 0 && profile.id === 'codex')
        || (starts.length === 1 && profile.id === 'agy')
      )) || (prompt === 'second' && profile.id === 'codex');
      return {
        promise: Promise.resolve(wantHand ? { hand: true, reason: 'Reply' } : { hand: false }),
        dispose() {},
      };
    },
    start(profile, prompt, emit, priorTurn) {
      starts.push({ id: profile.id, prompt });
      const turnId = priorTurn ?? `turn-${starts.length}`;
      if (starts.length === 1) {
        finishFirst = () => emit({ type: 'agent.ended', response: 'First reply from codex' });
      } else {
        emit({ type: 'agent.ended', response: `Reply to ${prompt} from ${profile.id}` });
      }
      return { turnId, dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  for (const key of 'ifirst\r') await runtime.press(key);
  await runtime.settle();
  await runtime.pulse(4);
  await runtime.settle();
  assert.equal(starts.length, 1);

  // Queue a second prompt while codex is still generating its first reply.
  for (const key of 'isecond\r') await runtime.press(key);
  await runtime.settle();
  assert.equal(runtime.model.queuedMessages.length, 1);

  // Finish codex's reply; agy raises its hand while codex's flash is still visible.
  finishFirst();
  await runtime.settle();
  await runtime.pulse(0.1);
  await runtime.settle();
  assert.deepEqual(runtime.model.raisedHands, ['agy']);
  assert.equal(starts.length, 1);

  // Once the flash expires, agy finishes the first exchange before the queued prompt runs.
  for (let i = 0; i < 6; i += 1) {
    await runtime.pulse(4);
    await runtime.settle();
  }
  assert.equal(starts[0]?.id, 'codex');
  assert.equal(starts[0]?.prompt, 'first');
  assert.equal(starts[1]?.id, 'agy');
  assert.equal(starts[1]?.prompt, 'first');
  assert.equal(starts[2]?.id, 'codex');
  assert.equal(starts[2]?.prompt, 'second');
});

test('Argument-transport DESK_CHAT_SEARCH bounds two searches and rejects oversized queries', async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-arg-search-'));
  const config = join(root, 'agents.json');
  const log = join(root, 'chat.jsonl');
  const countFile = join(root, 'count.txt');
  const previousConfig = process.env.DESK_AGENTS_CONFIG;
  const previousLog = process.env.DESK_CHAT_LOG;
  const previousState = process.env.XDG_STATE_HOME;
  process.env.DESK_AGENTS_CONFIG = config;
  process.env.DESK_CHAT_LOG = log;
  process.env.XDG_STATE_HOME = root;
  t.after(async () => {
    if (previousState === undefined) delete process.env.XDG_STATE_HOME;
    else process.env.XDG_STATE_HOME = previousState;
    if (previousConfig === undefined) delete process.env.DESK_AGENTS_CONFIG;
    else process.env.DESK_AGENTS_CONFIG = previousConfig;
    if (previousLog === undefined) delete process.env.DESK_CHAT_LOG;
    else process.env.DESK_CHAT_LOG = previousLog;
    await rm(root, { recursive: true, force: true });
  });

  // Populate chat log with large searchable entries so the first search consumes nearly all budget.
  const entries = Array.from({ length: 12 }, (_, idx) => ({
    turn: `s-${idx}`,
    role: 'assistant',
    agent: 'codex',
    text: `needle-${idx} ` + 'x'.repeat(18_000),
  }));
  await writeFile(log, entries.map((e) => JSON.stringify(e)).join('\n') + '\n');
  const script = join(root, 'agent.mjs');
  await writeFile(script, `
    import { readFileSync, writeFileSync } from 'node:fs';
    const countPath = ${JSON.stringify(countFile)};
    const n = Number(readFileSync(countPath, 'utf8'));
    writeFileSync(countPath, String(n + 1));
    const bytes = Buffer.byteLength(process.argv[2], 'utf8');
    if (n === 0) process.stdout.write('DESK_CHAT_SEARCH ' + JSON.stringify({ query: 'needle', limit: 12 }));
    else if (n === 1) process.stdout.write('DESK_CHAT_SEARCH ' + JSON.stringify({ query: 'needle-11', limit: 4 }));
    else process.stdout.write('ok:' + bytes);
  `);
  const oversizedScript = join(root, 'oversized.mjs');
  await writeFile(oversizedScript, `
    process.stdout.write('DESK_CHAT_SEARCH ' + JSON.stringify({ query: 'q'.repeat(130_000) }));
  `);
  await writeFile(config, JSON.stringify({
    agents: [
      { id: 'searcher', command: process.execPath, args: [script], input: 'argument' },
      { id: 'huge', command: process.execPath, args: [oversizedScript], input: 'argument' },
    ],
  }));

  await writeFile(countFile, '0');
  const agents = await openAgents();
  const searcher = agents.profiles.find(({ id }) => id === 'searcher');
  const ok = await new Promise((resolve) => {
    agents.start(searcher, 'Find needle', (event) => {
      if (event.type === 'agent.ended') resolve(event);
    }, undefined, true);
  });
  assert.equal(ok.error, undefined);
  assert.match(ok.response, /^ok:\d+$/u);
  assert.ok(Number(ok.response.slice(3)) <= MAX_ARGUMENT_PROMPT_BYTES);

  const huge = agents.profiles.find(({ id }) => id === 'huge');
  const rejected = await new Promise((resolve) => {
    agents.start(huge, 'Huge query', (event) => {
      if (event.type === 'agent.ended') resolve(event);
    }, undefined, true);
  });
  assert.match(rejected.error ?? '', /prompt budget/u);
});

test('Bid & call stops rebidding once called agents decline with [PASS] and drains queued prompts', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  let bidCalls = 0;
  const starts = [];
  let finishFirst;
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    bid(profile, prompt) {
      bidCalls += 1;
      const wantHand = prompt === 'first' || profile.id === 'codex';
      return {
        promise: Promise.resolve(wantHand ? { hand: true, reason: 'Maybe' } : { hand: false }),
        dispose() {},
      };
    },
    start(profile, prompt, emit, priorTurn) {
      starts.push({ id: profile.id, prompt });
      const turnId = priorTurn ?? `turn-${starts.length}`;
      if (prompt === 'first' && starts.length === 1) {
        finishFirst = () => emit({ type: 'agent.ended', declined: true });
      } else if (prompt === 'first') {
        emit({ type: 'agent.ended', declined: true });
      } else {
        emit({ type: 'agent.ended', response: `Answered ${prompt}` });
      }
      return { turnId, dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  for (const key of 'ifirst\r') await runtime.press(key);
  await runtime.settle();
  await runtime.pulse(0.1);
  await runtime.settle();
  assert.equal(starts.length, 1);

  for (const key of 'isecond\r') await runtime.press(key);
  await runtime.settle();
  assert.equal(runtime.model.queuedMessages.length, 1);

  finishFirst();
  for (let i = 0; i < 6; i += 1) {
    await runtime.pulse(0.2);
    await runtime.settle();
  }
  // Each agent was called at most once for 'first' despite declining, then 'second' ran.
  assert.deepEqual(
    starts.filter(({ prompt }) => prompt === 'first').map(({ id }) => id),
    ['codex', 'agy'],
  );
  assert.ok(starts.some(({ prompt }) => prompt === 'second'));
  assert.ok(bidCalls <= 6);
});

test('Explicit @agent addressing in Bid mode stays solo and does not broadcast to other bidders', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy', 'local'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const bids = [];
  const starts = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    bid(profile, prompt) {
      bids.push({ id: profile.id, prompt });
      return { promise: Promise.resolve({ hand: true, reason: 'Ready' }), dispose() {} };
    },
    start(profile, prompt, emit, priorTurn) {
      starts.push({ id: profile.id, prompt });
      emit({ type: 'agent.ended', response: `Solo reply from ${profile.id}` });
      return { turnId: priorTurn ?? `turn-${starts.length}`, dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  assert.equal(runtime.model.floorMode, 'bid');

  for (const key of 'i@codex Explain this\r') await runtime.press(key);
  await runtime.settle();
  await runtime.pulse(4);
  await runtime.settle();

  assert.deepEqual(starts, [{ id: 'codex', prompt: 'Explain this' }]);
  assert.deepEqual(bids, []);
});

test('Parallel queue renders the last reply flash before dispatching a queued prompt with speech off', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const pending = [];
  const starts = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    start(profile, prompt, emit, priorTurn) {
      starts.push({ id: profile.id, prompt });
      const turnId = priorTurn ?? `turn-${starts.length}`;
      if (prompt === 'first') {
        pending.push({ id: profile.id, emit });
      } else {
        emit({ type: 'agent.ended', response: `Second from ${profile.id}` });
      }
      return { turnId, dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  // Switch from Bid -> Parallel via F4.
  await runtime.press('\x1bOS');
  await runtime.settle();
  assert.equal(runtime.model.floorMode, 'parallel');

  for (const key of 'ifirst\r') await runtime.press(key);
  await runtime.settle();
  assert.equal(pending.length, 2);

  // Queue a second prompt while both parallel workers are still running.
  for (const key of 'isecond\r') await runtime.press(key);
  await runtime.settle();
  assert.equal(runtime.model.queuedMessages.length, 1);

  // Both parallel workers finish; codex presents immediately and agy queues.
  pending[0].emit({ type: 'agent.ended', response: 'First reply from codex' });
  pending[1].emit({ type: 'agent.ended', response: 'Last reply from agy' });
  await runtime.settle();
  assert.match(runtime.model.flash?.text ?? '', /First reply from codex/u);

  // Expire codex's flash: agy's flash must appear on screen before 'second' dispatches.
  await runtime.pulse(5);
  await runtime.settle();
  assert.match(runtime.model.flash?.text ?? '', /Last reply from agy/u);
  assert.equal(starts.some(({ prompt }) => prompt === 'second'), false);

  // Expire agy's flash: now the queued prompt dispatches.
  await runtime.pulse(5);
  await runtime.settle();
  assert.equal(starts.some(({ prompt }) => prompt === 'second'), true);
});
