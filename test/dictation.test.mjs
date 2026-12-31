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
