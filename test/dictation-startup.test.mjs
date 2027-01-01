import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import test from 'node:test';
import { openDictation } from '../dist/node-dictation.js';
import { microphoneLabel } from '../dist/dictation.js';

test('a ready model with a blocked microphone reports the input failure and releases the worker', { timeout: 4000 }, async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const child = spawn(process.execPath, ['-e', `
    process.stdin.once('data', () => console.log(JSON.stringify({ready:true})));
    process.stdin.resume();
  `], { stdio: ['pipe', 'pipe', 'ignore'] });
  const closed = once(child, 'close');
  const port = openDictation(() => child);
  t.after(() => port.cancel());
  const events = [];
  const first = new Promise(resolve => port.start('Parakeet', event => {
    events.push(event);
    resolve(event);
  }));
  const state = await first;
  assert.deepEqual(state, { phase: 'opening' });
  assert.match(microphoneLabel('Parakeet', state), /Opening microphone/);
  t.mock.timers.tick(10_000);
  assert.match(events[1]?.error ?? '', /microphone.*permission/i);
  await closed;
  assert.equal(events.length, 2);
});

test('only Whisper receives the active participant prompt', async () => {
  for (const name of ['Whisper', 'Parakeet']) {
    let request;
    const child = spawn(process.execPath, ['-e', 'process.stdin.resume()'], { stdio: ['pipe', 'pipe', 'ignore'] });
    const closed = once(child, 'close');
    const port = openDictation((engine, prompt) => {
      request = [engine, prompt];
      return child;
    });
    try {
      port.start(name, () => {}, true, ['codex', 'grok', 'local']);
      assert.deepEqual(request, [name, name === 'Whisper' ? 'codex, grok, local' : '']);
    } finally {
      port.cancel();
      await closed;
    }
  }
});
