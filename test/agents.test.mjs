import { fakeRoomReceipts, fakeTurnRecorder, pulseRoom } from './turn-recorder.mjs';
import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { mousePress, testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { openAgents, parseAgentProfiles } from '../dist/node-agents.js';
import { parseWaveLine, selectTelemetrySlice } from '../dist/node-ambient.js';
import { promptWithContext } from '../dist/node-chat.js';

test('only a partner reply in this exchange invites banter, in either speaking order', () => {
  for (const [agent, partner, title] of [
    ['codex', 'agy', 'Cosmic Stoic.'], ['agy', 'codex', 'Cosmic Stoic of Immaculate Vibes.'],
  ]) {
    const history = [{ turn: 'first', role: 'assistant', agent: partner, text: 'Test the null case.' }];
    const assemble = turn => promptWithContext('Review', history, agent, turn, false, 'Authoring unavailable');
    assert.ok(assemble('first').includes(title));
    assert.ok(assemble(undefined).includes(title));
    for (const turn of [undefined, 'first']) {
      const payload = JSON.parse(assemble(turn).split('\n\n').at(-1));
      assert.equal(payload.replyAs, agent);
    }
    assert.equal(assemble('first').includes('The Stoke'), agent === 'agy');
    assert.match(assemble('first'), /banter/u);
    assert.doesNotMatch(assemble('later'), /banter/u);
    assert.doesNotMatch(assemble(undefined), /banter/u);
    assert.doesNotMatch(promptWithContext('Review', history, 'other', 'first', false, ''), /Cosmic Stoic/u);
  }
});

test('Grok gets both signature lines in its chat instructions', () => {
  const prompt = promptWithContext('Hello', [], 'grok', undefined, true, '');
  assert.match(prompt, /I am Grok\..*Grok out\./u);
});

test('Grok display and speech keep one signature even when the model omits it in speech', async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-grok-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const config = join(root, 'agents.json');
  const log = join(root, 'chat.jsonl');
  const settings = { DESK_AGENTS_CONFIG: config, DESK_CHAT_LOG: log, XDG_STATE_HOME: root, DESK_PURE_TOOLCHAIN: root };
  for (const [key, value] of Object.entries(settings)) {
    const previous = process.env[key];
    t.after(() => {
      if (previous === undefined) delete process.env[key];
      else process.env[key] = previous;
    });
    process.env[key] = value;
  }
  const display = 'I am Grok.\n**Hello.**\nGrok out.';
  const spoken = 'I am Grok.\nHi.\nGrok out.';
  const reply = display + '\n---DESK SPEECH---\nHi.';
  await writeFile(config, JSON.stringify({ agents: [{
    id: 'grok', command: process.execPath,
    args: ['-e', 'process.stdin.resume(); process.stdout.write(process.argv[1])', reply],
  }] }));
  const agents = await openAgents();
  const ended = await new Promise(resolve => {
    agents.start(agents.profiles[0], 'Hello', event => {
      if (event.type === 'agent.ended') resolve(event);
    }, undefined, true);
  });
  assert.equal(ended.error, undefined);
  assert.equal(ended.response, display);
  assert.equal(ended.spoken, spoken);
  const saved = JSON.parse((await readFile(log, 'utf8')).trim().split('\n').at(-1));
  assert.deepEqual([saved.role, saved.text, saved.spoken], ['assistant', display, spoken]);
});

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

test('agent profiles reject ambiguous IDs and validate executable arguments', () => {
  const echo = { id: 'echo', command: 'cat' };
  assert.deepEqual(parseAgentProfiles({ agents: [echo] }), [{ ...echo, args: [], input: 'stdin' }]);
  assert.throws(() => parseAgentProfiles({ agents: [echo, echo] }), /unique lowercase id/u);
  assert.throws(() => parseAgentProfiles({ agents: [{ ...echo, args: [5] }] }), /string arguments/u);
});

test('Desk routes a per-message override to a real local subprocess and streams its output', { timeout: 5000 }, async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-agent-test-'));
  const config = join(root, 'agents.json');
  const log = join(root, 'chat.jsonl');
  const previousState = process.env.XDG_STATE_HOME;
  process.env.XDG_STATE_HOME = root;
  t.after(() => {
    if (previousState === undefined) delete process.env.XDG_STATE_HOME;
    else process.env.XDG_STATE_HOME = previousState;
  });
  const previousLog = process.env.DESK_CHAT_LOG;
  const previous = process.env.DESK_AGENTS_CONFIG;
  t.after(async () => {
    if (previous === undefined) delete process.env.DESK_AGENTS_CONFIG;
    else process.env.DESK_AGENTS_CONFIG = previous;
    if (previousLog === undefined) delete process.env.DESK_CHAT_LOG;
    else process.env.DESK_CHAT_LOG = previousLog;
    await rm(root, { recursive: true, force: true });
  });
  process.env.DESK_AGENTS_CONFIG = config;
  process.env.DESK_CHAT_LOG = log;
  await writeFile(config, JSON.stringify({ agents: [
    { id: 'echo', command: process.execPath, args: ['-e', 'process.stdin.pipe(process.stdout)'] },
    { id: 'agy', command: process.execPath, args: ['-e', 'process.stderr.write("diagnostic\\n"); process.stdout.write("Reply: " + JSON.parse(process.argv[1].split("\\n\\n").at(-1)).current.text)', '--'], input: 'argument' },
  ] }));
  const loaded = await openAgents();
  assert.equal(loaded.configError, undefined);
  let ended;
  const finished = new Promise((resolve) => { ended = resolve; });
  let beginSpeaking;
  const readyToSpeak = new Promise((resolve) => { beginSpeaking = resolve; });
  let finishSpeaking;
  const spoken = new Promise((resolve) => { finishSpeaking = resolve; });
  const spokenReplies = [];
  const speech = {
    canInstallKokoro: false,
    engines: ['test-engine'],
    async speak(source, text, engine, _signal, level, caption) {
      spokenReplies.push({ source, text, engine });
      await readyToSpeak;
      caption(text);
      level(0.8);
      await spoken;
    },
  };
  const ctx = initDefaultContext();
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    ...loaded,
    start(profile, prompt, emit, priorTurn, required) {
      return loaded.start(profile, prompt, (event) => {
        emit(event);
        if (event.type === 'agent.ended') ended(event);
      }, priorTurn, required);
    },
  }, undefined, speech), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  await runtime.press('i');
  for (const key of '@agy hello $(date)') await runtime.press(key);
  await runtime.press('\r');
  await runtime.pulse(3.5);
  assert.equal((await finished).error, undefined);
  await runtime.settle();
  assert.equal(runtime.model.agentRun.id, 'agy');
  assert.equal(runtime.model.agentRun.output.includes('diagnostic'), true);
  assert.equal(runtime.model.agentRun.running, false);
  assert.equal(runtime.model.text, '');
  assert.equal(runtime.model.view, 'workspace');
  assert.equal(runtime.model.flash.text, '[AI] agy\nReply: hello $(date)');
  const readFrame = () => Array.from({ length: 24 }, (_, row) => runtime.frame.getRow(row).map(({ char }) => char).join(''));
  assert.match(readFrame().join('\n'), /Reply: hello/u);
  assert.match(readFrame()[Math.floor(24 * 0.27) - 1], /[⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏]/u);
  assert.match(readFrame()[23], /test-engine · Preparing/u);
  beginSpeaking();
  await runtime.settle();
  const frame = readFrame();
  assert.match(frame[23], /test-engine · Speaking/u);
  const knotEnd = 24 - Math.floor(24 * 0.27);
  assert.doesNotMatch(frame.slice(0, knotEnd).join('\n'), /Reply: hello/u);
  assert.match(frame.slice(knotEnd).join('\n'), /Reply: hello \$\(date\)/u);
  assert.deepEqual(spokenReplies, [{ source: 'desk-agy', text: 'Reply: hello $(date)', engine: 'test-engine' }]);
  await runtime.pulse(3);
  assert.equal(runtime.model.flash.caption, 'Reply: hello $(date)');
  assert.equal(runtime.model.speechLevel, 0.8);
  assert.equal(runtime.model.speechRotation[0], 0);
  assert.ok(runtime.model.speechRotation[1] > 0);
  finishSpeaking();
  await runtime.settle();
  await runtime.pulse(3);
  assert.equal(runtime.model.flash, undefined);
  assert.equal(runtime.model.speechLevel, undefined);

  const readLog = async () => (await readFile(log, 'utf8')).trim().split('\n').map((line) => JSON.parse(line));
  const [user, assistant] = await readLog();
  assert.equal(user.text, 'hello $(date)');
  assert.equal(assistant.text, 'Reply: hello $(date)');
  assert.equal(user.turn, assistant.turn);
  const earlier = Array.from({ length: 15 }, (_, index) => ({
    turn: String(index), role: 'user', agent: 'older', text: `Earlier ${index}`,
  }));
  await writeFile(log, [...earlier, user, assistant].map((entry) => JSON.stringify(entry)).join('\n') + '\n');
  const reopened = await openAgents();
  const echo = reopened.profiles.find(({ id }) => id === 'echo');
  let echoed = '';
  const result = await new Promise((resolve) => {
    reopened.start(echo, 'line one\nline two', (event) => {
      if (event.type === 'agent.output') echoed += event.text;
      else resolve(event);
    });
  });
  assert.equal(result.error, undefined);
  assert.match(echoed, /sdk\.compute/u);
  assert.match(echoed, /DESK_TOOL/u);
  const payload = JSON.parse(echoed.split('\n\n').at(-1));
  assert.equal(payload.current.text, 'line one\nline two');
  assert.equal(payload.history.length, 17);
  assert.equal(payload.history[0].text, 'Earlier 0');
  assert.equal(payload.history.at(-1).text, 'Reply: hello $(date)');
  const entries = await readLog();
  assert.equal(entries.at(-2).text, 'line one\nline two');
  assert.equal(entries.at(-1).text, echoed);
});

