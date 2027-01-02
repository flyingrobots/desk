import { openHumanRoom } from './human-room.mjs';
import { fakeRoomReceipts, fakeTurnRecorder, pulseRoom } from './turn-recorder.mjs';
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { channel } from 'node:diagnostics_channel';
import { createHash } from 'node:crypto';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { mousePress, testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp, submitChatDraft } from '../dist/desk-app.js';
import { openEchoDraftEngine } from '../dist/echo-draft-engine.js';
import bindings from '../target/desk-echo/index.cjs';
import { createDeskApplication, enterChatRoom } from '../dist/desk-application.js';
import genesis from '../src/room-genesis.json' with { type: 'json' };
import { parseFloorBid } from '../dist/agents.js';
import { GroupChatRoom, VirtualScheduler } from '../dist/group-chat.js';
import { MAX_BID_UNITS, MAX_LINE_BYTES } from '../dist/agent-protocol.js';
import { admitPreparedFloor } from '../dist/room-ledger.js';
import { openAgents } from '../dist/node-agents.js';
import {
  appendChatMessage,
  bidPromptWithContext,
  MAX_ARGUMENT_PROMPT_BYTES,
  promptWithContext,
  readChatContext,
  searchChatHistory,
} from '../dist/node-chat.js';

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

test('parseFloorBid distinguishes numeric [BID] scores with optional reason from [PASS]', () => {
  assert.deepEqual(parseFloorBid('[PASS]'), { pass: true, score: 0 });
  assert.deepEqual(parseFloorBid('  [pass] nothing to add '), { pass: true, score: 0 });
  assert.deepEqual(parseFloorBid('[BID 8] I can check the parser'), {
    pass: false,
    score: 8,
    reason: 'I can check the parser',
  });
  assert.deepEqual(parseFloorBid('[BID 7]'), { pass: false, score: 7 });
});

test('F4 is retired and the bottom HUD shows active typing without F4 or raised-hand badges', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    ...fakeRoomReceipts(),
    recordUserTurn: fakeTurnRecorder(),
    defaultAgent: 'codex',
    async bid(profile) {
      return profile.id === 'codex' ? { pass: false, score: 9 } : { pass: true, score: 0 };
    },
    start() {
      return { turnId: 'hud-1', dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(120, 24);
  const bottom = () => runtime.frame.getRow(23).map(({ char }) => char).join('');
  assert.doesNotMatch(bottom(), /F4 /u);
  assert.doesNotMatch(bottom(), /✋/u);

  // Pressing F4 triggers no mode toast and leaves the unified floor intact.
  await runtime.press('\x1b[14~');
  await pulseRoom(runtime, 0.25);
  assert.doesNotMatch(screenText(runtime), /Floor:/u);

  for (const key of 'ihello\r') await runtime.press(key);
  await pulseRoom(runtime, 1.6);
  assert.match(bottom(), /codex typing…/u);
  assert.match(bottom(), /Ctrl\+X Stop/u);
});

test('Desk TUI bids on each submission and combines superseding turns before generation', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const bidSnapshots = [];
  const starts = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    ...fakeRoomReceipts(),
    recordUserTurn: fakeTurnRecorder(),
    defaultAgent: 'codex',
    async bid(profile, window) {
      bidSnapshots.push({ id: profile.id, texts: window.map((m) => m.text) });
      if (bidSnapshots.length <= 2) return new Promise(() => {});
      return profile.id === 'agy' ? { pass: false, score: 8.5 } : { pass: false, score: 7.5 };
    },
    start(profile, prompt, emit, priorTurn) {
      starts.push({ id: profile.id, prompt });
      emit({ type: 'agent.ended', response: `Bundled answer from ${profile.id}` });
      return { turnId: priorTurn ?? 'bundle-1', dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  for (const key of 'ipart one\r') await runtime.press(key);
  await pulseRoom(runtime, 0.001);
  assert.deepEqual(bidSnapshots.map(b => b.texts), [['part one'], ['part one']]);
  for (const key of 'ipart two\r') await runtime.press(key);
  await pulseRoom(runtime, 0.001);
  assert.equal(bidSnapshots.length, 4);
  assert.deepEqual(bidSnapshots[2]?.texts, ['part one', 'part two']);

  assert.deepEqual(starts, [{ id: 'agy', prompt: 'part one\npart two' }]);
});

test('Desk TUI parallel bidding escalates threshold, applies recency penalty, and stops at MAX_CONSECUTIVE_BOTS = 3', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy', 'local', 'claude'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const spoken = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    ...fakeRoomReceipts(),
    recordUserTurn: fakeTurnRecorder(),
    defaultAgent: 'codex',
    async bid() {
      return { pass: false, score: 10 };
    },
    start(profile, _prompt, emit, priorTurn) {
      spoken.push({ id: profile.id, priorTurn });
      emit({ type: 'agent.ended', response: `Reply from ${profile.id}` });
      return { turnId: priorTurn ?? 'turn-1', dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  for (const key of 'ihello\r') await runtime.press(key);
  // Allow the asynchronous receipts to settle between virtual bid deadlines.
  for (let i = 0; i < 96; i += 1) {
    await pulseRoom(runtime, 0.5);
  }
  // Hard ceiling caps bot-to-bot chains at 3 consecutive replies without human input; recency penalty prevents repeats.
  assert.deepEqual(spoken.map((entry) => entry.id), ['codex', 'agy', 'local']);
  assert.equal(spoken[1]?.priorTurn, 'turn-1');
  assert.equal(spoken[2]?.priorTurn, 'turn-1');
});

test('Desk TUI bot-to-bot 400ms debounce waits for the speaking bot reply flash and TTS to finish', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  let finishSpeech;
  const speech = {
    engines: ['test-voice'],
    canInstallKokoro: false,
    speak(_source, text, _engine, signal, level, caption) {
      caption(text);
      level(0.4);
      return new Promise((resolve) => {
        finishSpeech = resolve;
        signal.addEventListener('abort', resolve, { once: true });
      });
    },
  };
  const spoken = [];
  let bidCount = 0;
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    ...fakeRoomReceipts(),
    recordUserTurn: fakeTurnRecorder(),
    defaultAgent: 'codex',
    async bid(profile) {
      bidCount += 1;
      if (spoken.length === 0) {
        return profile.id === 'codex' ? { pass: false, score: 8 } : { pass: false, score: 7 };
      }
      return profile.id === 'agy' ? { pass: false, score: 9 } : { pass: false, score: 10 };
    },
    start(profile, _prompt, emit, priorTurn) {
      spoken.push(profile.id);
      emit({ type: 'agent.ended', response: `Turn from ${profile.id}` });
      return { turnId: priorTurn ?? 'tts-chain', dispose() {} };
    },
  }, [], speech), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  for (const key of 'iopen topic\r') await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  assert.deepEqual(spoken, ['codex']);
  assert.equal(bidCount, 2);

  // Even after 10 seconds of wall time, bot-to-bot debounce does NOT fire while codex's TTS is still speaking.
  await pulseRoom(runtime, 10);
  assert.equal(bidCount, 2);
  assert.deepEqual(spoken, ['codex']);

  // Finish TTS -> tail flash (PROMPT_FLASH_SECONDS = 2.4s) completes -> 390ms (< 400ms) still waiting -> +20ms (>= 400ms) triggers round 2 bidding!
  finishSpeech();
  await runtime.settle();
  await pulseRoom(runtime, 2.4);
  await pulseRoom(runtime, 0.39);
  assert.equal(bidCount, 2);
  await pulseRoom(runtime, 0.02);
  assert.equal(bidCount, 4);

  assert.deepEqual(spoken, ['codex', 'agy']);
});

test('Desk TUI human message mid-generation aborts active work and drops stale bot reply', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  let firstEmit;
  let firstDisposed = false;
  const starts = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    ...fakeRoomReceipts(),
    recordUserTurn: fakeTurnRecorder(),
    defaultAgent: 'codex',
    async bid(profile) {
      return profile.id === 'codex' ? { pass: false, score: 9 } : { pass: true, score: 0 };
    },
    start(profile, prompt, emit, priorTurn) {
      starts.push({ id: profile.id, prompt });
      if (starts.length === 1) {
        firstEmit = emit;
        return {
          turnId: 'aborted-1',
          dispose() {
            firstDisposed = true;
          },
        };
      }
      emit({ type: 'agent.ended', response: `Fresh: ${prompt}` });
      return { turnId: priorTurn ?? 'fresh-2', dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  for (const key of 'ifirst attempt\r') await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  assert.equal(starts.length, 1);
  assert.equal(runtime.model.agentRun?.running, true);

  // Human interrupts mid-generation.
  for (const key of 'iupdated direction\r') await runtime.press(key);
  assert.equal(firstDisposed, true);
  assert.equal(runtime.model.typingAgent, undefined);

  // Stale completion from the first run is dropped and never flashes on screen.
  firstEmit({ type: 'agent.ended', response: 'STALE OUTPUT' });
  await runtime.settle();
  assert.doesNotMatch(runtime.model.flash?.text ?? '', /STALE OUTPUT/u);

  await pulseRoom(runtime, 4.5);
  assert.equal(starts.length, 2);
  assert.match(runtime.model.flash?.text ?? '', /Fresh:/u);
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

test('Group chat persists user turn before bidding even if all agents pass', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const recorded = [];
  const bidTurnIds = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    ...fakeRoomReceipts(),
    async recordUserTurn(prompt) {
      recorded.push(prompt);
      return 'persisted-turn-1';
    },
    async bid(_profile, window) {
      bidTurnIds.push(window.at(-1)?.turnId);
      return { pass: true, score: 0 };
    },
    start() {
      throw new Error('should not start when all agents pass');
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'iunanswered prompt\r') await runtime.press(key);
  await pulseRoom(runtime, 1.6);
  assert.deepEqual(recorded, ['unanswered prompt']);
  assert.deepEqual(bidTurnIds, ['persisted-turn-1', 'persisted-turn-1']);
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
    recordUserTurn: fakeTurnRecorder(),
    defaultAgent: 'codex',
    project,
    async verifyHumanPost({ submissionId }) { return { submissionId, commitId: 'test' }; },
    async recordRoom(fact) { return fact; },
    async verifyRoomRelease() {},
    async recordPrepared() {},
    start() {
      return { turnId: 'run-1', dispose() { disposed = true; } };
    },
  }, [], undefined, 0, undefined, undefined, undefined, openJim), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'i@codex hello\r') await runtime.press(key);
  await runtime.pulse(4.5);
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

test('Group chat is always active with 1 or 4 agents even when defaultAgent is omitted', async (t) => {
  const ctx = initDefaultContext();
  for (const ids of [['codex'], ['codex', 'agy', 'local', 'claude']]) {
    const profiles = ids.map((id) => ({ id, command: id, args: [], input: 'stdin' }));
    const bids = [];
    const starts = [];
    const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
      profiles,
      ...fakeRoomReceipts(),
      recordUserTurn: fakeTurnRecorder(),
      async bid(profile) {
        bids.push(profile.id);
        return profile.id === ids[ids.length - 1] ? { pass: false, score: 9 } : { pass: false, score: 7.5 };
      },
      start(profile, prompt, emit) {
        starts.push({ id: profile.id, prompt });
        emit({ type: 'agent.ended', response: `Reply from ${profile.id}` });
        return { turnId: 'always-on-1', dispose() {} };
      },
    }), { ctx, pulseFps: false });
    t.after(() => runtime.teardown());
    await runtime.resize(100, 24);

    for (const key of 'ihello room\r') await runtime.press(key);
    await pulseRoom(runtime, 4.5);
    assert.deepEqual(bids, ids);
    assert.deepEqual(starts, [{ id: ids[ids.length - 1], prompt: 'hello room' }]);
  }
});

