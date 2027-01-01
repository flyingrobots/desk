import { strict as assert } from 'node:assert';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { createInterface } from 'node:readline';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

function visible(frame) {
  return frame.rows.map(row => row.glyphs.map(g => g[2]).join('')).join('\n');
}

test('one Desk mount keeps the revision across renderers and returns to a usable workspace',
  { timeout: 12_000 }, async t => {
    const host = spawn(process.execPath, [fileURLToPath(new URL('window.mjs', import.meta.url))],
      { stdio: ['pipe', 'pipe', 'inherit'] });
    const done = once(host, 'exit');
    const lines = createInterface({ input: host.stdout })[Symbol.asyncIterator]();
    t.after(async () => {
      if (host.exitCode === null) host.kill();
      await done;
    });
    const send = event => host.stdin.write(JSON.stringify(event) + '\n');
    const key = name => send({ type: 'key', key: name, ctrl: false, shift: false, alt: false });
    async function until(matches) {
      while (true) {
        const line = await lines.next();
        assert.equal(line.done, false, 'Desk stopped before rendering the requested screen');
        const frame = JSON.parse(line.value);
        if (matches(frame)) return frame;
      }
    }
    const showing = label => until(f => visible(f).includes(label));
    const title = await showing('PressEnter');
    send({ type: 'resize', width: 2561, height: 1513 });
    const large = await until(f => f.columns !== title.columns);
    assert.deepEqual([large.columns, large.rows.length], [284, 84],
      'a large display gets more cells than the old 200 by 80 ceiling');
    assert.deepEqual(large.scene.root.box, [0, 0, 284, 84], 'native blocks cover the same grid');
    assert.equal(title.scene.page, 'welcome');
    key('v');
    const reverse = await until(f => f.scene?.presentation === 'native');
    assert.ok(visible(reverse).includes('PressEnter'), 'both faces use one current frame');
    assert.notEqual(reverse.scene.receipt, title.scene.receipt);
    send({ type: 'resize', width: 900, height: 540 });
    await until(f => f.columns === 100 && f.rows.length === 30);
    send({ type: 'action', command: 'welcome.enter', basis: reverse.scene.receipt });
    const workspace = await showing('F9Files');
    assert.equal(workspace.scene.page, 'workspace');
    assert.equal(workspace.scene.presentation, 'native');
    key('v');
    await until(f => f.scene?.presentation === 'bijou');
    key('f9');
    await showing('studio/aurora.ambyte');
    key('g');
    const initial = (await showing('Revision3')).scene;
    assert.equal(initial.presentation, 'bijou');
    send({ type: 'action', command: 'inspect.parent', basis: initial.receipt });
    const previous = (await showing('Revision2')).scene;
    assert.notEqual(previous.commit, initial.commit);
    send({ type: 'action', command: 'inspect.child', basis: initial.receipt });
    key('v');
    const native = (await until(f => f.scene?.presentation === 'native')).scene;
    assert.equal(native.commit, previous.commit, 'stale clicks cannot move the cursor');
    assert.notEqual(native.receipt, previous.receipt, 'a switch needs an Echo receipt');
    assert.deepEqual(native.elements, previous.elements);
    send({ type: 'action', command: 'inspect.flip', basis: native.receipt });
    assert.equal((await showing('Revision2')).scene.commit, previous.commit);
    key('escape');
    await showing('PROJECTFILES');
    key('escape');
    await showing('F9Files');
    key('i');
    key('v');
    await showing('::v');
    host.stdin.end();
    assert.deepEqual(await done, [0, null]);
  });
