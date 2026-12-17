import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { openAgents, parseAgentProfiles } from '../dist/node-agents.js';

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
    start(profile, prompt, emit) {
      return loaded.start(profile, prompt, (event) => {
        emit(event);
        if (event.type === 'agent.ended') ended(event);
      });
    },
  }, undefined, speech), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  await runtime.press('\x1bOQ');
  await runtime.press('\x1b[F');
  await runtime.press('\x1b[A');
  await runtime.press('\x1b[A');
  await runtime.press('\r');
  assert.equal(runtime.model.settings.agent, 'echo');
  await runtime.press('\x1b');

  await runtime.press('i');
  for (const key of '@agy hello $(date)') await runtime.press(key);
  await runtime.press('\r');
  assert.equal((await finished).error, undefined);
  await runtime.settle();
  assert.equal(runtime.model.agentRun.id, 'agy');
  assert.equal(runtime.model.agentRun.output.includes('diagnostic'), true);
  assert.equal(runtime.model.agentRun.running, false);
  assert.equal(runtime.model.settings.agent, 'echo');
  assert.equal(runtime.model.text, '');
  assert.equal(runtime.model.view, 'workspace');
  assert.equal(runtime.model.flash.text, '[AI] agy\nReply: hello $(date)');
  const readFrame = () => Array.from({ length: 24 }, (_, row) => runtime.frame.getRow(row).map(({ char }) => char).join(''));
  assert.doesNotMatch(readFrame().join('\n'), /Reply: hello/u);
  assert.match(readFrame()[Math.floor(24 * 0.27) - 1], /[⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏]/u);
  beginSpeaking();
  await runtime.settle();
  const frame = readFrame();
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
  const payload = JSON.parse(echoed.split('\n\n')[1]);
  assert.equal(payload.current.text, 'line one\nline two');
  assert.equal(payload.history.length, 15);
  assert.equal(payload.history[0].text, 'Earlier 2');
  assert.equal(payload.history.at(-1).text, 'Reply: hello $(date)');
  const entries = await readLog();
  assert.equal(entries.at(-2).text, 'line one\nline two');
  assert.equal(entries.at(-1).text, echoed);
});

test('Desk alternates open prompts and sequences both agents within one turn', async (t) => {
  const ctx = initDefaultContext();
  const calls = [];
  const profiles = ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' }));
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    profiles, defaultAgent: 'codex',
    start(profile, prompt, emit, priorTurn) {
      const turnId = priorTurn ?? String(calls.length + 1);
      calls.push({ id: profile.id, prompt, priorTurn, turnId, emit });
      return { turnId, dispose() {} };
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  async function submit(prompt) {
    await runtime.press('i');
    for (const key of prompt) await runtime.press(key);
    await runtime.press('\r');
  }
  async function finish() {
    calls.at(-1).emit({ type: 'agent.ended', response: 'The stars are out.' });
    await runtime.settle();
  }

  await submit('first');
  await finish();
  await submit('Codex, direct');
  await finish();
  await submit('second');
  await finish();
  await runtime.resize(100, 24);
  await submit('@both together');
  await runtime.pulse(0.1);
  const rowText = (row) => runtime.frame.getRow(row).map(({ char }) => char).join('');
  assert.match(rowText(0), /Speaking order  1\. codex  2\. agy/u);
  assert.match(rowText(Math.floor(24 * 0.27) - 1), /☝/u);
  await finish();
  assert.deepEqual(calls.map(({ id }) => id), ['codex', 'codex', 'agy', 'codex']);
  await runtime.pulse(1);
  assert.equal(calls.length, 4);
  await runtime.pulse(3);
  assert.equal(calls.length, 5);
  assert.doesNotMatch(rowText(0), /Speaking order/u);
  const [first, second] = calls.slice(-2);
  assert.equal(second.id, 'agy');
  assert.equal(second.prompt, 'together');
  assert.equal(second.priorTurn, first.turnId);
  await finish();
  await runtime.pulse(3);
  assert.equal(calls.length, 5);
});