test('Bid failures stay distinct from deliberate passes, honor AbortSignal, and surface in Desk', async (t) => {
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
      { id: 'scorer', command: process.execPath, args: ['-e', 'process.stdin.resume(); process.stdin.on("end", () => process.stdout.write("[BID 8] parser fix"))'] },
      { id: 'slow', command: process.execPath, args: ['-e', 'setTimeout(() => {}, 10000)'] },
    ],
  }));
  const loaded = await openAgents();
  const sampleWindow = [{ sender: { id: 'earthling', isHuman: true }, text: 'hello' }];

  const brokenRes = await loaded.bid(loaded.profiles[0], sampleWindow);
  assert.equal(brokenRes.pass, true);
  assert.equal(brokenRes.score, 0);
  assert.ok(typeof brokenRes.error === 'string' && brokenRes.error.length > 0);

  const passRes = await loaded.bid(loaded.profiles[1], sampleWindow);
  assert.deepEqual(passRes, { pass: true, score: 0 });

  const scoreRes = await loaded.bid(loaded.profiles[2], sampleWindow);
  assert.deepEqual(scoreRes, { pass: false, score: 8, reason: 'parser fix' });

  const abort = new AbortController();
  const slowPromise = loaded.bid(loaded.profiles[3], sampleWindow, abort.signal);
  setTimeout(() => abort.abort(), 40);
  const cancelRes = await slowPromise;
  assert.deepEqual(cancelRes, { pass: true, score: 0, failure: 'cancelled' });

  // Desk shows failed bidders when all fail instead of silently dropping the failure.
  const ctx = initDefaultContext();
  const profiles = ['codex', 'local'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    ...fakeRoomReceipts(),
    recordUserTurn: fakeTurnRecorder(),
    defaultAgent: 'codex',
    async bid(profile) {
      return { pass: true, score: 0, error: `${profile.id} unavailable` };
    },
    start() {
      throw new Error('should not start when all bidders failed');
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'ihello\r') await runtime.press(key);
  await pulseRoom(runtime, 1.6);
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

test('Group chat honors @earthling handoff and yields the floor until a human speaks again', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const spoken = [];
  let allowSecondPrompt = false;
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    ...fakeRoomReceipts(),
    recordUserTurn: fakeTurnRecorder(),
    defaultAgent: 'codex',
    async bid(profile) {
      return profile.id === 'codex' ? { pass: false, score: 10 } : { pass: false, score: 9.5 };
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
  await pulseRoom(runtime, 4.5);
  assert.deepEqual(spoken, [{ id: 'codex', prompt: 'hello' }]);

  // Expire the reply flash + 400ms bot debounce and verify agy is never dispatched while Earthling owns the turn.
  for (let i = 0; i < 6; i += 1) {
    await pulseRoom(runtime, 4);
  }
  assert.deepEqual(spoken, [{ id: 'codex', prompt: 'hello' }]);

  // Submitting a new human prompt resumes normal bidding.
  allowSecondPrompt = true;
  for (const key of 'inext\r') await runtime.press(key);
  await pulseRoom(runtime, 4.5);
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

  const argBidPrompt = bidPromptWithContext(history, 'agy', MAX_ARGUMENT_PROMPT_BYTES);
  assert.ok(Buffer.byteLength(argBidPrompt, 'utf8') <= MAX_ARGUMENT_PROMPT_BYTES);

  // Even a single oversized multibyte message (> 128 KiB) is dropped for argument transport.
  const huge = [{ turn: 'huge-0', role: 'assistant', agent: 'codex', text: '漢'.repeat(50_000) }];
  const hugeArgPrompt = promptWithContext('Short', huge, 'agy', undefined, true, 'none', MAX_ARGUMENT_PROMPT_BYTES);
  assert.ok(Buffer.byteLength(hugeArgPrompt, 'utf8') <= MAX_ARGUMENT_PROMPT_BYTES);
  const hugePayload = JSON.parse(hugeArgPrompt.split('\n\n').at(-1));
  assert.equal(hugePayload.history.length, 0);
  assert.equal(hugePayload.omittedMessages, 1);

  const hugeArgBid = bidPromptWithContext(huge, 'agy', MAX_ARGUMENT_PROMPT_BYTES);
  assert.ok(Buffer.byteLength(hugeArgBid, 'utf8') <= MAX_ARGUMENT_PROMPT_BYTES);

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

test('Declining with [PASS] during generation leaves the room idle without triggering bot-to-bot follow-ups', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  let bidCalls = 0;
  const starts = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    ...fakeRoomReceipts(),
    recordUserTurn: fakeTurnRecorder(),
    defaultAgent: 'codex',
    async bid(profile) {
      bidCalls += 1;
      return profile.id === 'codex' ? { pass: false, score: 9 } : { pass: false, score: 8.8 };
    },
    start(profile, prompt, emit, priorTurn) {
      starts.push({ id: profile.id, prompt });
      emit({ type: 'agent.ended', declined: true });
      return { turnId: priorTurn ?? 'declined-1', dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  for (const key of 'ifirst\r') await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  await pulseRoom(runtime, 6);
  assert.deepEqual(starts, [{ id: 'codex', prompt: 'first' }]);
  assert.equal(bidCalls, 2);
});

test('Explicit @agent addressing skips bidding on the addressed turn and opens follow-up bidding at escalated threshold', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy', 'local'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const bids = [];
  const starts = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    ...fakeRoomReceipts(),
    recordUserTurn: fakeTurnRecorder(),
    defaultAgent: 'codex',
    async bid(profile) {
      bids.push(profile.id);
      // Score 8 (< escalated threshold 8.5 on consecutive_bot_turns = 1): side-chat stays quiet.
      return { pass: false, score: 8 };
    },
    start(profile, prompt, emit, priorTurn) {
      starts.push({ id: profile.id, prompt });
      emit({ type: 'agent.ended', response: `Solo reply from ${profile.id}` });
      return { turnId: priorTurn ?? `turn-${starts.length}`, dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  // @mention skips bidding for codex's turn.
  for (const key of 'i@codex Explain this\r') await runtime.press(key);
  await pulseRoom(runtime, 0.31);

  assert.deepEqual(starts, [{ id: 'codex', prompt: 'Explain this' }]);
  assert.deepEqual(bids, []);

  // After codex's flash + 400ms bot debounce, follow-up bids of 8 fall below escalated 8.5 threshold.
  for (let i = 0; i < 12; i++) await pulseRoom(runtime, 0.5);
  assert.deepEqual(starts, [{ id: 'codex', prompt: 'Explain this' }]);
  assert.equal(bids.length, 3);
});

test('Ctrl+X cancellation and all-[PASS] rounds do not bleed text or turnIds into later turns, and @both continues after first failure (P-7, P-9)', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  let roundMode = 'normal';
  let codexFailsOnBoth = false;
  const recordedTurns = [];
  const starts = [];

  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    ...fakeRoomReceipts(),
    async recordUserTurn(prompt, _agent, priorTurnId) {
      const id = priorTurnId ?? `turn-${recordedTurns.length + 1}`;
      recordedTurns.push({ prompt, priorTurnId, id });
      return id;
    },
    async bid(profile) {
      if (roundMode === 'all_pass') return { pass: true, score: 0 };
      return profile.id === 'codex' ? { pass: false, score: 9 } : { pass: true, score: 0 };
    },
    start(profile, prompt, emit, priorTurn, required) {
      const turnId = priorTurn ?? `start-${starts.length + 1}`;
      starts.push({ id: profile.id, prompt, priorTurn, required, turnId });
      if (roundMode === 'hang') {
        return { turnId, dispose() {} };
      }
      if (codexFailsOnBoth && profile.id === 'codex') {
        emit({ type: 'agent.ended', error: 'codex process exited 1' });
        return { turnId, dispose() {} };
      }
      emit({ type: 'agent.ended', response: `Reply from ${profile.id}: ${prompt}` });
      return { turnId, dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  // Turn 1: start a slow draft, then cancel with Ctrl+X (\x18).
  roundMode = 'hang';
  for (const key of 'icancelled draft alpha\r') await runtime.press(key);
  await pulseRoom(runtime, 0.5);
  await runtime.press('\x18');
  await runtime.settle();

  // Turn 2: submit a remark where all agents [PASS].
  roundMode = 'all_pass';
  for (const key of 'iunanswered remark beta\r') await runtime.press(key);
  await pulseRoom(runtime, 2.0);
  assert.deepEqual(starts.splice(0).map(s => s.prompt), ['cancelled draft alpha']);

  // Turn 3: submit a fresh question minutes later -> must receive ONLY 'what is 2+2?' under a fresh turnId!
  roundMode = 'normal';
  for (const key of 'iwhat is 2+2?\r') await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  assert.equal(starts.length, 1);
  assert.equal(starts[0].prompt, 'what is 2+2?');
  assert.notEqual(starts[0].priorTurn, recordedTurns[0]?.id);
  assert.notEqual(starts[0].priorTurn, recordedTurns[1]?.id);
  assert.equal(starts[0].priorTurn, recordedTurns[2]?.id);

  // Let flash clear, then submit @both where codex fails -> agy must still run and reply!
  await pulseRoom(runtime, 6.0);
  codexFailsOnBoth = true;
  for (const key of 'i@both status check\r') await runtime.press(key);
  await pulseRoom(runtime, 7.5);
  // The second invitation becomes eligible 400 ms after the first failure.
  await pulseRoom(runtime, 0.5);
  assert.deepEqual(
    starts.slice(1).map((s) => [s.id, s.prompt]),
    [
      ['codex', 'status check'],
      ['agy', 'status check'],
    ],
  );
});

test('mid-debounce /tool resets burst, slow recordUserTurn after Ctrl+X cannot overwrite turnId, pre-dispatch follow-up bundles lines, recordUserTurn EACCES never crashes, and F6 does not clobber active floor stream (P-9r2, P-19, P-20, BP-F-1, BP-F-4)', async (t) => {
  const ctx = initDefaultContext();
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const starts = [];
  const bidWindows = [];
  let failRecord = false;
  let holdNextRecord = false;
  let releaseHeldRecord;
  let holdNextAgentStart = false;
  let activeFloorEmit;
  let recordCounter = 0;

  const unhandled = [];
  const onUnhandled = (err) => { unhandled.push(err); };
  process.on('unhandledRejection', onUnhandled);
  t.after(() => process.off('unhandledRejection', onUnhandled));

  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    defaultAgent: 'codex',
    async toolShelf() {
      return 'shelf listing';
    },
    ...fakeRoomReceipts(),
    async recordUserTurn(prompt, _agent, priorTurnId) {
      if (failRecord) {
        throw Object.assign(new Error('EACCES: chat.jsonl read-only'), { code: 'EACCES' });
      }
      if (holdNextRecord) {
        holdNextRecord = false;
        await new Promise((resolve) => { releaseHeldRecord = resolve; });
        return 'STALE-CANCELLED-TURN';
      }
      recordCounter += 1;
      return priorTurnId ?? `turn-${recordCounter}`;
    },
    async bid(profile, window) {
      if (profile.id === 'codex') bidWindows.push(window.map((w) => ({ text: w.text, turnId: w.turnId })));
      return profile.id === 'codex' ? { pass: false, score: 9 } : { pass: true, score: 0 };
    },
    start(profile, prompt, emit, priorTurn, required) {
      const turnId = priorTurn ?? `start-${starts.length + 1}`;
      starts.push({ id: profile.id, prompt, priorTurn, required, turnId });
      if (prompt.startsWith('/tool')) {
        emit({ type: 'agent.output', text: 'tool result', replace: true });
        emit({ type: 'agent.ended', response: 'tool done', result: true });
        return { turnId, dispose() {} };
      }
      if (holdNextAgentStart) {
        holdNextAgentStart = false;
        activeFloorEmit = emit;
        return { turnId, dispose() {} };
      }
      emit({ type: 'agent.ended', response: `Reply from ${profile.id}: ${prompt}` });
      return { turnId, dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  // 1. BP-F-1 / R-4r2: submit draft, then immediately submit /tool -> cancelled pre-tool draft must NOT bleed into next chat turn!
  for (const key of 'icancelled draft before tool\r') await runtime.press(key);

  for (const key of 'i/tool use check-utf8\r') await runtime.press(key);
  await runtime.settle();
  await runtime.press('\x1b');
  await pulseRoom(runtime, 6.0);

  for (const key of 'iwhat is 2+2?\r') await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  const chatStarts1 = starts.filter((s) => !s.prompt.startsWith('/tool'));
  assert.equal(chatStarts1.length, 1);
  assert.equal(chatStarts1[0].prompt, 'what is 2+2?');
  assert.notEqual(chatStarts1[0].priorTurn, 'turn-1');
  await pulseRoom(runtime, 6.0);

  // 2. BP-F-4a: slow recordUserTurn completing AFTER Ctrl+X must not overwrite currentBurstTurnId on fresh prompt!
  holdNextRecord = true;
  for (const key of 'islow fsync draft\r') await runtime.press(key);
  await pulseRoom(runtime, 0.2);
  await runtime.press('\x18'); // Ctrl+X while recordUserTurn is still awaiting fsync
  await runtime.settle();
  for (const key of 'ifresh prompt after ctrl-x\r') await runtime.press(key);
  releaseHeldRecord?.();
  await pulseRoom(runtime, 4.5);
  const freshStart = starts.at(-1);
  assert.equal(freshStart.prompt, 'fresh prompt after ctrl-x');
  assert.notEqual(freshStart.priorTurn, 'STALE-CANCELLED-TURN');
  await pulseRoom(runtime, 6.0);

  // 3. BP-F-4b: 2nd human line before dispatch bundles BOTH lines for both agents!
  starts.length = 0;
  for (const key of 'i@codex @agy compare Rust and Zig\r') await runtime.press(key);

  for (const key of 'ifocus on memory safety\r') await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  await pulseRoom(runtime, 6.0);
  await pulseRoom(runtime, 4.5);
  assert.deepEqual(
    starts.map((s) => [s.id, s.prompt, s.required]),
    [
      ['codex', 'compare Rust and Zig\nfocus on memory safety', true],
      ['agy', 'compare Rust and Zig\nfocus on memory safety', true],
    ],
  );
  await pulseRoom(runtime, 6.0);

  // A failed admission must leave the draft recoverable, with no inference or unhandled rejection.
  starts.length = 0;
  bidWindows.length = 0;
  failRecord = true;
  for (const key of 'idisk error turn\r') await runtime.press(key);
  await pulseRoom(runtime, 0.5);
  assert.equal(unhandled.length, 0, 'recordUserTurn failure during debounce must not cause unhandledRejection');
  await pulseRoom(runtime, 4.0);
  assert.equal(unhandled.length, 0);
  assert.equal(bidWindows.length, 0, 'a refused post cannot dispatch bids');
  assert.equal(starts.length, 0);
  assert.match(screenText(runtime), /could not save/iu);
  assert.equal(runtime.model.text, 'disk error turn');
  failRecord = false;
  await runtime.press('\r');
  await pulseRoom(runtime, 0.5);
  assert.equal(starts[0].prompt, 'disk error turn');
  await pulseRoom(runtime, 6.0);

  // 5. P-20 / R-20: pressing F6 while floor generation is active must not clobber the active floor stream!
  starts.length = 0;
  holdNextAgentStart = true;
  for (const key of 'i@codex stream live chunks\r') await runtime.press(key);
  await pulseRoom(runtime, 3.5);
  assert.equal(runtime.model.agentRun?.id, 'codex');
  assert.equal(runtime.model.agentRun?.running, true);
  activeFloorEmit({ type: 'agent.output', text: 'chunk-one ' });
  await runtime.settle();
  await runtime.press('\x1b[17~'); // F6 while floor generation is active
  await runtime.settle();
  activeFloorEmit({ type: 'agent.output', text: 'chunk-two' });
  await runtime.settle();
  assert.equal(runtime.model.agentRun?.id, 'codex');
  assert.equal(runtime.model.agentRun?.output, 'chunk-one chunk-two');
  activeFloorEmit({ type: 'agent.ended', response: 'stream finished' });
  await runtime.settle();
  assert.equal(runtime.model.view, 'workspace');
});

test('a room with no recorder cannot start inference', async t => {
  const ctx = initDefaultContext();
  let calls = 0;
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles: [{ id: 'codex', command: 'unused', args: [] }],
    async bid() { calls++; return { pass: true, score: 0 }; },
    start() { calls++; return { dispose() {} }; },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'i@codex hello\r') await runtime.press(key);
  await runtime.pulse(0.5);
  assert.equal(calls, 0);
  assert.equal(runtime.model.text, '@codex hello');
  assert.match(screenText(runtime), /could not save/iu);
});

test('only accepted messages share the turn across a refused submission already followed by another', async t => {
  const ctx = initDefaultContext();
  const pending = Promise.withResolvers();
  const requests = [];
  const calls = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles: [{ id: 'codex', command: 'unused', args: [] }],
    ...fakeRoomReceipts(),
    async recordUserTurn(prompt, agent, prior) {
      requests.push([prompt, prior]);
      if (prompt === 'second') return pending.promise;
      return prior ?? prompt + '-turn';
    },
    start(profile, prompt, emit, turn) { calls.push([prompt, turn]); return { dispose() {} }; },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'ifirst\ri@codex second\ri@codex third\r') await runtime.press(key);
  await runtime.pulse(0.1);
  assert.deepEqual(calls, []);
  pending.reject(Error('refused'));
  await new Promise(resolve => setImmediate(resolve));
  await runtime.pulse(0.1);
  assert.deepEqual(requests, [['first', undefined], ['second', 'first-turn'], ['third', 'first-turn']]);
  assert.deepEqual(calls, [['first\nthird', 'first-turn']]);
});

const humanPosts = state => state.activity.flatMap(({ room }, i) =>
  room?.fact.kind === 'human' ? [{ turn: room.turn, ...room.fact, tick: state.ticks[i].commitId }] : []);

async function chatTitle(t, engine = fakeDraftEngine()) {
  const { agents, ticks, env } = await openHumanRoom(t);
  const releases = [];
  const app = createDeskApplication(initDefaultContext(), {
    boot: async () => ({ engine, agents: {
      ...agents, start: () => releases.push('start'), bid: () => releases.push('bid'),
    } }),
  });
  const [boot, [ready]] = app.init();
  const [title] = app.update(await ready(() => {}, {}), boot);
  const enter = { type: 'key', key: 'enter', ctrl: false, alt: false, shift: false };
  const observed = { project: 'desk', projection: agents.project.chatProjection(env.DESK_CHAT_LOG),
    participant: 'james', ownerEpoch: 1, basis: genesis };
  return { agents, ticks, releases, observed, env, submit: (observation = observed, resume) =>
    enterChatRoom(title, enter, observation, resume) };
}

async function chatDraft(t) {
  const engine = openEchoDraftEngine(bindings);
  t.after(() => engine.dispose());
  const { agents, submit, ticks, releases, env } = await chatTitle(t, engine);
  const entry = await submit();
  let current;
  engine.subscribeToDraft(value => { current = value; });
  const edit = text => engine.dispatch({ type: 'draft.replace', basis: current.basis, text });
  edit('@codex first 🌱');
  const source = current;
  const send = (observed = source, recorder = agents, room = entry) => submitChatDraft(engine, {
    ...recorder, start: () => releases.push('start'), bid: () => releases.push('bid'),
  }, room, observed);
  return { agents, send, source, entry, edit, read: () => current, ticks, releases, env };
}

test('C02 lost acknowledgement and duplicate delivery recover one draft receipt across restart', async t => {
  const { agents, send, source, entry, read, ticks, releases, env } = await chatDraft(t);
  const publish = agents.project.change.bind(agents.project);
  t.mock.method(agents.project, 'change', async (...args) => {
    await publish(...args);
    throw Error('acknowledgement lost');
  });
  const first = await send();
  assert.deepEqual(await send(), first, 'duplicate delivery must return the original receipt');
  assert.equal(read().text, '');
  assert.deepEqual(ticks, [entry.commitId, first.commitId]);
  const cold = await openAgents();
  const replay = await cold.project.read();
  assert.deepEqual(replay, await agents.project.read());
  assert.deepEqual(await send(source, cold), first, 'cold lookup of the same submission');
  const posts = humanPosts(replay);
  assert.equal(posts.length, 1);
  assert.equal(posts[0].text, source.text);
  assert.deepEqual(posts[0].mentions, ['codex']);
  assert.equal(posts[0].submissionId, first.submissionId);
  assert.notEqual(posts[0].turn, first.submissionId);
  assert.equal(posts[0].draft.source, source.basis);
  assert.equal(posts[0].draft.bindingId, entry.commitId);
  assert.equal(posts[0].draft.commitId, first.draft.commitId);
  assert.deepEqual(releases, []);
  await assert.rejects(readFile(env.DESK_CHAT_LOG), { code: 'ENOENT' });
  t.diagnostic('C02 draft ' + first.draft.commitId + ' → ' + first.submissionId + ' → ' + first.commitId);
});

test('C02 a conflicting redelivery is refused and late acknowledgement preserves a newer edit', async t => {
  const { agents, send, source, edit, read, ticks, releases } = await chatDraft(t);
  const publish = agents.project.change.bind(agents.project);
  let pending;
  t.mock.method(agents.project, 'change', async (...args) => {
    const result = await publish(...args);
    pending = read();
    edit('newer');
    edit(source.text);
    return result;
  }, { times: 1 });
  const receipt = await send();
  assert.equal(pending.text, source.text, 'keep the draft until the room acknowledges it');
  assert.equal(receipt.draft.basis, pending.basis);
  assert.equal(receipt.draft.commitId, pending.commitId);
  const newer = read();
  assert.equal(newer.text, source.text, 'the same text at another revision must survive');
  await assert.rejects(send({ ...source, text: 'different' }), /conflicting/u);
  assert.deepEqual(await send(), receipt);
  assert.deepEqual(read(), newer);
  assert.equal(ticks.length, 2);
  assert.deepEqual(releases, []);
});

test('C02 Enter on a retained submission tick cannot issue another message', async t => {
  const { agents, send, read, ticks } = await chatDraft(t);
  const publish = agents.project.change.bind(agents.project);
  let duplicate;
  t.mock.method(agents.project, 'change', async (...args) => {
    const result = await publish(...args);
    duplicate = send(read());
    return result;
  }, { times: 1 });
  const receipt = await send();
  assert.deepEqual(await duplicate, receipt, 'pending Enter must recover the original draft post');
  assert.equal(ticks.length, 2);
});

test('C02 a substituted room cannot consume a draft', async t => {
  const { agents, entry, send, read, source, ticks } = await chatDraft(t);
  await assert.rejects(send(source, agents, { ...entry, binding: { ...entry.binding, participant: 'other' } }));
  assert.deepEqual(ticks, [entry.commitId], 'reject before appending to the room');
  assert.deepEqual(read(), source);
});

test('C02 a refused append retries the verified submission without another draft tick', async t => {
  const { agents, send, read, source, ticks, releases } = await chatDraft(t);
  t.mock.method(agents.project, 'change', async () => { throw Error('write refused'); }, { times: 1 });
  await assert.rejects(send(), /Missing or conflicting/u);
  const retained = read();
  assert.equal(retained.text, source.text);
  assert.equal(ticks.length, 1);
  const receipt = await send();
  assert.equal(receipt.draft.commitId, retained.commitId);
  assert.equal(read().text, '');
  assert.equal(ticks.length, 2);
  assert.deepEqual(releases, []);
});

test('C01 duplicate Enter and resume resolve one verified room across replay', async t => {
  const { agents, ticks, releases, observed, submit } = await chatTitle(t);
  const [opened, duplicate] = await Promise.all([submit(), submit()]);
  assert.equal(opened.status, 'available');
  assert.deepEqual(opened.binding, observed);
  assert.deepEqual(duplicate, opened);
  assert.deepEqual(await submit(observed, opened), opened);
  assert.deepEqual(await submit(observed, opened), opened, 'duplicate final observation');
  assert.deepEqual(ticks, [opened.commitId]);
  const cold = await openAgents();
  const replay = await cold.project.read();
  assert.deepEqual(replay, await agents.project.read());
  assert.deepEqual(replay.activity.map(({ room }) => [room.session, room.fact.binding]), [[opened.session, observed]]);
  assert.deepEqual(replay.ticks.map(tick => tick.commitId), ticks);
  assert.deepEqual(releases, []);
  t.diagnostic('C01 session ' + opened.session + ' committed ' + opened.commitId + ' on ' + genesis.root);
});

test('C01 resume requires the original receipt and the current recorder', async t => {
  const { ticks, releases, observed, submit } = await chatTitle(t);
  const opened = await submit();
  assert.equal(opened.status, 'available');
  assert.deepEqual(await submit(observed, { ...opened, commitId: '0'.repeat(64) }), { status: 'unavailable' });
  assert.deepEqual(await submit(observed, { ...opened, session: 'other' }), { status: 'unavailable' });
  const cold = await openAgents();
  await assert.rejects(cold.bindRoom(observed, opened), /room binding/iu);
  assert.deepEqual(ticks, [opened.commitId]);
  assert.deepEqual(releases, []);
});

test('C01 a lost binding acknowledgement recovers the original commit', async t => {
  const { agents, ticks, releases, submit } = await chatTitle(t);
  const publish = agents.project.change.bind(agents.project);
  t.mock.method(agents.project, 'change', async (...args) => {
    await publish(...args);
    throw Error('acknowledgement lost');
  });
  const opened = await submit();
  assert.equal(opened.status, 'available');
  assert.deepEqual(await submit(), opened);
  assert.deepEqual(ticks, [opened.commitId]);
  assert.deepEqual(releases, []);
});

test('C01 a substituted configured roster cannot claim the genesis seats', async t => {
  const { env, observed, agents } = await chatTitle(t);
  await writeFile(env.DESK_AGENTS_CONFIG, JSON.stringify({ agents: [{ id: 'another', command: process.execPath }] }));
  const other = await openAgents();
  assert.deepEqual(other.profiles.map(profile => profile.id), ['another']);
  await assert.rejects(other.bindRoom(observed), /room binding/iu);
  assert.deepEqual((await agents.project.read()).ticks, []);
});

test('C01 a delayed Enter cannot restore an older owner epoch', async t => {
  const { agents, observed, submit, releases } = await chatTitle(t);
  const committed = Promise.withResolvers();
  const delivery = Promise.withResolvers();
  const publish = agents.project.change.bind(agents.project);
  t.mock.method(agents.project, 'change', async (...args) => {
    const state = await publish(...args);
    committed.resolve(state.ticks[0].commitId);
    await delivery.promise;
    return state;
  });
  const pending = submit();
  const first = await committed.promise;
  const opened = await submit();
  assert.equal(opened.status, 'available');
  const next = await openAgents();
  await assert.rejects(next.bindRoom(observed), /room binding/iu);
  const newer = await next.bindRoom({ ...observed, ownerEpoch: 2 });
  delivery.resolve();
  assert.deepEqual(await pending, { status: 'unavailable' });
  assert.deepEqual(await submit(observed, opened), { status: 'unavailable' });
  assert.deepEqual(await submit(observed), { status: 'unavailable' });
  assert.deepEqual((await agents.project.read()).ticks.map(tick => tick.commitId), [first, newer.commitId]);
  assert.deepEqual(releases, []);
});

for (const [field, changed] of Object.entries({
  project: { project: 'elsewhere' },
  projection: { projection: 'a'.repeat(64) },
  ownerEpoch: { ownerEpoch: 2 },
  participant: { participant: 'codex' },
  root: { basis: { ...genesis, root: '0'.repeat(64) } },
  roster: { basis: { ...genesis, roster: genesis.roster.slice(1) } },
  epoch: { basis: { ...genesis, epoch: 1 } },
  worldline: { basis: { ...genesis, worldline: 'f'.repeat(64) } },
})) {
  test('C01 refuses a substituted ' + field + ' on entry and resume without provider calls', async t => {
    const { ticks, releases, observed, submit } = await chatTitle(t);
    const wrong = { ...observed, ...changed };
    assert.deepEqual(await submit(wrong), { status: 'unavailable' });
    assert.deepEqual(ticks, []);
    const opened = await submit();
    assert.equal(opened.status, 'available');
    assert.deepEqual(await submit(wrong, opened), { status: 'unavailable' });
    assert.deepEqual(ticks, [opened.commitId]);
    assert.deepEqual(releases, []);
  });
}

// Real room admission and transport with a controllable HTTP peer. The peer
// deliberately ignores abort so the tests can deliver a stale response.
async function openBidRound(t, ids) {
  const started = Promise.withResolvers();
  const settled = Promise.withResolvers();
  const saved = Promise.withResolvers();
  const requests = new Map();
  const calls = [], runs = [], writes = [], posts = [];
  let runtime;
  t.after(async () => {
    await runtime?.teardown();
    await Promise.all(writes);
  });
  const { agents } = await openHumanRoom(t);
  t.mock.method(globalThis, 'fetch', async (_, { body, signal }) => {
    const request = JSON.parse(body);
    const response = Promise.withResolvers();
    calls.push(request.model);
    requests.set(request.model, { request, signal, send: response.resolve });
    if (requests.size === ids.length) started.resolve();
    return response.promise;
  });
  const ctx = initDefaultContext();
  runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    ...agents,
    profiles: ids.map(id => ({ id, transport: 'openai', model: id, args: [], baseUrl: 'http://provider.invalid' })),
    bid(...args) {
      const run = agents.bid(...args);
      runs.push(run);
      return run;
    },
    recordRoom(fact, turn) {
      const write = agents.recordRoom(fact, turn);
      writes.push(write);
      if (fact.kind === 'decision' || fact.kind === 'cancel') settled.resolve(write);
      return write;
    },
    recordPrepared(...args) {
      posts.push(args.slice(1));
      const write = agents.recordPrepared(...args);
      saved.resolve(write);
      return write;
    },
    start() { calls.push('fallback'); throw Error('Unexpected second invocation'); },
  }), { ctx, pulseFps: false });
  await runtime.resize(100, 24);
  for (const key of 'ihello\r') await runtime.press(key);
  await runtime.pulse(0.01);
  await started.promise;
  const facts = async () => (await agents.project.read()).activity.flatMap(row => row.room ? [row.room.fact] : []);
  const intent = (await facts()).find(f => f.kind === 'prepare');
  assert.deepEqual(intent.ids, ids);
  return { runtime, calls, runs, posts, requests, intent, facts, decision: settled.promise, saved: saved.promise };
}

function completion(content, finish_reason = 'stop') {
  return Response.json({ choices: [{ message: { content }, finish_reason }] });
}

function streamBid(...chunks) {
  const data = chunks.map(content => 'data: ' + JSON.stringify({ choices: [{ delta: { content } }] }) + '\n\n');
  return new Response(data.join('') + 'data: [DONE]\n\n', { headers: { 'content-type': 'text/event-stream' } });
}

// One maximal line in the #21 format plus a CRLF. A byte tokenizer
// can need one token per byte, including the escaped JSON punctuation.
const fullReply = '漢'.repeat(MAX_BID_UNITS);
const line = JSON.stringify({ type: 'bid', score: 9, reply: fullReply });
const fullBid = line + ' '.repeat(MAX_LINE_BYTES - Buffer.byteLength(line)) + '\r\n';
for (const [order, reply, elapsed] of [
  [['codex', 'local'], () => completion(fullBid), 29999],
  [['local', 'codex'], () => streamBid(line, fullBid.slice(line.length)), 0],
]) {
  test('bounded preparation keeps a full answer with ' + order[0] + ' seated first', { timeout: 10000 }, async t => {
    const { requests, runtime, calls, intent, posts, decision, saved } = await openBidRound(t, order);
    const ready = requests.get('local');
    await runtime.pulse(elapsed / 1000);
    ready.send(reply());
    const award = await decision;
    assert.equal(award.elapsedMs, elapsed);
    assert.deepEqual(award.selected, ['local']);
    assert.equal(award.ballots.find(b => b.id === 'codex').status, 'cancelled');
    assert.equal(requests.get('codex').signal.aborted, true);
    requests.get('codex').send(completion('{"type":"bid","score":10,"reply":"Superseded."}'));
    await saved;
    assert.deepEqual(posts, [['local', fullReply]]);
    assert.deepEqual(calls.toSorted(), ['codex', 'local']);
    assert.equal(ready.request.max_tokens, Buffer.byteLength(fullBid));
    assert.equal(intent.limits.maxTokens, ready.request.max_tokens);
    assert.equal(intent.limits.maxOutputBytes, Buffer.byteLength(fullBid));
  });
}

test('bounded preparation records timeouts at the deadline even if both peers answer late', { timeout: 10000 }, async t => {
  const { requests, runtime, calls, intent, runs, posts, decision, facts } = await openBidRound(t, ['codex', 'local']);
  await runtime.pulse((intent.deadlineMs - 1) / 1000);
  assert.ok([...requests.values()].every(r => !r.signal.aborted));
  await runtime.pulse(0.001);
  const closed = await decision;
  assert.equal(closed.elapsedMs, intent.deadlineMs);
  assert.deepEqual(closed.ballots, intent.ids.map(id => ({ id, status: 'timeout' })));
  assert.deepEqual(closed.selected, []);
  for (const peer of requests.values()) {
    assert.ok(peer.signal.aborted);
    peer.send(completion(fullBid));
  }
  await runtime.pulse(31);
  assert.deepEqual((await facts()).filter(f => f.kind === 'decision'), [closed]);
  assert.deepEqual(posts, []);
  assert.equal(calls.length, 2);
  assert.deepEqual((await Promise.all(runs)).map(r => r.failure), ['timeout', 'timeout']);
});

test('bounded preparation records invalid output separately from pass and provider failure', { timeout: 10000 }, async t => {
  const ids = ['passer', 'broken', 'truncated', 'length', 'junk', 'empty', 'overflow', 'stream'];
  const { requests, calls, posts, decision } = await openBidRound(t, ids);
  requests.get('passer').send(completion('{"type":"pass"}'));
  requests.get('broken').send(new Response('', { status: 503 }));
  requests.get('truncated').send(completion('{"type":"bid","score":10,"reply":"private'));
  requests.get('length').send(completion(line, 'length'));
  requests.get('junk').send(completion('no parseable bid'));
  requests.get('empty').send(completion(''));
  requests.get('overflow').send(completion(fullBid + '\n'));
  requests.get('stream').send(streamBid(fullBid, '\n'));
  const closed = await decision;
  assert.deepEqual(closed.ballots.map(b => b.status), ['pass', 'error', 'invalid', 'invalid', 'invalid', 'invalid', 'invalid', 'invalid']);
  assert.equal(requests.get('stream').signal.aborted, true);
  assert.deepEqual(closed.selected, []);
  assert.doesNotMatch(JSON.stringify(closed), /private/u);
  assert.deepEqual(posts, []);
  assert.equal(calls.length, ids.length);
});

for (const [action, stop] of [
  ['Ctrl+X', async ({ runtime, decision }) => {
    await runtime.press('\x18');
    assert.equal((await decision).kind, 'cancel');
    await runtime.pulse(31);
  }],
  ['disposal', ({ runtime }) => runtime.teardown()],
]) {
  test('bounded preparation aborts every provider on ' + action + ' without recording a pass', { timeout: 10000 }, async t => {
    const round = await openBidRound(t, ['codex', 'local']);
    await stop(round);
    for (const peer of round.requests.values()) {
      assert.ok(peer.signal.aborted);
      peer.send(completion(fullBid));
    }
    assert.equal((await round.facts()).filter(f => f.kind === 'decision').length, 0);
    assert.deepEqual(round.posts, []);
    assert.equal(round.calls.length, 2);
    assert.deepEqual((await Promise.all(round.runs)).map(r => r.failure), ['cancelled', 'cancelled']);
  });
}

test('bounded preparation refuses an altered budget before any release', async () => {
  const scheduler = new VirtualScheduler();
  const starts = [];
  const room = new GroupChatRoom({
    scheduler, agents: () => [{ id: 'local', async bid() { starts.push('local'); return { pass: true, score: 0 }; } }],
    callbacks: {
      async onPrepare(intent) { return { ...intent, limits: { ...intent.limits, maxTokens: 1 } }; },
    },
  });
  room.onMessage({ sender: { id: 'human', isHuman: true }, text: 'hello' });
  await scheduler.advance(1);
  assert.deepEqual(starts, []);
  assert.equal(scheduler.hasPendingTimers(), false);
});

test('bounded preparation verifies the budget and deadline again at Echo admission', { timeout: 10000 }, async t => {
  const { requests, intent, decision, saved } = await openBidRound(t, ['local']);
  requests.get('local').send(completion(line));
  const award = await decision;
  await saved;
  const wrap = fact => ({ session: 'desk', turn: 'turn', recordedAtMs: 0, fact });
  const history = [{ room: wrap(intent) }];
  admitPreparedFloor(history, wrap(award));
  assert.throws(() => admitPreparedFloor([], wrap({ ...intent, limits: { ...intent.limits, maxOutputBytes: 1 } })), /Invalid floor preparation/u);
  assert.throws(() => admitPreparedFloor(history, wrap({ ...award, elapsedMs: intent.deadlineMs })), /deadline/u);
  const earlyTimeout = { ...award, reason: 'silence', selected: [], prepared: undefined, ballots: [{ id: 'local', status: 'timeout' }] };
  assert.throws(() => admitPreparedFloor(history, wrap(earlyTimeout)), /deadline/u);
});

test('bounded preparation rejects a completion at the deadline before the scheduled wake', async () => {
  const scheduler = new VirtualScheduler();
  const result = Promise.withResolvers();
  const closed = Promise.withResolvers();
  let deadline;
  const room = new GroupChatRoom({
    scheduler, agents: () => [{ id: 'local', bid: () => result.promise }],
    callbacks: {
      async onPrepare(intent) {
        deadline = intent.deadlineMs;
        // Same timestamp, earlier queue position than the deadline wake.
        scheduler.setTimer(deadline, () => result.resolve({ pass: false, score: 9, prepared: 'Too late.' }));
        return intent;
      },
      async onDecision(fact) { closed.resolve(fact); return fact; },
    },
  });
  room.onMessage({ sender: { id: 'human', isHuman: true }, text: 'hello' });
  await scheduler.advance(0);
  await scheduler.advance(deadline);
  assert.deepEqual((await closed.promise).ballots, [{ id: 'local', status: 'timeout' }]);
  assert.equal(scheduler.hasPendingTimers(), false);
});

test('bounded preparation rechecks the room clock before consuming an early wake', async () => {
  let deadline;
  const scheduler = new class extends VirtualScheduler {
    setTimer(ms, wake) { return super.setTimer(ms === deadline ? ms - 1 : ms, wake); }
  }();
  const decisions = [];
  const room = new GroupChatRoom({
    scheduler, agents: () => [{ id: 'local', bid: () => new Promise(() => {}) }],
    callbacks: {
      async onPrepare(intent) { deadline = intent.deadlineMs; return intent; },
      async onDecision(fact) { decisions.push(fact); return fact; },
    },
  });
  room.onMessage({ sender: { id: 'human', isHuman: true }, text: 'hello' });
  await scheduler.advance(0);
  await scheduler.advance(deadline - 1);
  assert.deepEqual(decisions, []);
  await scheduler.advance(1);
  assert.deepEqual(decisions.map(d => [d.elapsedMs, d.ballots[0].status]), [[deadline, 'timeout']]);
  assert.equal(scheduler.hasPendingTimers(), false);
});

test('bounded preparation limits both stdin and HTTP prompts by UTF-8 bytes', () => {
  const prompt = bidPromptWithContext([{ role: 'user', agent: 'human', text: '漢'.repeat(50000) }], 'local');
  assert.ok(Buffer.byteLength(prompt) <= MAX_ARGUMENT_PROMPT_BYTES);
  assert.equal(JSON.parse(prompt.split('\n\n').at(-1)).omittedMessages, 1);
});

for (const type of ['application/json', 'text/event-stream']) {
  test('bounded preparation stops excess HTTP metadata for ' + type, async t => {
    const { agents } = await openHumanRoom(t);
    const stream = type === 'text/event-stream';
    const prefix = Buffer.from(stream ? ':' + 'x'.repeat(65534) + '\n' : ' '.repeat(65536));
    const ok = await (stream ? streamBid(line) : completion(line)).text();
    let signal;
    const peer = t.mock.method(globalThis, 'fetch', async (_, options) => {
      signal = options.signal;
      return new Response(new ReadableStream({
        start(controller) {
          // More than the admitted wire budget, followed by an otherwise valid answer.
          for (let i = 0; i < 129; ++i) controller.enqueue(prefix);
          controller.enqueue(Buffer.from(ok));
          controller.close();
        },
      }), { headers: { 'content-type': type } });
    });
    const result = await agents.bid({ ...agents.profiles[0], transport: 'openai', baseUrl: 'http://provider.invalid' }, []);
    assert.equal(peer.mock.callCount(), 1);
    assert.equal(result.failure, 'invalid');
    assert.equal(result.prepared, undefined);
    assert.equal(signal.aborted, true);
  });
}

test('bounded preparation CLI accepts a full line and rejects one byte over without parsing the prefix', async t => {
  const { agents } = await openHumanRoom(t);
  const profile = { ...agents.profiles[0], args: ['-e', 'process.stdin.resume();process.stdout.write(process.argv[1])', '--', fullBid] };
  const valid = await agents.bid(profile, []);
  assert.equal(valid.prepared, fullReply);
  const over = await agents.bid({ ...profile, args: [...profile.args.slice(0, -1), fullBid + '\n'] }, []);
  assert.equal(over.failure, 'invalid');
  assert.equal(over.prepared, undefined);
});

for (const [firstLine, secondLine] of [['first', '@codex second'], ['@codex first', 'second']]) {
  test('an unchanged retry preserves earlier verified messages in the same prompt · ' + firstLine, { timeout: 10000 }, async t => {
    const { agents } = await openHumanRoom(t);
    const ctx = initDefaultContext();
    const first = Promise.withResolvers();
    const refused = Promise.withResolvers();
    const started = Promise.withResolvers();
    const calls = [];
    let refuse = true;
    const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
      ...agents,
      async recordUserTurn(...args) {
        if (args[0] === 'first') await first.promise;
        else if (refuse) {
          refuse = false;
          refused.resolve();
          throw Error('refused');
        }
        return agents.recordUserTurn(...args);
      },
      async bid() { calls.push('bid'); started.resolve([]); return { pass: true, score: 0 }; },
      start(profile, prompt, _emit, turn) {
        calls.push(profile.id);
        started.resolve([prompt, turn]);
        return { dispose() {} };
      },
    }), { ctx, pulseFps: false });
    t.after(() => runtime.teardown());
    await runtime.resize(100, 24);
    for (const key of 'i' + firstLine + '\ri' + secondLine + '\r') await runtime.press(key);
    first.resolve();
    await refused.promise;
    await runtime.settle();
    await runtime.pulse(0.2);
    assert.equal(runtime.model.text, secondLine);
    await runtime.press('\r');
    await runtime.pulse(0.2);
    const [prompt, turn] = await started.promise;
    assert.deepEqual(calls, ['codex']);
    const posts = humanPosts(await agents.project.read());
    assert.deepEqual(posts.map(post => [post.text, post.turn]), [['first', turn], ['second', turn]]);
    assert.notEqual(posts[0].submissionId, posts[1].submissionId);
    assert.equal(prompt, 'first\nsecond');
  });
}