test('Desk shows active generation, respects an @agent handoff after speech, and lets human messages interrupt speech and generation', async (t) => {
  const ctx = initDefaultContext();
  const calls = [];
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  let finishSpeech;
  let nextCaption;
  let activeSpeechSignal;
  const speech = {
    engines: ['test'],
    canInstallKokoro: false,
    speak(_source, text, _engine, signal, level, caption) {
      activeSpeechSignal = signal;
      nextCaption = caption;
      caption(text);
      level(0.5);
      return new Promise((resolve) => {
        finishSpeech = resolve;
        signal.addEventListener('abort', resolve, { once: true });
      });
    },
  };
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles, defaultAgent: 'codex',
    recordUserTurn: fakeTurnRecorder(),
    ...fakeRoomReceipts(),
    start(profile, prompt, emit, priorTurn, required) {
      const turnId = priorTurn ?? String(calls.length + 1);
      calls.push({ id: profile.id, prompt, priorTurn, required, turnId, emit });
      return { turnId, dispose() {} };
    },
  }, undefined, speech), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  async function submit(prompt) {
    await runtime.press('i');
    for (const key of prompt) await runtime.press(key);
    await runtime.press('\r');
  }

  const rowText = (row) => runtime.frame.getRow(row).map(({ char }) => char).join('');
  await submit('first');
  // Observe the typing indicator on the first tick.
  await pulseRoom(runtime, 0.001);
  assert.equal(runtime.model.typingAgent, 'codex');
  assert.match(rowText(24 - Math.floor(24 * 0.27)), /Typing\./u);
  assert.equal(calls.length, 1);

  calls[0].emit({ type: 'agent.ended', response: 'The stars are out.\n@agy' });
  await runtime.settle();
  const impulse = runtime.model.spinImpulse[0];
  assert.ok(impulse > 0);
  await runtime.pulse(0.1);
  // The first 100 ms should add at least one second of idle rotation to the speaker alone.
  assert.ok(runtime.model.speechRotation[0] >= 1);
  assert.equal(runtime.model.speechRotation[1], 0);
  const remaining = runtime.model.spinImpulse[0];
  assert.ok(remaining > 0 && remaining < impulse);
  nextCaption('Your turn.');
  await runtime.settle();
  assert.equal(runtime.model.spinImpulse[0], remaining);
  // Bot-to-bot 400ms debounce waits until TTS and reply flash finish.
  assert.equal(calls.length, 1);
  finishSpeech();
  await runtime.settle();
  await pulseRoom(runtime, 3.5);
  await pulseRoom(runtime, 3.5);
  assert.deepEqual(calls.map(({ id, prompt }) => [id, prompt]), [['codex', 'first'], ['agy', 'first']]);
  assert.equal(calls[1].priorTurn, calls[0].turnId);
  assert.equal(calls[1].required, true);

  // While agy speaks, rapid-fire human messages immediately abort speech and bundle together.
  calls[1].emit({ type: 'agent.ended', response: 'Speaking second.' });
  await runtime.settle();
  const agySpeechSignal = activeSpeechSignal;
  assert.equal(agySpeechSignal.aborted, false);
  await submit('Codex, direct');
  assert.equal(agySpeechSignal.aborted, true);
  await runtime.pulse(0.1);
  await submit('bundled follow-up');
  await pulseRoom(runtime, 4.5);
  assert.deepEqual(calls.slice(2).map(call => [call.id, call.prompt]), [
    ['codex', 'direct'], ['codex', 'bundled follow-up'],
  ]);
});

test('F6 opens the shared tool shelf through the workspace without starting an agent', async (t) => {
  const ctx = initDefaultContext();
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles: [],
    start() { assert.fail('The tool shelf must not launch an agent'); },
    async toolShelf() { return 'utf8-check · retained Echo release'; },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  await runtime.press('\x1b[17~');
  await runtime.settle();
  assert.equal(runtime.model.view, 'agent-output');
  assert.equal(runtime.model.agentRun.tool, 'shelf');
  assert.equal(runtime.model.agentRun.output, 'utf8-check · retained Echo release');
  assert.equal(runtime.model.agentRun.running, false);
});

