import assert from 'node:assert/strict';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { typingSounds, defaultTyping } from '../dist/typing.js';
import { initialSettings, settingsKey } from '../dist/ui/settings.js';

test('only edits and submit sound in the composer', async t => {
  const ctx = initDefaultContext();
  let publish, paste;
  const notes = [];
  const engine = {
    subscribeToDraft(handler) { publish = handler; return { dispose() {} }; },
    dispatch(command) {
      if (command.type === 'prompt.submit') return { type: 'prompt.submitted', text: command.text };
      publish({ type: 'draft.changed', text: command.text, revision: 1n });
    },
  };
  const runtime = await testRuntime(createDeskApp(ctx, engine, undefined, undefined, [], undefined, 0,
    undefined, receive => { paste = receive; return { dispose() {} }; }, undefined, undefined,
    { play: note => notes.push(note), now: () => 100 }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.press('i');
  await runtime.press('a');
  await runtime.press('A');
  await runtime.press('\x7f');
  await runtime.press(' ');
  paste('silent');
  await runtime.settle();
  await runtime.press('\r');
  assert.deepEqual(notes.map(n => n.midi), [62, 74, 62, 50, 50, 53, 57]);
});

test('rapid notes soften and follow the ambient root across the stereo field', () => {
  let time = 0;
  const notes = [];
  const sounds = typingSounds({ now: () => time, play: note => notes.push(note) });
  sounds.key('q', false, defaultTyping);
  time += 35;
  sounds.key('p', false, defaultTyping);
  time += 500;
  sounds.key('q', false, defaultTyping, 41);
  const [first, last, tuned] = notes;
  assert.deepEqual([first.midi, last.midi, tuned.midi], [74, 96, 77]);
  assert.ok(first.pan < 0 && last.pan > 0);
  assert.ok(first.duration > last.duration && first.gain > last.gain);
});

test('Kitten voices are distinct and a burst does not queue every token', () => {
  let time = 0;
  const notes = [];
  const sounds = typingSounds({ now: () => time, play: note => notes.push(note) });
  for (const id of ['codex', 'grok', 'local', 'agy']) {
    sounds.reply(id, 'Hello', defaultTyping);
    sounds.reply(id, 'world', defaultTyping);
  }
  time = 125;
  sounds.reply('agy', 'again', defaultTyping);
  assert.deepEqual(notes.map(n => n.voice), [0, 2, 1, 3, 3]);
});

test('the settings drawer can mute either source and change the keyboard patch', () => {
  let panel = { ...initialSettings, typing: defaultTyping };
  const notes = [];
  const sounds = typingSounds({ now: () => 0, play: note => notes.push(note) });
  for (const key of ['end', 'left', 'left', 'up', 'right']) panel = settingsKey(panel, { key });
  sounds.reply('local', 'silent', panel.typing);
  sounds.key('a', false, panel.typing);
  for (const key of ['up', 'left', 'left', 'left', 'down', 'down', 'right']) panel = settingsKey(panel, { key });
  sounds.key('a', false, panel.typing);
  sounds.reply('codex', 'hello', panel.typing);
  assert.deepEqual(notes.map(n => [n.voice, n.gain]), [[1, 40], [0, 10]]);
});