for (const stage of ['before publication', 'acknowledgement', 'unchanged retry']) {
  test('Stop while a second write is pending revokes both parts of the burst · ' + stage, { timeout: 10000 }, async t => {
    const { agents } = await openHumanRoom(t);
    const ctx = initDefaultContext();
    const held = Promise.withResolvers();
    const stopped = Promise.withResolvers();
    const release = Promise.withResolvers();
    const done = Promise.withResolvers();
    const refused = Promise.withResolvers();
    let refuse = stage === 'unchanged retry';
    const continuationIds = [];
    const calls = [];
    const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
      ...agents,
      async recordUserTurn(...args) {
        if (args[0] === 'first') return agents.recordUserTurn(...args);
        continuationIds.push(args[3]);
        if (refuse) {
          refuse = false;
          refused.resolve();
          throw Error('refused');
        }
        const published = stage === 'acknowledgement' ? await agents.recordUserTurn(...args) : undefined;
        held.resolve();
        await release.promise;
        try { return published ?? await agents.recordUserTurn(...args); }
        finally { done.resolve(); }
      },
      async recordRoom(fact, turn) {
        const result = await agents.recordRoom(fact, turn);
        if (fact.kind === 'cancel') stopped.resolve();
        return result;
      },
      async bid() { calls.push('bid'); return { pass: true, score: 0 }; },
      start() { calls.push('direct'); return { dispose() {} }; },
    }), { ctx, pulseFps: false });
    t.after(() => runtime.teardown());
    await runtime.resize(100, 24);
    for (const key of 'ifirst\ri@codex second\r') await runtime.press(key);
    if (stage === 'unchanged retry') {
      await refused.promise;
      await runtime.settle();
      await runtime.pulse(0.2);
      assert.equal(runtime.model.text, '@codex second');
      await runtime.press('\r');
    }
    await held.promise;
    const accepted = humanPosts(await agents.project.read());
    assert.equal(accepted.length, stage === 'acknowledgement' ? 2 : 1);
    await runtime.press('\x18');
    await stopped.promise;
    for (const { text, agent, mentions, submissionId, turn, tick } of accepted) {
      const human = { submissionId, commitId: tick };
      await assert.rejects(agents.verifyHumanPost({ text, agent, mentions, submissionId }, turn), /stale/u);
      for (const intent of [preparePost, directPost]) {
        await assert.rejects(agents.recordRoom({ ...intent, human }, turn), /stale/u);
      }
    }
    release.resolve();
    await done.promise;
    await runtime.pulse(0.2);
    const state = await (await openAgents()).project.read();
    assert.deepEqual(humanPosts(state), accepted);
    const stops = state.activity.filter(row => row.room?.fact.kind === 'cancel');
    assert.equal(stops.length, 1);
    const stop = stops[0].room;
    assert.equal(stop.turn, accepted[0].turn);
    assert.deepEqual(stop.fact.human, { submissionId: accepted[0].submissionId, commitId: accepted[0].tick });
    assert.ok(stop.fact.submissionId);
    assert.deepEqual(continuationIds, Array(stage === 'unchanged retry' ? 2 : 1).fill(stop.fact.submissionId));
    assert.deepEqual(calls, []);
    const turn = await agents.recordUserTurn('fresh', 'floor', undefined, 'fresh');
    await agents.verifyHumanPost({ text: 'fresh', agent: 'floor', submissionId: 'fresh', mentions: [] }, turn);
  });
}