test('@both requests one reply from each agent even without an explicit handoff', async (t) => {
  const ctx = initDefaultContext();
  const calls = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles: ['codex', 'agy'].map(id => ({ id, command: id, args: [], input: 'stdin' })),
    recordUserTurn: fakeTurnRecorder(),
    ...fakeRoomReceipts(),
    defaultAgent: 'codex',
    start(profile, _prompt, emit, priorTurn, required) {
      calls.push({ id: profile.id, required });
      emit({ type: 'agent.ended', response: 'A short answer.' });
      return { turnId: priorTurn ?? 'pair', dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  for (const key of 'i@both hello\r') await runtime.press(key);
  await runtime.settle();
  await runtime.pulse(4);
  await runtime.settle();
  await runtime.pulse(4);
  assert.deepEqual(calls, [{ id: 'codex', required: true }, { id: 'agy', required: true }]);
});

test('ordinary turns stay solo and the avatar button opens a live project drawer', async t => {
  const ctx = initDefaultContext();
  const calls = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles: ['codex','agy'].map(id => ({ id, command: id, args: [], input: 'stdin' })),
    recordUserTurn: fakeTurnRecorder(),
    ...fakeRoomReceipts(),
    defaultAgent: 'codex',
    start(profile, prompt, emit) {
      calls.push(emit);
      return { dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'ihello\r') await runtime.press(key);
  await runtime.pulse(4.5);
  await runtime.step(mousePress('left', 24, 4));
  await runtime.pulse(0.3);
  calls[0]({ type: 'agent.output', text: 'Compiling schedule', toolProgress: true, replace: true });
  await runtime.settle();
  const screen = () => Array.from({length:24}, (_,i) => runtime.frame.getRow(i).map(c => c.char).join('')).join('\n');
  assert.match(screen(), /Project/u);
  assert.match(screen(), /Compiling schedule/u);
  calls[0]({ type: 'agent.ended', response: 'Done. The file is by @agy.' });
  await runtime.settle();
  await runtime.pulse(30);
  assert.equal(calls.length, 1);
});

test('clicking source anchors a human comment and a failed save keeps the draft out of chat', async t => {
  const ctx = initDefaultContext();
  const file = { name: 'focus', source: 'one\ntwo', author: 'codex', tick: 1, revision: 1, comments: [] };
  const state = { name: 'planning', files: [file], history: [file], ticks: [], activity: [] };
  const attempts = [];
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles: [],
    project: {
      async read() { return state; },
      async contribute(change) {
        attempts.push(change);
        if (attempts.length === 1) throw new Error('Busy');
        return state;
      },
    },
    start() { assert.fail('A local comment must not start an agent'); },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  async function click(x, y) {
    await runtime.step(mousePress('left', x, y));
    await runtime.settle();
  }
  await click(24, 4);
  await runtime.pulse(0.3);
  await click(10, 2);
  await click(5, 4);
  await click(5, 6);
  for (const key of 'why?\r') await runtime.press(key);
  await runtime.settle();
  assert.deepEqual(attempts[0], { name: 'focus', revision: 1, action: 'comment', line: 2, text: 'why?' });
  assert.equal(runtime.model.text, 'why?');
  await runtime.press('\r');
  await runtime.settle();
  assert.equal(runtime.model.text, '');
  assert.deepEqual(attempts[0], attempts[1]);
});

for (const [outcome, expected] of [
  [{ error: 'Stopped' }, 0],
  [{ error: 'Exit 1' }, 0],
  [{ result: true }, 0],
  [{}, 1],
]) {
  test('Studio only applies completed agent replies ' + JSON.stringify(outcome), async t => {
    const ctx = initDefaultContext();
    let send;
    let stops = 0;
    const profiles = [{ id: 'local', command: '', args: [], input: 'stdin' }];
    const agents = {
      profiles, defaultAgent: 'local',
      recordUserTurn: fakeTurnRecorder(),
      ...fakeRoomReceipts(),
      start(_profile, _prompt, emit) { send = emit; return { dispose() {} }; },
    };
    const ambient = { available: true, start() {}, stop() { stops++; }, setParams() {} };
    const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, agents,
      [], undefined, 0, undefined, undefined, ambient), { ctx, pulseFps: false });
    t.after(() => runtime.teardown());
    await runtime.resize(100, 24);
    for (const key of ['i', 'x', '\r']) await runtime.press(key);
    await pulseRoom(runtime, 4.5);
    const block = '```desk-studio\n{"op":"ambient.stop"}\n```';
    const before = stops;
    send({ type: 'agent.output', text: block });
    send({ type: 'agent.ended', response: block, ...outcome });
    await runtime.settle();
    assert.equal(stops - before, expected);
  });
}

test('a Kitten plays a saved project track without putting the action in speech or history', {
  skip: !process.env.DESK_PURE_TOOLS_TEST,
}, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-agent-studio-'));
  const config = join(root, 'agents.json');
  const log = join(root, 'chat.jsonl');
  const env = {
    DESK_PURE_TOOLCHAIN: process.env.DESK_PURE_TOOLS_TEST, XDG_STATE_HOME: root,
    DESK_AGENTS_CONFIG: config, DESK_CHAT_LOG: log,
  };
  for (const [key, value] of Object.entries(env)) {
    const old = process.env[key];
    process.env[key] = value;
    t.after(() => {
      if (old === undefined) delete process.env[key];
      else process.env[key] = old;
    });
  }
  t.after(() => rm(root, { recursive: true, force: true }));
  const reply = 'Here goes.\n---DESK SPEECH---\nListen.\n```desk-studio\n{"op":"synth.play","path":"music.json","loop":true}\n```';
  await writeFile(config, JSON.stringify({ agents: [
    { id: 'ben', command: process.execPath, args: ['-e', 'process.stdin.resume();process.stdout.write(' + JSON.stringify(reply) + ')'] },
  ] }));
  const agents = await openAgents();
  await agents.project.transact('ada', [{ op: 'create', path: 'music.json',
    text: JSON.stringify({ patches: [{ waveform: 'sine' }], notes: [{ velocity: 58 }] }) }]);
  const result = await new Promise(resolve => agents.start(agents.profiles[0], 'Loop music.json', event => {
    if (event.type === 'agent.ended') resolve(event);
  }));
  assert.equal(result.error, undefined);
  assert.equal(result.response, 'Here goes.');
  assert.equal(result.spoken, 'Listen.');
  assert.equal(result.studioActions[0].track.loop, true);
  assert.equal(result.studioActions[0].track.notes[0].velocity, 58 / 127);
  assert.doesNotMatch(await readFile(log, 'utf8'), /desk-studio|synth\.play/u);
});

