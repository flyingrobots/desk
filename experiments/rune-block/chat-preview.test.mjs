import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { packBlock, packSurface } from '@flyingrobots/bijou-rune';

const kernel = new URL('../group-chat-graph-model/pkg/group_chat_kernel_bg.wasm', import.meta.url);
test('Chat follows the actual wallet cut through bids, award, rewind and replay on both faces',
  { skip: !existsSync(kernel) && 'Build the group chat demo kernel first' }, async () => {
    const { chatPreview } = await import('./chat-preview.mjs');
    const app = chatPreview(initDefaultContext());
    let [model] = app.init();
    function press(key) {
      [model] = app.update({ type: 'key', key }, model);
    }
    function frame() {
      const { surface, root, bindings } = app.viewBlocks(model);
      const cells = packSurface(surface).rows.map(row => row.glyphs.map(g => g[2]).join('')).join('');
      const native = JSON.stringify(packBlock(root, bindings));
      return { cells, native };
    }
    function portraits() {
      const { root } = app.viewBlocks(model);
      return root.children[0].children.flatMap(node => node.children).filter(node => node.role === 'portrait');
    }
    const initial = frame();
    const roster = portraits();
    assert.equal(roster[0]?.command, 'portrait.agy');
    assert.equal(roster.length, 3);
    assert.equal(new Set(roster.map(p => p.value)).size, 3);
    assert.match(initial.cells, /[⠁-⣿]/u);
    assert.doesNotMatch(initial.cells, /▀/u);
    assert.match(initial.native, /lab door access log/);
    for (let i = 0; i < 4; i++) press('left');
    assert.deepEqual(pressStates(), ['bid', 'bid', 'passed']);
    function pressStates() { return portraits().map(node => node.label.split(' · ').at(-1)); }
    for (const face of Object.values(frame())) {
      assert.match(face, /local\s*passed/i);
      assert.doesNotMatch(face, /lab\s*door/);
    }
    press('right');
    assert.match(frame().native, /codex has the floor/i);
    assert.equal(pressStates()[1], 'typing');
    assert.deepEqual(portraits().map(p => p.samples), roster.map(p => p.samples));
    assert.deepEqual(portraits().map(p => p.palette), roster.map(p => p.palette));
    for (let i = 0; i < 3; i++) press('right');
    assert.deepEqual(frame(), initial);
    for (let i = 0; i < 14; i++) press('right');
    assert.doesNotMatch(frame().native, /chat.next/);
    for (let i = 0; i < 33; i++) press('left');
    assert.match(frame().native, /No messages/);
    assert.doesNotMatch(frame().native, /chat.previous/);
  });