for (const draft of ['@codex fresh', 'fresh']) {
  test('a failed cancellation blocks new releases until Echo records the missing Stop · ' + draft, { timeout: 10000 }, async t => {
    const { agents } = await openHumanRoom(t);
    const ctx = initDefaultContext();
    const initial = Promise.withResolvers();
    const failure = Promise.withResolvers();
    const next = Promise.withResolvers();
    const fresh = Promise.withResolvers();
    const calls = [];
    let aborted = false;
    let unavailable = true;
    const change = agents.project.change.bind(agents.project);
    agents.project.change = async (...args) => {
      if (unavailable && args[1].room?.fact.kind === 'cancel') {
        failure.resolve();
        throw Error('cancellation storage unavailable');
      }
      return change(...args);
    };
    const engine = fakeDraftEngine();
    const dispatch = engine.dispatch;
    let submitted = false;
    engine.dispatch = action => {
      if (action.type === 'prompt.submit' && action.text === 'fresh') submitted = true;
      if (submitted && action.type === 'draft.replace' && action.text === draft) next.resolve('restored');
      return dispatch(action);
    };
    const runtime = await testRuntime(createDeskApp(ctx, engine, undefined, {
      ...agents,
      async bid() { calls.push('bid'); next.resolve('bid'); fresh.resolve(); return { pass: true, score: 0 }; },
      start(_profile, prompt) {
        calls.push(prompt);
        if (prompt === 'old') initial.resolve();
        else { next.resolve('provider'); fresh.resolve(); }
        return { dispose() { aborted = true; } };
      },
    }), { ctx, pulseFps: false });
    t.after(() => runtime.teardown());
    await runtime.resize(100, 24);
    for (const key of 'i@codex old\r') await runtime.press(key);
    await runtime.pulse(0.1);
    await initial.promise;
    await runtime.press('\x18');
    await failure.promise;
    assert.equal(aborted, true);
    for (const key of 'i' + draft + '\r') await runtime.press(key);
    await runtime.pulse(0.1);
    assert.equal(await next.promise, 'restored');
    assert.deepEqual(calls, ['old']);
    assert.equal((await agents.project.read()).activity.some(row => row.room?.fact.kind === 'prepare'), false);
    unavailable = false;
    await runtime.press('\r');
    await runtime.pulse(0.1);
    await fresh.promise;
    const state = await (await openAgents()).project.read();
    assert.deepEqual(calls, draft === 'fresh' ? ['old', 'bid', 'bid'] : ['old', 'fresh']);
    assert.equal(state.activity.find(row => row.room?.fact.kind === 'cancel').room.fact.recovered, true);
    assert.deepEqual(state.activity.flatMap(({ room }) =>
      ['human', 'cancel'].includes(room?.fact.kind) ? [room.fact.kind] : []), ['human', 'cancel', 'human']);
  });
}