test('Studio starts the resolved loop once and Space stops the custom track', async t => {
  const ctx = initDefaultContext();
  const calls = [];
  let send;
  const agents = {
    profiles: [{ id: 'local', command: '', args: [], input: 'stdin' }], defaultAgent: 'local',
    recordUserTurn: fakeTurnRecorder(),
    ...fakeRoomReceipts(),
    start(_profile, _prompt, emit) { send = emit; return { dispose() {} }; },
  };
  const player = {
    available: true, start() {}, stop() {}, setParams() {},
    playTrack(track) { calls.push(track.loop); },
    stopTrack() { calls.push('stop'); },
  };
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, agents,
    [], undefined, 0, undefined, undefined, player), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of ['i', 'x', '\r']) await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  send({ type: 'agent.ended', response: 'Listen.', studioActions: [
    { type: 'synth.play', track: { loop: true, patches: [] } },
  ] });
  await runtime.settle();
  assert.equal(runtime.model.studio.looping, true);
  await runtime.press(' ');
  assert.deepEqual(calls, [true, 'stop']);
  assert.equal(runtime.model.studio.customTrackPlaying, false);
});

test('LM Studio participates in scored bidding with recency penalty and @local direct override', async t => {
  const ctx = initDefaultContext();
  const calls = [];
  const profiles = ['codex', 'agy', 'local', 'helper'].map(id => ({
    id, command: id, args: [], input: 'stdin', transport: id === 'local' ? 'openai' : 'cli',
  }));
  const baseScores = { codex: 8.2, agy: 8.1, local: 8.0 };
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles, defaultAgent: 'codex',
    recordUserTurn: fakeTurnRecorder(),
    ...fakeRoomReceipts(),
    async bid(profile) {
      const score = baseScores[profile.id];
      return score === undefined ? { pass: true, score: 0 } : { pass: false, score };
    },
    start(profile, prompt, emit, _turn, required) {
      calls.push([profile.id, prompt, required]);
      emit({ type: 'agent.ended', response: 'Ready.' });
      return { dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  for (const text of ['one', 'two', '@local direct', 'three']) {
    for (const key of 'i' + text + '\r') await runtime.press(key);
    await runtime.pulse(4.5);
    await runtime.pulse(4);
  }
  assert.deepEqual(calls, [
    ['codex', 'one', false],
    ['agy', 'two', false],
    ['local', 'direct', true],
    ['codex', 'three', false],
  ]);
});

test('Studio clicks control ambient playback and arrow keys adjust the selected mixer', async t => {
  const ctx = initDefaultContext();
  const calls = [];
  const player = {
    available: true, start() { calls.push('play'); }, stop() { calls.push('stop'); },
    setParams(params) { calls.push(params); },
  };
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, undefined,
    [], undefined, 0, undefined, undefined, player), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 30);
  await runtime.press('\x1b[19~');
  await runtime.pulse(1);
  await runtime.step(mousePress('left', 4, 1));
  assert.equal(calls.at(-1), 'stop');
  await runtime.step(mousePress('left', 4, 1));
  assert.equal(calls.at(-1), 'play');
  await runtime.step(mousePress('left', 48, 12));
  assert.equal(calls.at(-1).space, 1);
  await runtime.press('\x1b[B');
  assert.equal(calls.at(-1).space, 0.95);
  assert.equal(runtime.model.focus.active, 'studio');
  await runtime.press('\t');
  assert.equal(runtime.model.focus.active, 'main');
  await runtime.press(' ');
  await runtime.press('\x1b[A');
  assert.equal(calls.at(-1).space, 0.95);
  await runtime.press('i');
  await runtime.press('x');
  await runtime.press('\x1b[19~');
  assert.equal(runtime.model.focus.active, 'studio');
  await runtime.press(' ');
  assert.equal(calls.at(-1), 'stop');
  await runtime.press('\x1b');
  await runtime.press('y');
  assert.equal(runtime.model.text, 'xy');
});

test('Rejected playTrack preserves ambientMusic while replacement failure clears it', async t => {
  const ctx = initDefaultContext();
  let send;
  let rejectNext = true;
  const agents = {
    profiles: [{ id: 'local', command: '', args: [], input: 'stdin' }],
    recordUserTurn: fakeTurnRecorder(),
    ...fakeRoomReceipts(),
    defaultAgent: 'local',
    start(_profile, _prompt, emit) { send = emit; return { dispose() {} }; },
  };
  const player = {
    available: true,
    start() {},
    stop() {},
    setParams() {},
    playTrack(_track, onEnded) {
      if (rejectNext) {
        onEnded?.('Studio needs the desk-synth binary.', { ambientStopped: false });
        return false;
      }
      onEnded?.('Audio failed after stopping ambient.', { ambientStopped: true });
      return true;
    },
  };
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, agents,
    [], undefined, 0, undefined, undefined, player), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  assert.equal(runtime.model.settings.ambientMusic, true);

  for (const key of ['i', 'x', '\r']) await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  send({ type: 'agent.ended', response: 'Try track.', studioActions: [
    { type: 'synth.play', track: { loop: true, patches: [] } },
  ] });
  await runtime.settle();
  assert.equal(runtime.model.settings.ambientMusic, true);
  assert.equal(runtime.model.studio.customTrackPlaying, false);

  await runtime.pulse(5);
  rejectNext = false;
  for (const key of ['i', 'y', '\r']) await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  send({ type: 'agent.ended', response: 'Replace ambient.', studioActions: [
    { type: 'synth.play', track: { loop: true, patches: [] } },
  ] });
  await runtime.settle();
  assert.equal(runtime.model.settings.ambientMusic, false);
  assert.equal(runtime.model.studio.customTrackPlaying, false);
});

test('Track errors notify via toast without replacing active speech flash', async t => {
  const ctx = initDefaultContext();
  let send;
  let finishSpeech;
  let sendCaption;
  const speech = {
    engines: ['test-engine'],
    canInstallKokoro: false,
    speak(_source, _text, _engine, _signal, _level, caption) {
      sendCaption = caption;
      return new Promise((resolve) => { finishSpeech = resolve; });
    },
  };
  const agents = {
    profiles: [{ id: 'local', command: '', args: [], input: 'stdin' }],
    recordUserTurn: fakeTurnRecorder(),
    ...fakeRoomReceipts(),
    defaultAgent: 'local',
    start(_profile, _prompt, emit) { send = emit; return { dispose() {} }; },
  };
  const player = {
    available: true,
    start() {},
    stop() {},
    setParams() {},
    playTrack(_track, onEnded) {
      onEnded?.('Studio needs the desk-synth binary.', { ambientStopped: false });
      return false;
    },
  };
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, agents,
    [], speech, 0, undefined, undefined, player), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  for (const key of ['i', 'x', '\r']) await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  send({ type: 'agent.ended', response: 'Spoken reply.', studioActions: [
    { type: 'synth.play', track: { loop: false, patches: [] } },
  ] });
  await runtime.settle();

  // Speech flash and speechId must survive the track error.
  await runtime.pulse(0.25);
  assert.notEqual(runtime.model.flash?.speechId, undefined);
  assert.match(runtime.model.flash?.text ?? '', /Spoken reply\./u);
  const frameText = Array.from({ length: 24 }, (_, row) => runtime.frame.getRow(row).map(({ char }) => char).join('')).join('\n');
  assert.match(frameText, /Studio playback failed/u);

  // Captions and speech completion continue normally.
  sendCaption('Spoken reply.');
  await runtime.settle();
  assert.equal(runtime.model.flash?.caption, 'Spoken reply.');
  finishSpeech();
  await runtime.settle();
  assert.equal(runtime.model.flash?.speechId, undefined);
});

