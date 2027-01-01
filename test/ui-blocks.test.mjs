import assert from 'node:assert/strict';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { packBlock, packSurface } from '@flyingrobots/bijou-rune';
import { createDeskApplication } from '../dist/desk-application.js';
import { key } from '../dist/blocks/view.js';
import { launchpadScene } from '../dist/ui/launchpad.scene.js';
import { welcomeScene } from '../dist/ui/welcome.scene.js';

function mount() {
  const ctx = initDefaultContext();
  const session = {
    engine: { subscribeToDraft() { return { dispose() {} }; }, dispatch() {} },
    flybys: [], bunnySeed: 0,
  };
  const app = createDeskApplication({ ...ctx, runtime: { ...ctx.runtime, columns: 100, rows: 34 } }, { boot: async () => session });
  const [boot] = app.init();
  const [title] = app.update({ type: 'boot.ready', session }, boot);
  const [workspace] = app.update(key('enter'), title);
  return { app, boot, title, workspace };
}
const flatten = node => [node, ...node.children.flatMap(flatten)];

function present(app, model) {
  const { root, bindings, surface } = app.viewBlocks(model);
  const frame = packSurface(surface);
  assert.deepEqual(frame, packSurface(app.view(model)));
  const nodes = flatten(packBlock(root, bindings));
  return {
    nodes,
    find(name) { return nodes.find(n => n.name === name); },
    press(command) {
      assert.ok(nodes.some(n => n.command === command), 'Missing active command ' + command);
      return bindings.get(command).reduce((m, event) => app.update(event, m)[0], model);
    },
  };
}

test('the title projects the running field and vector mark, and enables entry only after boot', () => {
  const { app, boot, title } = mount();
  assert.equal(present(app, boot).nodes.some(n => n.command === 'welcome.enter'), false);
  const first = present(app, title);
  assert.equal(first.find('Wordmark').role, 'brand');
  assert.equal(first.find('ContourField').role, 'contours');
  assert.equal(first.find('ContourField').palette.length, 5);
  assert.ok(!first.nodes.some(n => n.image));
  const later = present(app, { ...title, elapsed: 0.5 });
  assert.notEqual(later.find('ContourField').value, first.find('ContourField').value);
  assert.equal(later.press('welcome.enter').screen, 'cosmos');
});

test('each title print carries local time and keeps the native Enter action', () => {
  for (const scene of [1, 2, 3, 4]) {
    const { app, title } = mount();
    const frame = present(app, { ...title, elapsed: scene * 12 + 2.5 });
    const print = frame.find('TitlePrint');
    assert.equal(print.role, 'title-art');
    assert.deepEqual(print.samples, [scene]);
    assert.equal(print.value, 2.5);
    assert.equal(print.palette.length, 8);
    assert.equal(frame.find('Wordmark').role, 'brand');
    assert.equal(frame.press('welcome.enter').screen, 'cosmos');
  }
});

test('the workspace exposes mesh topology, projected vertices and a star field', () => {
  const { app, workspace } = mount();
  const frame = present(app, { ...workspace, knotArrivalTime: 4 });
  const meshes = frame.nodes.filter(n => n.role === 'mesh');
  assert.equal(meshes.length, 2);
  for (const { points, faces } of meshes) {
    assert.ok(points.length && faces.length);
    assert.ok(points.every(p => p.length === 5 && p.every(Number.isFinite)));
    assert.ok(faces.every(f => f.length === 3 && f.every(i => points[i])));
  }
  assert.equal(frame.find('Starfield').role, 'stars');
  assert.ok(!frame.nodes.some(n => n.image));
});

