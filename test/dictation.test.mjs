import assert from 'node:assert/strict';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';

async function composer(t) {
  const ctx = initDefaultContext();
  let publish;
  const commands = [];
  const engine = {
    subscribeToDraft(handler) { publish = handler; return { dispose() {} }; },
    dispatch(command) {
      commands.push(command);
      if (command.type === 'prompt.submit') return { type: 'prompt.submitted', text: command.text };
      if (command.type === 'draft.replace') publish({ type: 'draft.changed', text: command.text, revision: 1n });
    },
  };
  const turns = [];
  const mic = {
    start(name, receive) { turns.push({ name, receive }); },
    finish() { turns.at(-1).finished = true; },
    cancel() { if (turns.length) turns.at(-1).cancelled = true; },
  };
  const app = createDeskApp(ctx, engine, undefined, undefined, [], undefined, 0, undefined,
    undefined, undefined, undefined, undefined, mic);
  const runtime = await testRuntime(app, { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(90, 25);
  return { runtime, turns, commands };
}

test('Ctrl+D inserts a reviewed dictation between existing words without sending', async t => {
  const { runtime, turns, commands } = await composer(t);
  for (const key of ['i', 'a', 'b', '\x1b[D', '\x04']) await runtime.press(key);
  assert.equal(turns.length, 1);
  assert.equal(turns[0].name, 'Parakeet');
  turns[0].receive({ phase: 'listening', level: 0.5 });
  await runtime.settle();
  assert.equal(runtime.model.mic?.phase, 'listening');
  await runtime.press('\r');
  await runtime.press('\x04');
  assert.equal(turns[0].finished, true);
  turns[0].receive({ text: ' middle ' });
  await runtime.settle();
  assert.equal(runtime.model.text, 'a middle b');
  assert.equal(runtime.model.cursor, 9);
  assert.deepEqual(commands.map(c => c.type), ['draft.replace', 'draft.replace', 'draft.replace']);
});

test('Escape discards the recording and late text cannot enter the next draft', async t => {
  const { runtime, turns, commands } = await composer(t);
  await runtime.press('\x04');
  await runtime.press('\x1b');
  assert.equal(turns[0]?.cancelled, true);
  await runtime.press('\x04');
  turns[0].receive({ text: 'stale' });
  turns[1].receive({ error: 'No microphone found.' });
  await runtime.settle();
  assert.deepEqual(commands, []);
  assert.equal(runtime.model.mic, undefined);
});

test('F2 selects Whisper and Ctrl+X cancels the active microphone', async t => {
  const { runtime, turns, commands } = await composer(t);
  for (const key of ['\x1bOQ', '\x1b[F', '\x1b[C', '\x1b', '\x04']) await runtime.press(key);
  assert.equal(turns[0]?.name, 'Whisper');
  turns[0].receive({ phase: 'listening', level: 0.25 });
  await runtime.settle();
  const status = runtime.frame.getRow(0).map(cell => cell.char).join('');
  assert.match(status, /MIC ▰{5}▱{5} +Ctrl\+D finish/);
  await runtime.press('\x18');
  assert.equal(turns[0].cancelled, true);
  assert.deepEqual(commands, []);
});

test('typing restarts the two-second clock and keeps the composer ready for more', async t => {
  const { runtime, commands } = await composer(t);
  const sent = () => commands.filter(c => c.type === 'prompt.submit').map(c => c.text);
  await runtime.press('i');
  await runtime.press('a');
  await runtime.pulse(1.999);
  await runtime.press('b');
  await runtime.pulse(1.999);
  assert.deepEqual(sent(), []);
  await runtime.pulse(0.001);
  assert.deepEqual(sent(), ['ab']);
  await runtime.press('c');
  await runtime.press('\r');
  assert.equal(runtime.model.editorLayer, undefined);
  await runtime.press('\r');
  await runtime.pulse(3);
  assert.deepEqual(sent(), ['ab', 'c']);
});

test('speech endpoint sends one completed transcript without another pause', async t => {
  const { runtime, turns, commands } = await composer(t);
  await runtime.press('\x04');
  turns[0].receive({ text: 'hello there', paused: true });
  await runtime.settle();
  assert.deepEqual(commands.filter(c => c.type === 'prompt.submit').map(c => c.text), ['hello there']);
});

test('manual mode, Escape, and tool requests keep drafts private while idle', async t => {
  const { runtime, commands } = await composer(t);
  for (const key of 'i/tool create') await runtime.press(key);
  await runtime.pulse(3);
  assert.equal(runtime.model.view, 'workspace');
  for (let i = 0; i < 12; i++) await runtime.press('\x7f');
  await runtime.press('a');
  await runtime.press('\x1b');
  await runtime.pulse(3);
  await runtime.press('i');
  await runtime.press('\x14');
  await runtime.press('b');
  await runtime.pulse(3);
  assert.equal(runtime.model.text, 'ab');
  assert.equal(commands.some(c => c.type === 'prompt.submit'), false);
});