test('Studio waveform clicks at height 7 do not modify hidden mixer controls', async t => {
  const ctx = initDefaultContext();
  const paramCalls = [];
  const player = {
    available: true,
    start() {},
    stop() {},
    setParams(params) { paramCalls.push(params); },
  };
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, undefined,
    [], undefined, 0, undefined, undefined, player), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  // rows=9 yields studioVisibleHeight=7 (innerH=5), where waveform fills body and mixer is omitted.
  await runtime.resize(100, 9);
  await runtime.press('\x1b[19~');
  await runtime.pulse(1);
  await runtime.step(mousePress('left', 48, 5));
  await runtime.settle();
  assert.deepEqual(paramCalls, []);
  assert.equal(runtime.model.studio.mix, undefined);
});

test('Enabling Background music in Settings clears custom-track state so Space pauses ambient', async t => {
  const ctx = initDefaultContext();
  const calls = [];
  let send;
  const agents = {
    profiles: [{ id: 'local', command: '', args: [], input: 'stdin' }],
    recordUserTurn: fakeTurnRecorder(),
    ...fakeRoomReceipts(),
    defaultAgent: 'local',
    start(_profile, _prompt, emit) { send = emit; return { dispose() {} }; },
  };
  const player = {
    available: true,
    start() { calls.push('start'); },
    stop() { calls.push('stop'); },
    setParams() {},
    playTrack() { calls.push('playTrack'); return true; },
    stopTrack() { calls.push('stopTrack'); },
  };
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, agents,
    [], undefined, 0, undefined, undefined, player), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);

  for (const key of ['i', 'x', '\r']) await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  send({ type: 'agent.ended', response: 'Loop.', studioActions: [
    { type: 'synth.play', track: { name: 'Custom Loop', loop: true, patches: [{ waveform: 0, cutoffHz: 400 }] } },
  ] });
  await runtime.settle();
  assert.equal(runtime.model.studio.customTrackPlaying, true);
  assert.equal(runtime.model.settings.ambientMusic, false);

  // Open F2 Settings, jump to last row (Background music), toggle it on.
  await runtime.press('\x1bOQ');
  await runtime.press('\x1b[F');
  await runtime.press('\r');
  await runtime.press('\x1b');
  await runtime.settle();
  assert.equal(runtime.model.settings.ambientMusic, true);
  assert.equal(runtime.model.studio.customTrackPlaying, false);

  // Studio is already visible and focused after closing Settings; Space must pause ambient (stop), not stopTrack.
  assert.equal(runtime.model.focus.active, 'studio');
  await runtime.press(' ');
  await runtime.settle();
  assert.equal(calls.at(-1), 'stop');
  assert.equal(runtime.model.settings.ambientMusic, false);
});

test('Unexpected ambient child exit clears ambientMusic and notifies Desk', async t => {
  const ctx = initDefaultContext();
  const calls = [];
  let notifyEnded;
  const player = {
    available: true,
    start() { calls.push('start'); },
    stop() { calls.push('stop'); },
    setParams() {},
    onEnded(listener) {
      notifyEnded = listener;
      return { dispose() { notifyEnded = undefined; } };
    },
  };
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, undefined,
    [], undefined, 0, undefined, undefined, player), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  assert.equal(runtime.model.settings.ambientMusic, true);
  assert.equal(typeof notifyEnded, 'function');

  notifyEnded('Cannot open audio device');
  await runtime.settle();
  await runtime.pulse(0.25);
  assert.equal(runtime.model.settings.ambientMusic, false);
  const frameText = Array.from({ length: 24 }, (_, row) => runtime.frame.getRow(row).map(({ char }) => char).join('')).join('\n');
  assert.match(frameText, /Background music stopped/u);

  // Opening Studio and pressing Space immediately retries playback.
  await runtime.press('\x1b[19~');
  await runtime.press(' ');
  await runtime.settle();
  assert.equal(calls.at(-1), 'start');
  assert.equal(runtime.model.settings.ambientMusic, true);
});

test('parseWaveLine and selectTelemetrySlice wrap looping telemetry by loop period', () => {
  const hex = 'ff'.repeat(16 * 3);
  const parsed = parseWaveLine(`WAVE bpm=120.0 intensity=0.80 bass=0.85 space=0.65 brightness=0.55 tension=0.35 period=5513 data=${hex}`);
  assert.equal(parsed?.periodFrames, 5513);
  assert.equal(parsed?.slices.length, 3);

  // 5513 frames at 44100 Hz = 125.0113... ms (2.5 slices of 50 ms).
  assert.equal(selectTelemetrySlice(3, 0, true, 5513), 0);
  assert.equal(selectTelemetrySlice(3, 50, true, 5513), 1);
  assert.equal(selectTelemetrySlice(3, 100, true, 5513), 2);
  assert.equal(selectTelemetrySlice(3, 126, true, 5513), 0);
  assert.equal(selectTelemetrySlice(3, 251, true, 5513), 0);

  // Short loop (< 2205 frames, 1 slice) stays on slice 0 without error.
  assert.equal(selectTelemetrySlice(1, 0, true, 689), 0);
  assert.equal(selectTelemetrySlice(1, 100, true, 689), 0);
});