test('a failed cancellation acknowledgement recovers the committed Stop exactly once', async t => {
  const { agents } = await openHumanRoom(t);
  const post = { text: 'first', agent: 'floor', mentions: [], submissionId: 'first' };
  const turn = await agents.recordUserTurn(post.text, post.agent, undefined, post.submissionId);
  const human = await agents.verifyHumanPost(post, turn);
  const change = agents.project.change.bind(agents.project);
  agents.project.change = async (...args) => {
    const result = await change(...args);
    if (args[1].room?.fact.kind === 'cancel') throw Error('lost acknowledgement');
    return result;
  };
  await assert.rejects(agents.recordRoom({ kind: 'cancel', human }, turn), /lost acknowledgement/u);
  await assert.rejects(agents.verifyHumanPost(post, turn), /reconciliation/u);
  const fresh = await agents.recordUserTurn('new', 'floor', undefined, 'new');
  await agents.verifyHumanPost({ ...post, submissionId: 'new', text: 'new' }, fresh);
  const state = await (await openAgents()).project.read();
  const stops = state.activity.filter(row => row.room?.fact.kind === 'cancel');
  assert.deepEqual(stops.map(row => row.room.fact), [{ kind: 'cancel', human }]);
});

for (const stage of ['before publication', 'acknowledgement', 'recorder', 'verification', 'scheduled', 'release']) {
  test('Stop revokes pending human authority in Echo · ' + stage, { timeout: 10000 }, async t => {
    const { agents } = await openHumanRoom(t);
    const ctx = initDefaultContext();
    const held = Promise.withResolvers();
    const release = Promise.withResolvers();
    const stopped = Promise.withResolvers();
    const fresh = Promise.withResolvers();
    const calls = [];
    const pause = async point => {
      if (stage !== point || calls.length) return;
      held.resolve();
      await release.promise;
    };
    const change = agents.project.change.bind(agents.project);
    agents.project.change = async (...args) => {
      if (args[1].room?.fact.text !== 'old') return change(...args);
      await pause('before publication');
      const state = await change(...args);
      await pause('acknowledgement');
      return state;
    };
    const delivered = Promise.withResolvers();
    const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
      ...agents,
      async recordUserTurn(...args) {
        try {
          const turn = await agents.recordUserTurn(...args);
          if (args[0] === 'old') await pause('recorder');
          return turn;
        } finally {
          if (args[0] === 'old') delivered.resolve();
        }
      },
      async verifyHumanPost(post, turn) {
        if (post.text === 'old') await pause('verification');
        const human = await agents.verifyHumanPost(post, turn);
        if (stage === 'scheduled' && post.text === 'old') setImmediate(held.resolve);
        return human;
      },
      async verifyRoomRelease(intent, turn) {
        await pause('release');
        return agents.verifyRoomRelease(intent, turn);
      },
      async recordRoom(fact, turn) {
        const result = await agents.recordRoom(fact, turn);
        if (fact.kind === 'cancel') stopped.resolve();
        return result;
      },
      start(_profile, prompt, _emit, turn) {
        calls.push(prompt);
        fresh.resolve(turn);
        return { dispose() {} };
      },
    }), { ctx, pulseFps: false });
    t.after(() => runtime.teardown());
    await runtime.resize(100, 24);
    for (const key of 'i@codex old\r') await runtime.press(key);
    if (stage !== 'scheduled') await runtime.pulse(0.1);
    await held.promise;
    const [old] = humanPosts(await agents.project.read());
    assert.equal(Boolean(old), stage !== 'before publication');
    await runtime.press('\x18');
    await stopped.promise;
    if (old) {
      const { text, agent, mentions, submissionId, tick, turn } = old;
      const human = { submissionId, commitId: tick };
      await assert.rejects(agents.verifyHumanPost({ text, agent, mentions, submissionId }, turn), /stale/u);
      for (const intent of [
        { kind: 'decision', human, reason: 'direct', threshold: 0, selected: ['codex'], ballots: [] },
        { kind: 'prepare', human, ids: ['codex'], penalties: [0], epoch: 2, threshold: 7, deadlineMs: 30000 },
      ]) await assert.rejects(agents.recordRoom(intent, turn), /stale/u);
      release.resolve();
      await delivered.promise;
    }
    assert.deepEqual(calls, []);
    for (const key of 'i@codex fresh\r') await runtime.press(key);
    await runtime.pulse(0.1);
    // The old write must not displace the next human after it was stopped.
    if (!old) {
      await fresh.promise;
      release.resolve();
    }
    await delivered.promise;
    const turn = await fresh.promise;
    const posts = humanPosts(await (await openAgents()).project.read());
    assert.deepEqual(posts.map(p => p.text), old ? ['old', 'fresh'] : ['fresh']);
    const { text, agent, mentions, submissionId } = posts.at(-1);
    await agents.verifyHumanPost({ text, agent, mentions, submissionId }, turn);
    assert.deepEqual(calls, ['fresh']);
  });
}

