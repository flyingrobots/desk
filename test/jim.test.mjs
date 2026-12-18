import assert from 'node:assert/strict';
import { test } from 'node:test';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { Project } from '../dist/node-project.js';

const kit = process.env.DESK_PURE_TOOLS_TEST;
test('Jim opens a real attachment and publishes only on explicit save, preserving the prompt', {
  skip: !kit || !process.env.DESK_JIM_ROOT,
}, async t => {
  const { openJim } = await import('../dist/node-jim.js');
  const root = await mkdtemp(join(tmpdir(), 'desk-jim-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const project = new Project(root, kit);
  await project.transact('human:local', [{ op: 'create', path: 'song.txt', text: 'hello' }]);
  const ctx = initDefaultContext();
  let notify;
  const draft = {
    subscribeToDraft(handler) { notify = handler; return { dispose() {} }; },
    dispatch({ text }) { notify({ type: 'draft.changed', text, revision: 1n }); },
  };
  const app = createDeskApp(ctx, draft, undefined, { profiles: [], project }, [], undefined, 0,
    undefined, undefined, undefined, openJim);
  const runtime = await testRuntime(app, { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 30);
  const screen = () => Array.from({ length: 30 }, (_, i) => runtime.frame.getRow(i).map(c => c.char).join('')).join('\n');
  for (const key of ['i', 'z', '\x1b[20~']) await runtime.press(key);
  await runtime.settle();
  assert.match(screen(), /song.txt/);
  await runtime.press('\r');
  await runtime.settle();
  assert.match(screen(), /NORMAL/);
  for (const key of ['i', 'x', '\x1b']) await runtime.press(key);
  assert.match(screen(), /xhello/);
  assert.equal((await project.read()).files[0].source, 'hello');
  await runtime.press('\x1b[21~');
  await runtime.settle();
  const state = await new Project(root, kit).read();
  assert.deepEqual(state.history.map(f => f.source), ['hello', 'xhello']);
  await runtime.press('\x1b[20~');
  await runtime.press('y');
  assert.equal(runtime.model.text, 'zy');
  await runtime.press('\x1b[19~');
  assert.equal(runtime.model.focus.active, 'studio');
  await runtime.press('\x1b[20~');
  await runtime.settle();
  assert.equal(runtime.model.focus.active, 'jim');
  await runtime.press('\x1b[B');
  assert.equal(runtime.model.studio.mix, undefined);
  await runtime.press('\x1b[20~');
  assert.equal(runtime.model.focus.active, 'studio');
  await runtime.press('\x1b[B');
  assert.equal(runtime.model.studio.mix.bassWeight, 0.8);
  await runtime.press('\t');
  await runtime.press('\x1b[20~');
  await runtime.settle();
  await runtime.press('\x1b[20~');
  assert.equal(runtime.model.focus.active, 'main');
  await runtime.press('a');
  assert.equal(runtime.model.text, 'zya');
});

test('Jim protects agent originals and retains unsaved edits after a conflicting Echo revision', {
  skip: !kit || !process.env.DESK_JIM_ROOT,
}, async t => {
  const { openJim } = await import('../dist/node-jim.js');
  const { ProjectEditor } = await import('../dist/ui/project-editor.js');
  const root = await mkdtemp(join(tmpdir(), 'desk-jim-fork-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const project = new Project(root, kit);
  await project.transact('ada', [{ op: 'create', path: 'song.json', text: '{}' }]);
  const ctx = initDefaultContext();
  const editor = new ProjectEditor(project, openJim);
  t.after(() => editor.dispose());
  await editor.load()(() => {});
  async function press(...keys) {
    for (const key of keys) {
      const command = editor.key({ type: 'key', key, ctrl: false, alt: false, shift: false }, 100, 30);
      if (typeof command === 'function') await command(() => {});
    }
  }
  const row = y => editor.draw(ctx, 100, 30).getRow(y).map(c => c.char).join('');
  await press('enter', 'f10');
  assert.match(row(29), /Read only/);
  await press('f9', 'f', ...'mix.json', 'enter');
  assert.match(row(3), /mix.json.*human:local/);
  await press('enter', 'i', 'x', 'escape');
  await project.transact('human:local', [{ op: 'replace', path: 'mix.json', revision: 1, text: '[]' }]);
  await press('f10');
  assert.match(row(29), /revision|stale/iu);
  assert.match(Array.from({ length: 30 }, (_, i) => row(i)).join('\n'), /x\{\}/);
  assert.deepEqual((await project.read()).files.map(f => f.source), ['{}', '[]']);
  await press('f9');
  assert.match(row(29), /discard/);
});