test('Multi-play batches, play+stop, and sync error+false preserve ambient state and track title', async t => {
  const ctx = initDefaultContext();
  let send;
  let playBehavior = 'reject-sync';
  const agents = {
    profiles: [{ id: 'codex', command: '', args: [], input: 'stdin' }],
    recordUserTurn: fakeTurnRecorder(),
    ...fakeRoomReceipts(),
    defaultAgent: 'codex',
    start(_profile, _prompt, emit) { send = emit; return { dispose() {} }; },
  };
  const player = {
    available: true,
    start() {},
    stop() {},
    setParams() {},
    stopTrack() {},
    playTrack(_track, onEnded) {
      if (playBehavior === 'reject-sync') {
        onEnded?.('desk-synth missing');
        return false;
      }
      if (playBehavior === 'natural-end') {
        queueMicrotask(() => onEnded?.(undefined, { ambientStopped: true }));
        return true;
      }
      return true;
    },
  };
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, agents,
    [], undefined, 0, undefined, undefined, player), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  assert.equal(runtime.model.settings.ambientMusic, true);
  const ambientTitle = runtime.model.studio.spec.activeTrackName;

  // Two synth.play actions where the final one synchronously reports an error and returns false.
  for (const key of ['i', 'a', '\r']) await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  send({ type: 'agent.ended', response: 'Try.', studioActions: [
    { type: 'synth.play', track: { name: 'Track A', patches: [] } },
    { type: 'synth.play', track: { name: 'Night Drive', patches: [] } },
  ] });
  await runtime.settle();
  assert.equal(runtime.model.settings.ambientMusic, true);
  assert.equal(runtime.model.studio.customTrackPlaying, false);
  assert.equal(runtime.model.studio.spec.activeTrackName, ambientTitle);

  // synth.play followed by synth.stop in the same batch never clears ambientMusic.
  for (const key of ['i', 'b', '\r']) await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  send({ type: 'agent.ended', response: 'Cancel.', studioActions: [
    { type: 'synth.play', track: { name: 'Cancelled', patches: [] } },
    { type: 'synth.stop' },
  ] });
  await runtime.settle();
  assert.equal(runtime.model.settings.ambientMusic, true);
  assert.equal(runtime.model.studio.spec.activeTrackName, ambientTitle);

  // Natural completion resets customTrackPlaying and restores the default title; explicit title after stop sticks.
  playBehavior = 'natural-end';
  for (const key of ['i', 'c', '\r']) await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  send({ type: 'agent.ended', response: 'Play.', studioActions: [
    { type: 'synth.play', track: { name: 'Night Drive', patches: [] } },
  ] });
  await runtime.settle();
  assert.equal(runtime.model.studio.customTrackPlaying, false);
  assert.equal(runtime.model.studio.spec.activeTrackName, ambientTitle);

  playBehavior = 'keep-playing';
  for (const key of ['i', 'd', '\r']) await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  send({ type: 'agent.ended', response: 'Play 2.', studioActions: [
    { type: 'synth.play', track: { name: 'Night Drive', patches: [] } },
  ] });
  await runtime.settle();
  assert.equal(runtime.model.studio.spec.activeTrackName, 'Night Drive');
  for (const key of ['i', 'e', '\r']) await runtime.press(key);
  await pulseRoom(runtime, 4.5);
  send({ type: 'agent.ended', response: 'Stop & rename.', studioActions: [
    { type: 'synth.stop' },
    { type: 'studio.configure', spec: { activeTrackName: 'Ambient Custom' } },
  ] });
  await runtime.settle();
  assert.equal(runtime.model.studio.customTrackPlaying, false);
  assert.equal(runtime.model.studio.spec.activeTrackName, 'Ambient Custom');
});

test('Studio keyboard mixer controls are disabled when mixerRow is hidden on short terminals', async t => {
  const ctx = initDefaultContext();
  const params = [];
  let started = 0;
  let stopped = 0;
  const player = {
    available: true,
    start() { started += 1; },
    stop() { stopped += 1; },
    setParams(next) { params.push(next); },
  };
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, undefined,
    [], undefined, 0, undefined, undefined, player), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 9);
  await runtime.press('\x1b[19~'); // F8 open Studio
  await runtime.settle();
  assert.equal(runtime.model.studio.spec.visible, true);

  await runtime.press('\x1b[A'); // Up arrow should NOT adjust hidden mixer
  await runtime.press('\x1b[C'); // Right arrow should NOT change mixer selection
  await runtime.settle();
  assert.deepEqual(params, []);

  // Space and Escape still work when mixerRow is absent.
  await runtime.press(' ');
  await runtime.settle();
  assert.equal(stopped, 1);
  await runtime.press('\x1b');
  await runtime.settle();
  assert.equal(runtime.model.studio.spec.visible, false);
  assert.ok(started >= 0);
});

test('Studio hide actions after synth.play keep Studio hidden', async t => {
  const ctx = initDefaultContext();
  let emit;
  const track = {
    name: 'Hidden Groove',
    bpm: 120,
    loop: false,
    patches: [{ waveform: 0, cutoffHz: 1800, gain: 0.2, attackMs: 5, decayMs: 40, sustain: 0.5, releaseMs: 80 }],
    notes: [{ patch: 0, midi: 60, startBeat: 0, durationBeats: 0.5, velocity: 0.8 }],
  };
  const player = {
    available: true,
    start() {},
    stop() {},
    setParams() {},
    playTrack() { return true; },
    stopTrack() {},
  };
  const agents = {
    profiles: [{ id: 'codex', command: 'codex', args: [], input: 'stdin' }],
    recordUserTurn: fakeTurnRecorder(),
    ...fakeRoomReceipts(),
    start(_profile, _prompt, onEvent) { emit = onEvent; return { turnId: 'hide-1', dispose() {} }; },
  };
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, agents,
    [], undefined, 0, undefined, undefined, player), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 28);

  for (const key of 'i@codex play hidden\r') await runtime.press(key);
  await runtime.pulse(3.5);
  emit({ type: 'agent.ended', response: 'Playing quietly.', studioActions: [
    { type: 'synth.play', track },
    { type: 'studio.exit' },
  ] });
  await runtime.settle();
  assert.equal(runtime.model.studio.customTrackPlaying, true);
  assert.equal(runtime.model.studio.spec.visible, false);

  for (const key of 'i@codex configure hidden\r') await runtime.press(key);
  await runtime.pulse(3.5);
  emit({ type: 'agent.ended', response: 'Configured hidden.', studioActions: [
    { type: 'synth.play', track },
    { type: 'studio.configure', spec: { visible: false } },
  ] });
  await runtime.settle();
  assert.equal(runtime.model.studio.customTrackPlaying, true);
  assert.equal(runtime.model.studio.spec.visible, false);
});

test('Unreadable saved Studio track preserves conversational reply, speech, and chat log while toasting error', async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-studio-missing-'));
  const config = join(root, 'agents.json');
  const log = join(root, 'chat.jsonl');
  const script = join(root, 'reply.mjs');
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

  await writeFile(script, `
    process.stdout.write('Here goes.\\n\\n\`\`\`desk-studio\\n{"op":"synth.play","path":"missing.json"}\\n\`\`\`\\n');
  `);
  await writeFile(config, JSON.stringify({
    agents: [{ id: 'codex', command: process.execPath, args: [script], input: 'stdin' }],
  }));

  const agents = await openAgents();
  const profile = agents.profiles.find(({ id }) => id === 'codex');
  const ended = await new Promise((resolve) => {
    agents.start(profile, 'Play missing track', (event) => {
      if (event.type === 'agent.ended') resolve(event);
    }, undefined, true);
  });
  assert.equal(ended.error, undefined);
  assert.equal(ended.response, 'Here goes.');
  assert.equal(ended.spoken, 'Here goes.');
  assert.deepEqual(ended.studioActions, []);
  assert.match(ended.studioError ?? '', /missing\.json/u);

  const lines = (await readFile(log, 'utf8')).trim().split('\n').map(line => JSON.parse(line));
  assert.ok(lines.some(entry => entry.role === 'assistant' && entry.text === 'Here goes.'));

  // Verify Desk UI presents the reply flash and raises a toast without leaving workspace view.
  const ctx = initDefaultContext();
  let emitUi;
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles: [{ id: 'codex', command: 'codex', args: [], input: 'stdin' }],
    recordUserTurn: fakeTurnRecorder(),
    ...fakeRoomReceipts(),
    start(_p, _prompt, onEvent) { emitUi = onEvent; return { turnId: 'err-1', dispose() {} }; },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 28);
  for (const key of 'i@codex play\r') await runtime.press(key);
  await runtime.pulse(3.5);
  emitUi(ended);
  await runtime.settle();
  assert.equal(runtime.model.view, 'workspace');
  assert.match(runtime.model.flash?.text ?? '', /Here goes\./u);
  assert.ok(runtime.model.notifications.items.some(item => item.title === 'Studio playback failed'));
});