for (const text of ['@codex denied', 'denied']) {
  test('a recorder-only adapter cannot grant floor authority for ' + text, async t => {
    const ctx = initDefaultContext();
    const calls = [];
    const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
      profiles: [{ id: 'codex', command: 'unused', args: [] }],
      async recordUserTurn() { return 'prior'; },
      async bid() { calls.push('bid'); return { pass: true, score: 0 }; },
      start() { calls.push('direct'); return { dispose() {} }; },
    }), { ctx, pulseFps: false });
    t.after(() => runtime.teardown());
    await runtime.resize(100, 24);
    for (const key of 'i' + text + '\r') await runtime.press(key);
    await runtime.pulse(0.2);
    assert.deepEqual(calls, []);
    assert.equal(runtime.model.text, text);
    assert.match(screenText(runtime), /could not save/iu);
  });
}

for (const fault of ['unreadable', 'invalid receipt']) {
  test('unchanged Enter reconciles a saved post after ' + fault, { timeout: 10000 }, async t => {
    const { agents } = await openHumanRoom(t);
    const change = agents.project.change.bind(agents.project);
    const read = agents.project.read.bind(agents.project);
    const refused = Promise.withResolvers();
    const started = Promise.withResolvers();
    const calls = [];
    let dropped = false;
    agents.project.change = async (...args) => {
      const state = await change(...args);
      if (dropped || args[1].room?.fact.kind !== 'human') return state;
      dropped = true;
      if (fault === 'unreadable') {
        agents.project.read = () => {
          agents.project.read = read;
          return Promise.reject(Error('read unavailable'));
        };
        throw Error('no acknowledgement');
      }
      state.ticks.at(-1).commitId = '';
      return state;
    };
    const ctx = initDefaultContext();
    const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
      ...agents,
      async recordUserTurn(...args) {
        try { return await agents.recordUserTurn(...args); }
        catch (error) { refused.resolve(); throw error; }
      },
      start(_profile, prompt, _emit, turn) {
        calls.push([prompt, turn]);
        started.resolve();
        return { dispose() {} };
      },
    }), { ctx, pulseFps: false });
    t.after(() => runtime.teardown());
    await runtime.resize(100, 24);
    for (const key of 'i@codex hello\r') await runtime.press(key);
    await refused.promise;
    await runtime.settle();
    await runtime.pulse(0.2);
    const before = humanPosts(await read());
    assert.equal(before.length, 1);
    assert.equal(runtime.model.text, '@codex hello');
    assert.deepEqual(calls, []);
    await runtime.press('\r');
    await read();
    await runtime.pulse(0.2);
    await started.promise;
    assert.deepEqual(humanPosts(await (await openAgents()).project.read()), before);
    assert.deepEqual(calls, [['hello', before[0].turn]]);
  });
}

