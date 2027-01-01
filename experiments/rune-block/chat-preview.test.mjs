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
    assert.notEqual(forms(start)[0].value, forms(flipped)[0].value);
    assert.notDeepEqual(forms(start)[0].palette, forms(flipped)[0].palette);
    assert.deepEqual(forms(start).slice(1), forms(flipped).slice(1));
    let end = start;
    while (forms(end)[0].samples[1] < 1) end = await next();
    assert.equal(end.root.children[0].identity, previous.root.children[0].identity);
    send({ type: 'key', key: 'f4' });
    const native = await next();
    assert.deepEqual(native.root, end.root);
    send({ type: 'action', command: 'portrait.codex', basis: native.receipt });
    assert.notEqual(forms(await next())[1].value, forms(native)[1].value);
  });