test('openAgents does not hijack standalone start() turns after unanswered recordUserTurn and preserves valid profiles on stale defaultAgent (P-9b, R-13)', async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-turn-hijack-'));
  const config = join(root, 'agents.json');
  const log = join(root, 'chat.jsonl');
  const script = join(root, 'echo-reply.mjs');
  const previousConfig = process.env.DESK_AGENTS_CONFIG;
  const previousLog = process.env.DESK_CHAT_LOG;
  const previousState = process.env.XDG_STATE_HOME;
  process.env.DESK_AGENTS_CONFIG = config;
  process.env.DESK_CHAT_LOG = log;
  process.env.XDG_STATE_HOME = root;
  t.after(() => {
    if (previousState === undefined) delete process.env.XDG_STATE_HOME;
    else process.env.XDG_STATE_HOME = previousState;
    if (previousConfig === undefined) delete process.env.DESK_AGENTS_CONFIG;
    else process.env.DESK_AGENTS_CONFIG = previousConfig;
    if (previousLog === undefined) delete process.env.DESK_CHAT_LOG;
    else process.env.DESK_CHAT_LOG = previousLog;
  });

  await writeFile(script, "process.stdout.write('standalone reply\\n');\n");
  await writeFile(config, JSON.stringify({
    defaultAgent: 'stale-removed-profile',
    agents: [{ id: 'codex', command: process.execPath, args: [script], input: 'stdin' }],
  }));

  const agents = await openAgents();
  // R-13: stale defaultAgent surfaces a configError warning without discarding valid configured profiles!
  assert.equal(agents.profiles.length, 1);
  assert.equal(agents.profiles[0]?.id, 'codex');
  assert.equal(agents.defaultAgent, undefined);
  assert.match(agents.configError ?? '', /defaultAgent/u);

  // P-9b: unanswered floor recordUserTurn('turn A') followed by standalone start(..., 'prompt B', ..., undefined, true)
  const unansweredTurnId = await agents.recordUserTurn('unanswered floor remark');
  let standaloneTurnId;
  const ended = await new Promise((resolve) => {
    const handle = agents.start(agents.profiles[0], 'standalone prompt B', (event) => {
      if (event.type === 'agent.ended') resolve(event);
    }, undefined, true);
    standaloneTurnId = handle.turnId;
  });
  assert.equal(ended.error, undefined);
  assert.notEqual(standaloneTurnId, unansweredTurnId);

  const entries = (await readFile(log, 'utf8')).trim().split('\n').map((line) => JSON.parse(line));
  const promptBUser = entries.find((e) => e.role === 'user' && e.text === 'standalone prompt B');
  const promptBReply = entries.find((e) => e.role === 'assistant' && e.text.trim() === 'standalone reply');
  assert.ok(promptBUser !== undefined, 'standalone prompt B must be recorded as a user message in chat.jsonl');
  assert.equal(promptBUser.turn, standaloneTurnId);
  assert.equal(promptBReply?.turn, standaloneTurnId);

  // P-9r2 (a): unanswered floor recordUserTurn('same prompt') followed by standalone start(..., 'same prompt', ..., undefined, true)
  const samePromptFloorTurn = await agents.recordUserTurn('same prompt check');
  let samePromptStandaloneTurn;
  await new Promise((resolve) => {
    const handle = agents.start(agents.profiles[0], 'same prompt check', (event) => {
      if (event.type === 'agent.ended') resolve(event);
    }, undefined, true);
    samePromptStandaloneTurn = handle.turnId;
  });
  assert.notEqual(samePromptStandaloneTurn, samePromptFloorTurn, 'standalone start() with matching text must not hijack unanswered floor turnId');

  // P-9r2 (b): answered floor turn followed by standalone start(..., 'ping', ..., undefined, true)
  const answeredFloorTurn = await agents.recordUserTurn('ping');
  await new Promise((resolve) => {
    agents.start(agents.profiles[0], 'ping', (event) => {
      if (event.type === 'agent.ended') resolve(event);
    }, answeredFloorTurn, false);
  });
  let postAnsweredStandaloneTurn;
  await new Promise((resolve) => {
    const handle = agents.start(agents.profiles[0], 'ping', (event) => {
      if (event.type === 'agent.ended') resolve(event);
    }, undefined, true);
    postAnsweredStandaloneTurn = handle.turnId;
  });
  assert.notEqual(postAnsweredStandaloneTurn, answeredFloorTurn, 'standalone start() after answered floor turn must not hijack completed floor turnId');

  const allEntries = (await readFile(log, 'utf8')).trim().split('\n').map((line) => JSON.parse(line));
  const samePromptUsers = allEntries.filter((e) => e.role === 'user' && e.text === 'same prompt check');
  const pingUsers = allEntries.filter((e) => e.role === 'user' && e.text === 'ping');
  assert.equal(samePromptUsers.length, 2, 'both floor and standalone same-prompt user turns must be recorded');
  assert.equal(pingUsers.length, 2, 'both floor and standalone ping user turns must be recorded');
});