test('Rune bridge flips the same cut and rejects a stale Previous action',
  { timeout: 8000, skip: !existsSync(kernel) && 'Build the group chat demo kernel first' }, async t => {
    const host = spawn(process.execPath, [fileURLToPath(new URL('window.mjs', import.meta.url))], {
      env: { ...process.env, DESK_CHAT_REPLAY: '1' }, stdio: ['pipe', 'pipe', 'inherit'],
    });
    const done = once(host, 'exit');
    t.after(async () => {
      if (host.exitCode === null) host.kill();
      await done;
    });
    const frames = createInterface({ input: host.stdout })[Symbol.asyncIterator]();
    const send = event => host.stdin.write(JSON.stringify(event) + '\n');
    async function next() {
      const line = await frames.next();
      assert.equal(line.done, false);
      return JSON.parse(line.value).scene;
    }
    const initial = await next();
    assert.equal(initial.presentation, 'native');
    send({ type: 'action', command: 'chat.previous', basis: initial.receipt });
    const previous = await next();
    assert.match(previous.root.children[0].identity, /^w0@c18\//);
    send({ type: 'action', command: 'chat.previous', basis: initial.receipt });
    send({ type: 'key', key: 'f4' });
    let flipped = await next();
    if (flipped.presentation === 'native') flipped = await next();
    assert.equal(flipped.presentation, 'bijou');
    assert.deepEqual(flipped.root, previous.root);
    const forms = scene => scene.root.children[0].children.flatMap(n => n.children).filter(n => n.role === 'portrait');
    const [x, y] = forms(flipped)[0].box;
    send({ type: 'click', col: x + 2, row: y + 2 });
    const start = await next();
    assert.equal(forms(start)[0].samples[1], 0);
    assert.equal(forms(start)[0].value, forms(flipped)[0].value);
    assert.deepEqual(forms(start)[0].palette, forms(flipped)[0].palette);
    assert.ok(forms(start)[0].box[3] >= 12);
    assert.deepEqual(forms(start).slice(1), forms(flipped).slice(1));
    let end = start;
    while (forms(end)[0].samples[1] < 1) end = await next();
    assert.notEqual(forms(end)[0].points[9][0], 0);
    assert.equal(end.root.children[0].identity, previous.root.children[0].identity);
    send({ type: 'key', key: 'f4' });
    const native = await next();
    assert.deepEqual(native.root, end.root);
    send({ type: 'action', command: 'portrait.agy', basis: native.receipt });
    const second = await next();
    assert.notEqual(forms(second)[0].value, forms(native)[0].value);
    assert.deepEqual(forms(second)[0].palette, forms(native)[0].palette);
    let settled = second;
    while (forms(settled)[0].samples[1] < 1) settled = await next();
    assert.notDeepEqual(forms(settled)[0].palette, forms(second)[0].palette);
  });

test('ten contour layers fan from the prior offset, recolor, then morph and stop', async () => {
  const { portraitLayers } = await import('../../dist/ui/kitten-portrait.js');
  const pose = ms => portraitLayers('agy', 2, ms);
  const start = pose(0);
  assert.equal(start.length, 10);
  assert.deepEqual(start.map(l => l.radius), [150,135,120,105,90,75,60,45,30,15]);
  assert.deepEqual(start, portraitLayers('agy', 1, 1225).map(l => ({ ...l, morph: 0 })));
  assert.deepEqual([pose(120)[0].x, pose(120)[0].y], [0, 0]);
  assert.equal(pose(120)[9].x, start[9].x);
  const mid = pose(250);
  assert.equal(mid[0].color, 0x29056e); // halfway from #440154 to #0d0887
  assert.equal(pose(200)[9].color, start[9].color);
  assert.equal(pose(500)[0].color, pose(1225)[0].color);
  assert.notEqual(pose(500)[9].color, pose(1225)[9].color);
  assert.equal(pose(500)[0].morph, 0);
  assert.ok(pose(600)[0].morph > 0);
  assert.equal(pose(600)[9].morph, 0);
  assert.equal(pose(1000)[0].morph, 1);
  assert.ok(pose(1000)[9].morph < 1);
  assert.deepEqual(pose(1225), pose(3000));
  assert.equal(pose(1225)[9].x, 9 * pose(1225)[1].x);
  assert.equal(pose(1225)[9].y, 9 * pose(1225)[1].y);
});

test('dial follows the last published speaker in both directions, independent of floor leases', {
  skip: !existsSync(kernel) && 'Build the group chat demo kernel first',
}, async () => {
  const { chatPreview } = await import('./chat-preview.mjs');
  const app = chatPreview(initDefaultContext());
  let [model] = app.init();
  function dialAt(index) {
    while (model.room.cut_index !== index) {
      [model] = app.update({ type: 'key', key: model.room.cut_index < index ? 'right' : 'left' }, model);
    }
    const { root } = app.viewBlocks(model);
    return root.children[0].children.flatMap(n => n.children).find(n => n.role === 'dial');
  }
  assert.equal(dialAt(19).label, 'Last · James');
  assert.equal(dialAt(21).value, -1);
  const local = dialAt(22);
  assert.equal(local.value, 2);
  assert.equal(local.label, 'Last · Local');
  assert.equal(dialAt(27).value, 1);
  assert.equal(dialAt(32).value, 0);
  assert.deepEqual(dialAt(22), local);
  assert.equal(dialAt(0).label, 'No messages');
});

test('dial hit targets follow seat order and leave the microphone and gaps inert', {
  skip: !existsSync(kernel) && 'Build the group chat demo kernel first',
}, async () => {
  const { chatPreview } = await import('./chat-preview.mjs');
  const attempts = [];
  const app = chatPreview(initDefaultContext(), (id, cut) => attempts.push([id, cut]));
  const [initial] = app.init();
  for (const [columns, rows] of [[80, 24], [100, 34], [192, 60]]) {
    const [model] = app.update({ type: 'resize', columns, rows }, initial);
    const { root } = app.viewBlocks(model);
    const ring = root.children[0].children.flatMap(n => n.children).find(n => n.role === 'dial');
    const [left, top, width, height] = ring.box;
    const click = (x, y) => app.update({
      type: 'mouse', action: 'press', button: 'left',
      col: left + (1 + x) * width / 2 - 0.5, row: top + (1 + y) * height / 2 - 0.5,
    }, model);
    assert.equal(click(0, 0)[0], model);
    assert.equal(click(0, 0.6)[0], model);
    for (const [x, y] of [[0, -0.6], [0.52, 0.3], [-0.52, 0.3]]) {
      const [clicked] = click(x, y);
      assert.equal(clicked.room, model.room);
    }
    assert.deepEqual(attempts.splice(0), [['agy', 'w0@c19'], ['codex', 'w0@c19'], ['local', 'w0@c19']]);
  }
});