test('chat contains an actionable composer, a grapheme-aware cursor and selectable cards', () => {
  const { app, workspace } = mount();
  const open = present(app, workspace).press('chat.toggle');
  const records = ['first', 'second'].map(title => ({ title, key: title, details: 'hello' }));
  const chat = { ...open.chat, progress: 1, snapshot: { status: 'ready', records } };
  const frame = present(app, { ...open, chat });
  assert.equal(frame.find('TextEntry').role, 'input');
  assert.equal(frame.press('Chat log.open.1').chat.detail.title, 'second');
  const editor = frame.press('entry.open');
  assert.notEqual(editor.editorLayer, undefined);
  const draft = present(app, { ...editor, text: '鳥v', cursor: 1 });
  assert.equal(draft.find('DraftLine').label, '鳥▏v');
});

test('opening commands revokes the covered controls without sending any key events to Rune', () => {
  const { app, workspace } = mount();
  const [modal] = app.update(key('k', true), workspace);
  const { nodes, press } = present(app, modal);
  const controls = nodes.filter(n => n.command);
  assert.ok(controls.length);
  assert.ok(controls.every(n => n.command.startsWith('commands.')));
  assert.ok(!nodes.some(n => n.type === 'key' || n.bindings));
  const [filtered] = app.update(key('q'), modal);
  assert.ok(present(app, filtered).find('Input').children.some(n => n.role === 'text' && n.label === 'q▏'));
  assert.ok(!press('commands.close').commands);
});

test('drawers and alternate workspaces keep their own native components', () => {
  const { app, workspace } = mount();
  for (const [name, component] of [
    ['studio', 'MixerChannel'], ['history', 'RecordList'], ['settings', 'Preference'], ['project', 'ProjectActivity'],
  ]) {
    const model = { ...workspace, focus: { ...workspace.focus, active: name },
      [name]: { ...workspace[name], open: true, progress: 1 } };
    assert.ok(present(app, model).find(component), component);
  }
  for (const [view, component] of [['theme-playground', 'ThemeSwatch'], ['agent-output', 'AgentOutput']]) {
    assert.ok(present(app, { ...workspace, view }).find(component), component);
  }
  const [debug] = app.update(key('f5'), workspace);
  assert.ok(present(app, debug).find('DebugPalette'));
});

test('Wesley shortcuts and the native controls enter the same Desk states', () => {
  for (const scene of [welcomeScene, launchpadScene]) {
    for (const { command, keybindings, targetNodeId } of scene.actions) {
      const { app, title, workspace } = mount();
      const model = scene === welcomeScene ? title : workspace;
      const { nodes, press } = present(app, model);
      const label = scene.nodes.find(n => n.id === targetNodeId).text.fallback;
      assert.equal(nodes.find(n => n.command === command)?.label, label, command);
      const clicked = press(command);
      const keyboard = mount();
      const state = scene === welcomeScene ? keyboard.title : keyboard.workspace;
      const [typed] = keyboard.app.update(key(keybindings[0]), state);
      const observe = m => [m.screen, m.focus?.active, m.editorLayer !== undefined, m.flash?.text];
      assert.deepEqual(observe(clicked), observe(typed), command);
      assert.notDeepEqual(observe(clicked), observe(model), command);
    }
  }
});

test('room ledger and compact captions share the Bijou and Rune projection', () => {
  const { app, workspace } = mount();
  const [room] = app.update({ type: 'floor.ledger', lines: [
    { text: 'grok won the floor', tone: 'accent' }, { text: 'grok is speaking', tone: 'success' },
  ] }, workspace);
  const frame = present(app, { ...room, agentRun: { id: 'grok', running: false, output: '' },
    flash: { text: 'Earlier paragraphs', age: 0, reply: true, speechId: 2, caption: 'First line.\n\n\nSecond line.' },
  });
  const ledger = frame.find('RoomLedger');
  assert.ok(ledger.children.some(c => c.label === 'grok is speaking'));
  const subtitles = frame.nodes.filter(n => n.role === 'subtitle');
  assert.deepEqual(subtitles.map(n => n.label), ['First line.', 'Second line.']);
  assert.equal(subtitles[1].box[1] - subtitles[0].box[1], 1);
});