test('bidChatAgent preserves chronological interleaving without duplicating unanswered session turns and capture attributes exact recent sources (BP-F-2c, BP-F-3)', async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-bid-chronology-'));
  const config = join(root, 'agents.json');
  const log = join(root, 'chat.jsonl');
  const bidEchoScript = join(root, 'bid-echo.mjs');
  const previousConfig = process.env.DESK_AGENTS_CONFIG;
  const previousLog = process.env.DESK_CHAT_LOG;
  const previousState = process.env.XDG_STATE_HOME;
  process.env.DESK_AGENTS_CONFIG = config;
  process.env.DESK_CHAT_LOG = log;
  process.env.XDG_STATE_HOME = root;
  t.after(() => {
    if (previousState === undefined) delete process.env.XDG_STATE_HOME;
    else process.env.XDG_STATE_HOME = previousState;
    if (previousConfig === undefined) delete process.env.DESK_AGENTS_CONFIG;
    else process.env.DESK_AGENTS_CONFIG = previousConfig;
    if (previousLog === undefined) delete process.env.DESK_CHAT_LOG;
    else process.env.DESK_CHAT_LOG = previousLog;
  });

  const capturedStdinFile = join(root, 'last-stdin.txt');
  await writeFile(
    bidEchoScript,
    `import { writeFileSync } from 'node:fs';
let buf = '';
process.stdin.setEncoding('utf8');
process.stdin.on('data', (c) => { buf += c; });
process.stdin.on('end', () => {
  writeFileSync(${JSON.stringify(capturedStdinFile)}, buf);
  process.stdout.write('{"pass":false,"score":8,"reason":"ok"}\\n');
});\n`,
  );
  await writeFile(config, JSON.stringify({
    agents: [{ id: 'codex', command: process.execPath, args: [bidEchoScript], input: 'stdin' }],
  }));

  await writeFile(
    log,
    [
      { turn: 'pre-0', role: 'assistant', agent: 'agy', text: 'Pre-session context' },
      { turn: 'turn-1', role: 'user', agent: 'floor', text: 'unanswered remark alpha' },
      { turn: 'turn-2', role: 'user', agent: 'codex', text: '/tool use check-utf8' },
      { turn: 'turn-2', role: 'assistant', agent: 'codex', text: 'Tool output 2' },
      { turn: 'turn-3', role: 'user', agent: 'floor', text: 'second question beta' },
    ].map((e) => JSON.stringify(e)).join('\n') + '\n',
  );

  const capturedAttempts = [];
  const agents = await openAgents((attempt) => {
    capturedAttempts.push(attempt);
    return { ended() {} };
  });

  await agents.bid(agents.profiles[0], [
    { sender: { id: 'earthling', isHuman: true }, text: 'unanswered remark alpha', turnId: 'turn-1' },
    { sender: { id: 'earthling', isHuman: true }, text: 'second question beta', turnId: 'turn-3' },
  ]);
  const bidStdin = await readFile(capturedStdinFile, 'utf8');
  const bidPayload = JSON.parse(bidStdin.split('\n\n').at(-1));
  assert.deepEqual(
    bidPayload.window.map((m) => m.text),
    [
      'Pre-session context',
      'unanswered remark alpha',
      '/tool use check-utf8',
      'Tool output 2',
      'second question beta',
    ],
  );

  await new Promise((resolve) => {
    agents.start(agents.profiles[0], 'standalone check', (event) => {
      if (event.type === 'agent.ended') resolve(event);
    }, undefined, true);
  });
  assert.equal(capturedAttempts.length, 1);
  const startStdin = await readFile(capturedStdinFile, 'utf8');
  const startPayload = JSON.parse(startStdin.split('\n\n').at(-1));
  assert.equal(capturedAttempts[0].context.recent.length, startPayload.history.length);
  assert.equal(
    capturedAttempts[0].context.recent.every((entry) => entry.turn !== 'standalone check'),
    true,
  );
});

test('Desk shows partial words and speaks completed sentences once before and after completion', async t => {
  const ctx = initDefaultContext();
  const spoken = [];
  let send;
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles: [{ id: 'codex', command: 'codex', args: [], input: 'stdin' }], defaultAgent: 'codex',
    recordUserTurn: fakeTurnRecorder(),
    ...fakeRoomReceipts(),
    start(_, prompt, emit) { send = emit; return { turnId: '1', dispose() {} }; },
  }, undefined, {
    engines: ['test'], canInstallKokoro: false,
    async speak(_, text) { spoken.push(text); },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'ihi\r') await runtime.press(key);
  await pulseRoom(runtime, 0.01);
  send({ type: 'agent.output', text: 'Diagnostic.', replyDelta: '' });
  send({ type: 'agent.output', text: 'DESK_TOOL something.' });
  send({ type: 'agent.output', text: 'Working.', replace: true, toolProgress: true });
  send({ type: 'agent.output', text: 'First' });
  await runtime.settle();
  assert.match(runtime.model.flash.text, /First$/);
  const rows = Array.from({ length: 24 }, (_, row) => runtime.frame.getRow(row).map(cell => cell.char).join(''));
  assert.match(rows.join('\n'), /First/);
  assert.deepEqual(spoken, []);
  send({ type: 'agent.output', text: '. Second' });
  await runtime.settle();
  assert.deepEqual(spoken, ['First.']);
  send({ type: 'agent.ended', response: 'First. Second' });
  await runtime.settle();
  assert.deepEqual(spoken, ['First.', 'Second']);
});

test('Ctrl+X cancels active narration and drops queued sentences and late output', async t => {
  const ctx = initDefaultContext();
  const spoken = [];
  let send;
  let active;
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles: [{ id: 'codex', command: 'codex', args: [], input: 'stdin' }], defaultAgent: 'codex',
    recordUserTurn: fakeTurnRecorder(),
    ...fakeRoomReceipts(),
    start(_, prompt, emit) { send = emit; return { turnId: '1', dispose() {} }; },
  }, undefined, {
    engines: ['test'], canInstallKokoro: false,
    speak(_, text, engine, signal) {
      active = signal;
      spoken.push(text);
      return new Promise(resolve => signal.addEventListener('abort', resolve, { once: true }));
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'ihi\r') await runtime.press(key);
  await pulseRoom(runtime, 0.01);
  send({ type: 'agent.output', text: 'First.' });
  await runtime.settle();
  send({ type: 'agent.output', text: ' Second.' });
  await runtime.settle();
  assert.deepEqual(spoken, ['First.']);
  await runtime.press('\x18');
  send({ type: 'agent.ended', response: 'First. Second. Third.' });
  await runtime.settle();
  assert.equal(active.aborted, true);
  assert.deepEqual(spoken, ['First.']);
  assert.equal(runtime.model.flash, undefined);
});

test('Natural mode pauses one speaker for one listener and resumes without replay', async t => {
  const ctx = initDefaultContext();
  const events = [];
  const profiles = ['codex', 'agy', 'grok'].map(id => ({ id, command: id, args: [], input: 'stdin' }));
  let send;
  let end;
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles,
    recordUserTurn: fakeTurnRecorder(),
    ...fakeRoomReceipts(),
    start(_, prompt, emit) { send = emit; return { turnId: 'talk', dispose() {} }; },
    async interject(profile, context) {
      events.push([profile.id, context.speaker, context.text]);
      return { kind: 'INTERRUPT', text: 'Check the units.' };
    },
  }, undefined, {
    engines: ['test'], canInstallKokoro: false,
    async speak(source, text, engine, signal, level, caption) {
      events.push(source);
      if (source !== 'desk-codex') { caption(text); return; }
      caption(text, () => {
        events.push('pause');
        return () => events.push('resume');
      });
      await new Promise(resolve => { end = resolve; });
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(110, 48);
  await runtime.press('\x1bOQ');
  for (let i = 0; i < 12; i++) await runtime.press('\x1b[B');
  await runtime.press('\x1b[C');
  assert.equal(runtime.model.settings.dynamics, 'Natural');
  await runtime.press('\x1b');
  for (const key of 'i@codex hello\r') await runtime.press(key);
  await runtime.pulse(0.01);
  send({ type: 'agent.ended', response: 'It takes five seconds.' });
  await new Promise(resolve => setImmediate(resolve));
  await runtime.settle();
  assert.deepEqual(events, ['desk-codex', ['agy', 'codex', 'It takes five seconds.'],
    ['grok', 'codex', 'It takes five seconds.'], 'pause', 'desk-agy', 'resume']);
  end();
  await runtime.settle();
});