test('an empty roster keeps editor submissions out of shared history', async t => {
  const { agents, env } = await openHumanRoom(t);
  const ctx = initDefaultContext();
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    ...agents, profiles: [],
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'iprivate draft\r') await runtime.press(key);
  await runtime.settle();
  await runtime.pulse(0.1);
  assert.deepEqual(humanPosts(await agents.project.read()), []);
  await assert.rejects(readFile(env.DESK_CHAT_LOG), { code: 'ENOENT' });
  assert.equal(runtime.model.flash?.text, 'private draft');
});

test('Ctrl+X cancels dictation and a pending room admission together', async t => {
  const ctx = initDefaultContext();
  const held = Promise.withResolvers();
  const release = Promise.withResolvers();
  const calls = [];
  const mic = { start() { calls.push('mic'); }, cancel() { calls.push('cancel'); } };
  const app = createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles: [{ id: 'codex', command: 'unused', args: [] }],
    async recordUserTurn() { held.resolve(); return release.promise; },
    start() { calls.push('provider'); return { dispose() {} }; },
  }, [], undefined, 0, undefined, undefined, undefined, undefined, undefined, mic);
  const runtime = await testRuntime(app, { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'i@codex hold\r') await runtime.press(key);
  await held.promise;
  await runtime.press('\x04');
  assert.ok(runtime.model.mic);
  await runtime.press('\x18');
  release.resolve('old-turn');
  await runtime.settle();
  await runtime.pulse(0.5);
  assert.deepEqual(calls, ['mic', 'cancel']);
  assert.equal(runtime.model.flash, undefined);
});

test('a delayed chat refusal never fills an empty project comment', async t => {
  const ctx = initDefaultContext();
  const held = Promise.withResolvers();
  const release = Promise.withResolvers();
  const file = { name: 'focus', source: 'one\ntwo', author: 'codex', tick: 1, revision: 1, comments: [] };
  const state = { name: 'planning', files: [file], history: [file], ticks: [], activity: [] };
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles: ['codex', 'agy'].map(id => ({ id, command: 'unused', args: [] })),
    async recordUserTurn() { held.resolve(); return release.promise; },
    project: { async read() { return state; } },
    start() { assert.fail('A refusal cannot start an agent'); },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'i@codex chat only\r') await runtime.press(key);
  await held.promise;
  for (const [x, y] of [[24, 4], [10, 2], [5, 4], [5, 6]]) {
    await runtime.step(mousePress('left', x, y));
    await runtime.settle();
    if (x === 24) await runtime.pulse(0.3);
  }
  assert.equal(runtime.model.project.compose?.action, 'comment');
  release.reject(Error('write refused'));
  await runtime.settle();
  await runtime.pulse(0.1);
  assert.equal(runtime.model.text, '');
  assert.equal(runtime.model.project.compose?.action, 'comment');
  assert.match(screenText(runtime), /could not save/iu);
});

for (const direct of [false, true]) {
  test('the live room commits a human post before ' + (direct ? 'direct generation' : 'an all-pass round'), { timeout: 10000 }, async t => {
    const { agents, env, ticks } = await openHumanRoom(t);
    const ctx = initDefaultContext();
    const accepted = Promise.withResolvers();
    const finished = Promise.withResolvers();
    const calls = [];
    const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
      ...agents,
      async recordUserTurn(...args) {
        const turn = await agents.recordUserTurn(...args);
        accepted.resolve(turn);
        return turn;
      },
      async recordRoom(fact, turn) {
        const receipt = await agents.recordRoom(fact, turn);
        if (!direct && fact.kind === 'decision') finished.resolve(receipt);
        return receipt;
      },
      async bid(profile, window) {
        calls.push({ id: profile.id, turn: window.at(-1)?.turnId, before: [...ticks] });
        return { pass: true, score: 0 };
      },
      start(profile, prompt, emit, priorTurn) {
        calls.push({ id: profile.id, turn: priorTurn, before: [...ticks] });
        finished.resolve();
        return { turnId: priorTurn, dispose() {} };
      },
    }), { ctx, pulseFps: false });
    t.after(() => runtime.teardown());
    await runtime.resize(100, 24);
    for (const key of direct ? 'i@codex hello\r' : 'ihello\r') await runtime.press(key);
    const turn = await accepted.promise;
    await runtime.pulse(0.01);
    const decision = await finished.promise;
    if (!direct) assert.deepEqual(decision.ballots.map(b => b.status), ['pass', 'pass']);
    const posts = humanPosts(await agents.project.read());
    assert.equal(posts.length, 1, 'one human message must survive in Echo');
    const [post] = posts;
    assert.equal(post.turn, turn);
    assert.equal(post.text, 'hello');
    assert.deepEqual(post.mentions, direct ? ['codex'] : []);
    assert.ok(post.submissionId && post.submissionId !== turn);
    assert.deepEqual(calls.map(c => c.id), direct ? ['codex'] : ['codex', 'local']);
    for (const call of calls) {
      assert.equal(call.turn, turn);
      assert.ok(call.before.includes(post.tick), 'the provider must observe a committed human tick');
    }
    t.diagnostic('human tick ' + post.tick + ' preceded ' + calls.length + ' provider call(s)');
    if (direct) return;
    await rm(env.DESK_CHAT_LOG);
    const { stdout } = await execFileAsync(process.execPath, ['--input-type=module', '-e', `
      import { openAgents } from './dist/node-agents.js';
      const agents = await openAgents();
      const state = await agents.project.read();
      console.log(JSON.stringify((${humanPosts})(state)));
    `], { env: { ...process.env, ...env } });
    assert.deepEqual(JSON.parse(stdout), posts, 'a fresh process must read the same post without a chat log');
  });
}

test('duplicate deliveries are idempotent while submissions sharing a turn stay distinct', async t => {
  const { agents, env } = await openHumanRoom(t);
  const turn = await agents.recordUserTurn('hello', 'floor', undefined, 'send-1');
  assert.equal(await agents.recordUserTurn('hello', 'floor', undefined, 'send-1'), turn);
  assert.equal(await agents.recordUserTurn('hello', 'floor', turn, 'send-2'), turn);
  await assert.rejects(agents.recordUserTurn('changed', 'floor', turn, 'send-2'));
  assert.deepEqual(humanPosts(await agents.project.read()).map(p => p.submissionId), ['send-1', 'send-2']);
  const log = (await readFile(env.DESK_CHAT_LOG, 'utf8')).trim().split('\n').map(JSON.parse);
  assert.deepEqual(log.map(row => row.turn), [turn, turn]);
});

test('a lost acknowledgement recovers only the exact published post', async t => {
  const { agents } = await openHumanRoom(t);
  const change = agents.project.change.bind(agents.project);
  agents.project.change = async (...args) => {
    await change(...args);
    throw Error('lost acknowledgement');
  };
  const turn = await agents.recordUserTurn('hello', 'floor', undefined, 'lost');
  assert.equal(await agents.recordUserTurn('hello', 'floor', undefined, 'lost'), turn);
  await assert.rejects(agents.recordUserTurn('hello', 'floor', 'other-turn', 'lost'));
  const posts = humanPosts(await agents.project.read());
  assert.deepEqual(posts.map(row => row.turn), [turn]);
});

test('a refused second post cannot use the prior receipt or replace a newer draft', { timeout: 10000 }, async t => {
  const { agents } = await openHumanRoom(t);
  const ctx = initDefaultContext();
  const release = Promise.withResolvers();
  const started = Promise.withResolvers();
  const refused = Promise.withResolvers();
  const change = agents.project.change.bind(agents.project);
  let calls = 0;
  agents.project.change = async (actor, event, invocation) => {
    if (event.room?.fact.text === 'second') {
      started.resolve(event.room.turn);
      await release.promise;
      throw Error('refused commit');
    }
    return change(actor, event, invocation);
  };
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    ...agents,
    async recordUserTurn(...args) {
      try { return await agents.recordUserTurn(...args); }
      catch (error) { refused.resolve(); throw error; }
    },
    async bid() { calls++; return { pass: true, score: 0 }; },
    start() { calls++; return { dispose() {} }; },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'ifirst\ri@codex second\riwriting') await runtime.press(key);
  const prior = await started.promise;
  await runtime.pulse(0.01);
  assert.equal(calls, 0);
  release.resolve();
  await refused.promise;
  const state = await agents.project.read();
  await runtime.settle();
  await runtime.pulse(0.5);
  assert.equal(calls, 0);
  assert.equal(runtime.model.text, 'writing');
  assert.match(screenText(runtime), /could not save/iu);
  assert.match(screenText(runtime), /second/u);
  assert.deepEqual(humanPosts(state).map(post => [post.turn, post.text]), [[prior, 'first']]);
  assert.equal(state.activity.some(row => ['prepare', 'decision'].includes(row.room?.fact.kind)), false);
  t.diagnostic('refused direct submission with a prior turn, zero provider calls');
});

test('a diagnostic log failure cannot turn a committed post into a refused submission', async t => {
  const { env } = await openHumanRoom(t);
  process.env.DESK_CHAT_LOG = env.XDG_STATE_HOME;
  const agents = await openAgents();
  const turn = await agents.recordUserTurn('hello');
  assert.deepEqual(humanPosts(await agents.project.read()).map(post => post.turn), [turn]);
});

test('Stop retires a delayed Echo receipt before a new direct turn', { timeout: 10000 }, async t => {
  const { agents } = await openHumanRoom(t);
  const ctx = initDefaultContext();
  const held = Promise.withResolvers();
  const release = Promise.withResolvers();
  const started = Promise.withResolvers();
  const calls = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    ...agents,
    async recordUserTurn(...args) {
      const turn = await agents.recordUserTurn(...args);
      if (args[0] === 'old') {
        held.resolve(turn);
        await release.promise;
      }
      return turn;
    },
    async bid() { calls.push('bid'); return { pass: true, score: 0 }; },
    start(profile, text, emit, turn) {
      calls.push([text, turn]);
      started.resolve(turn);
      return { turnId: turn, dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'i@codex old\r') await runtime.press(key);
  await runtime.pulse(1);
  const old = await held.promise;
  const beforeStop = await agents.project.read();
  assert.deepEqual(beforeStop.activity.filter(row => row.room?.turn === old).map(row => row.room.fact.kind), ['human']);
  await runtime.press('\x18');
  for (const key of 'i@codex fresh\r') await runtime.press(key);
  await runtime.pulse(0.1);
  const fresh = await started.promise;
  release.resolve();
  await new Promise(resolve => setImmediate(resolve));
  await runtime.pulse(0.5);
  assert.notEqual(fresh, old);
  assert.deepEqual(calls, [['fresh', fresh]]);
  assert.deepEqual(humanPosts(await agents.project.read()).map(post => post.turn), [old, fresh]);
});

test('an invalid receipt cannot be used as floor authority', async t => {
  const { agents, env } = await openHumanRoom(t);
  const change = agents.project.change.bind(agents.project);
  agents.project.change = async (...args) => {
    const state = await change(...args);
    state.ticks.at(-1).commitId = '';
    return state;
  };
  await assert.rejects(agents.recordUserTurn('hello'), /receipt/u);
  await assert.rejects(readFile(env.DESK_CHAT_LOG), { code: 'ENOENT' });
});

test('live room commits preparation before CLI execution and projects one winning answer through Echo', async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-ready-'));
  const env = { XDG_STATE_HOME: root, DESK_PROJECT: 'desk', DESK_PURE_TOOLCHAIN: join(root, 'missing'),
    DESK_CHAT_LOG: join(root, 'chat.jsonl'), DESK_AGENTS_CONFIG: join(root, 'agents.json') };
  const old = { ...process.env };
  t.after(async () => {
    for (const key of Object.keys(env)) {
      if (old[key] === undefined) delete process.env[key];
      else process.env[key] = old[key];
    }
    await rm(root, { recursive: true, force: true });
  });
  Object.assign(process.env, env);
  const cli = `let prompt = '';
    process.stdin.on('data', data => prompt += data);
    process.stdin.on('end', () => {
      if (!prompt.includes('Prepare your actual answer now')) process.exit(1);
      console.log(JSON.stringify({score: 9, reply: 'A single answer.'}));
    });`;
  await writeFile(env.DESK_AGENTS_CONFIG, JSON.stringify({ agents: [
    { id: 'codex', command: process.execPath, args: ['-e', cli] },
    { id: 'local', command: process.execPath, args: ['-e', 'setTimeout(() => {}, 30000)'] },
  ] }));
  const agents = await openAgents();
  const ctx = initDefaultContext();
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, agents), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'ihello\r') await runtime.press(key);
  await runtime.pulse(0.01);
  for (let i = 0; i < 200 && !runtime.model.flash?.reply; i++) {
    await new Promise(resolve => setTimeout(resolve, 25));
    await runtime.pulse(0.01);
  }
  assert.match(runtime.model.flash?.text ?? '', /A single answer/u);
  const project = await agents.project.read();
  const facts = project.activity.flatMap(row => row.room ? [row.room.fact] : []);
  const posts = humanPosts(project);
  assert.equal(posts.length, 1);
  assert.equal(project.activity.find(row => row.room?.fact.kind === 'decision').room.turn, posts[0].turn);
  const decision = facts.find(f => f.kind === 'decision');
  assert.ok(facts.some(f => f.kind === 'prepare' && f.epoch === decision.prepared.epoch));
  assert.equal(decision.prepared.text, 'A single answer.');
  assert.equal(decision.ballots[1].status, 'cancelled');
  const chat = (await readFile(env.DESK_CHAT_LOG, 'utf8')).trim().split('\n').map(JSON.parse);
  assert.deepEqual(chat.map(row => row.text), ['hello', 'A single answer.']);
});

for (const direct of [false, true]) {
  test('a turn string alone cannot admit a second ' + (direct ? 'direct' : 'open') + ' post', { timeout: 10000 }, async t => {
    const { agents } = await openHumanRoom(t);
    const ctx = initDefaultContext();
    const outcome = Promise.withResolvers();
    const first = Promise.withResolvers();
    const engine = fakeDraftEngine();
    const dispatch = engine.dispatch;
    const second = direct ? '@codex second' : 'second';
    let refused = false;
    engine.dispatch = action => {
      if (refused && action.type === 'draft.replace' && action.text === second) outcome.resolve('restored');
      return dispatch(action);
    };
    const starts = [];
    const runtime = await testRuntime(createDeskApp(ctx, engine, undefined, {
      ...agents,
      async recordUserTurn(...args) {
        if (args[0] === 'second') {
          refused = true;
          return args[2];
        }
        const turn = await agents.recordUserTurn(...args);
        first.resolve(turn);
        return turn;
      },
      async bid() { starts.push('bid'); outcome.resolve('bid'); return { pass: true, score: 0 }; },
      start() { starts.push('direct'); outcome.resolve('direct'); return { dispose() {} }; },
    }), { ctx, pulseFps: false });
    t.after(() => runtime.teardown());
    await runtime.resize(100, 24);
    for (const key of 'ifirst\r') await runtime.press(key);
    const turn = await first.promise;
    for (const key of 'i' + second + '\r') await runtime.press(key);
    await runtime.pulse(0.1);
    assert.equal(await outcome.promise, 'restored');
    assert.deepEqual(starts, []);
    const state = await agents.project.read();
    assert.deepEqual(humanPosts(state).map(p => [p.turn, p.text]), [[turn, 'first']]);
    assert.ok(!state.activity.some(r => ['prepare', 'decision'].includes(r.room?.fact.kind)));
  });
}

const preparePost = { kind: 'prepare', ids: ['codex'], penalties: [0], epoch: 1, deadlineMs: 30000, threshold: 7 };
const directPost = { kind: 'decision', reason: 'direct', selected: ['codex'], ballots: [], threshold: 7 };

for (const intent of [directPost, preparePost]) {
  test(intent.kind + ' requires the latest human commit in its own project session', async t => {
    const { agents } = await openHumanRoom(t);
    const post = { submissionId: 'first', text: 'hello', agent: 'floor', mentions: ['codex'] };
    const turn = await agents.recordUserTurn(post.text, post.agent, undefined, post.submissionId, post.mentions);
    await assert.rejects(agents.recordRoom(intent, turn), /human/iu);
    const human = await agents.verifyHumanPost(post, turn);
    await assert.rejects(agents.verifyHumanPost({ ...post, text: 'different' }, turn));
    await assert.rejects(agents.verifyHumanPost({ ...post, mentions: [] }, turn));
    await assert.rejects(agents.recordRoom({ ...intent, human: { ...human, commitId: 'wrong' } }, turn));
    const linked = { ...intent, human };
    const other = await openAgents();
    await assert.rejects(other.recordRoom(linked, turn));
    await assert.rejects(other.verifyHumanPost(post, turn));
    await agents.recordRoom(linked, turn);
    await agents.verifyRoomRelease(linked, turn);
    await agents.recordUserTurn(post.text, post.agent, turn, 'second', post.mentions);
    await assert.rejects(agents.verifyRoomRelease(linked, turn));
    await assert.rejects(agents.recordRoom(linked, turn));
    assert.deepEqual(await (await openAgents()).project.read(), await agents.project.read());
  });
}

test('verified recovery repairs one user row and feeds it into the next real invocation', async t => {
  const { agents, env } = await openHumanRoom(t);
  const log = env.DESK_CHAT_LOG;
  await appendChatMessage(log, { agent: 'codex', turn: 'legacy', role: 'user', text: 'legacy question' });
  const change = agents.project.change.bind(agents.project);
  agents.project.change = async (...args) => {
    await change(...args);
    throw Error('lost acknowledgement');
  };
  const send = () => agents.recordUserTurn('recover me', 'floor', undefined, 'recover-1');
  const turn = await send();
  assert.deepEqual((await readChatContext(log)).map(row => row.text), ['legacy question', 'recover me']);
  await Promise.all([send(), send()]);
  await agents.recordUserTurn('recover me', 'floor', turn, 'recover-2');
  const users = await readChatContext(log);
  assert.deepEqual(users.map(row => row.submissionId), [undefined, 'recover-1', 'recover-2']);
  assert.deepEqual(users.map(row => row.turn), ['legacy', turn, turn]);
  let prompt;
  const later = await openAgents(input => { prompt = input.prompt.toString(); });
  const next = await later.recordUserTurn('new question', 'floor', undefined, 'next');
  const profile = { ...later.profiles[0], args: ['-e', 'process.stdin.resume();process.stdin.on("end",()=>console.log("OK"))'] };
  const ended = await new Promise(resolve => later.start(profile, 'new question', event => {
    if (event.type === 'agent.ended') resolve(event);
  }, next, true));
  assert.equal(ended.error, undefined);
  assert.equal(prompt.split('recover me').length - 1, 2);
  assert.ok(prompt.includes('legacy question'));
  assert.ok(!prompt.includes('recover-1'));
});

test('concurrent recovery projects once and cannot redirect a retry into another log', async t => {
  const { agents, env } = await openHumanRoom(t);
  const send = a => a.recordUserTurn('recover', 'floor', undefined, 'retry');
  const turn = await send(agents);
  await rm(env.DESK_CHAT_LOG);
  const other = await openAgents();
  assert.deepEqual(await Promise.all([send(agents), send(other), send(agents)]), [turn, turn, turn]);
  assert.deepEqual((await readChatContext(env.DESK_CHAT_LOG)).map(row => row.turn), [turn]);
  const elsewhere = join(env.XDG_STATE_HOME, 'other.jsonl');
  process.env.DESK_CHAT_LOG = elsewhere;
  await assert.rejects(send(await openAgents()));
  assert.deepEqual(await readChatContext(elsewhere), []);
});

test('a late cancellation of the previous same-turn post cannot revoke its replacement', async t => {
  const { agents } = await openHumanRoom(t);
  const post = { submissionId: 'old', agent: 'floor', text: 'hello', mentions: [] };
  const turn = await agents.recordUserTurn(post.text, post.agent, undefined, post.submissionId);
  const old = await agents.verifyHumanPost(post, turn);
  await agents.recordUserTurn(post.text, post.agent, turn, 'new');
  await agents.recordRoom({ kind: 'cancel', human: old }, turn);
  const human = await agents.verifyHumanPost({ ...post, submissionId: 'new' }, turn);
  const intent = { ...preparePost, human };
  await agents.recordRoom(intent, turn);
  await agents.recordRoom({ kind: 'cancel', human: old }, turn);
  await agents.verifyRoomRelease(intent, turn);
  const decision = { kind: 'decision', human, reason: 'silence', selected: [], threshold: intent.threshold,
    ballots: [{ id: 'codex', status: 'pass' }], preparationEpoch: intent.epoch, elapsedMs: 1 };
  await agents.recordRoom(decision, turn);
  await agents.recordRoom({ kind: 'cancel', human }, turn);
  await assert.rejects(agents.verifyRoomRelease(decision, turn));
});

test('an overlapping retry while a successful acknowledgement is in flight writes one context row', async t => {
  const { agents, env } = await openHumanRoom(t);
  const other = await openAgents();
  const change = agents.project.change.bind(agents.project);
  const held = Promise.withResolvers();
  const release = Promise.withResolvers();
  agents.project.change = async (...args) => {
    const result = await change(...args);
    held.resolve();
    await release.promise;
    return result;
  };
  const send = agent => agent.recordUserTurn('once', 'floor', undefined, 'overlap');
  const first = send(agents);
  await held.promise;
  const second = send(other);
  await new Promise(resolve => setImmediate(resolve));
  release.resolve();
  assert.equal(await first, await second);
  assert.deepEqual((await readChatContext(env.DESK_CHAT_LOG)).map(row => row.submissionId), ['overlap']);
});

for (const missing of ['verifyHumanPost', 'verifyRoomRelease']) {
  test('a configured room cannot run without ' + missing, { timeout: 10000 }, async t => {
    const { agents } = await openHumanRoom(t);
    const ctx = initDefaultContext();
    const outcome = Promise.withResolvers();
    const engine = fakeDraftEngine();
    const dispatch = engine.dispatch;
    const prompt = missing === 'verifyHumanPost' ? '@codex ask' : 'ask';
    let submitted = false;
    engine.dispatch = action => {
      if (action.type === 'prompt.submit') submitted = true;
      if (submitted && action.type === 'draft.replace' && action.text === prompt) outcome.resolve('restored');
      return dispatch(action);
    };
    const runtime = await testRuntime(createDeskApp(ctx, engine, undefined, {
      ...agents,
      [missing]: undefined,
      async bid() { outcome.resolve('bid'); return { pass: true, score: 0 }; },
      start() { outcome.resolve('direct'); return { dispose() {} }; },
    }), { ctx, pulseFps: false });
    t.after(() => runtime.teardown());
    await runtime.resize(100, 24);
    for (const key of 'i' + prompt + '\r') await runtime.press(key);
    await runtime.pulse(0.1);
    assert.equal(await outcome.promise, 'restored');
    const state = await agents.project.read();
    assert.ok(!state.activity.some(r => ['prepare', 'decision'].includes(r.room?.fact.kind)));
  });
}
