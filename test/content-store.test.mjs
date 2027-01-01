import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdir, mkdtemp, readFile, readdir, rm, symlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { openEchoDraftEngine } from '../dist/echo-draft-engine.js';
import bindings from '../target/desk-echo/index.cjs';
import { GitContentStore } from '../dist/adapters/git-content-store.js';
import { CASKey } from '../dist/ports/content-store.js';
import { Project } from '../dist/node-project.js';
import { prepareAttachments, restoreAttachments } from '../dist/project-content.js';

async function scratch(t) {
  const dir = await mkdtemp(join(tmpdir(), 'desk-cas-'));
  t.after(() => rm(dir, { recursive: true, force: true }));
  return dir;
}

// A second port implementation checks that neither journal nor keys need Git.
class MemoryStore {
  #data = new Map();
  async put(bytes) {
    const key = CASKey.fromBytes(bytes);
    this.#data.set(key.encode(), Uint8Array.from(bytes));
    return key;
  }
  async get(key) {
    const bytes = this.#data.get(key.encode());
    if (!bytes) throw new Error('Missing bytes.');
    return bytes.slice();
  }
}

test('CASKey has a canonical wire value independent of repository and path', () => {
  const known = 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad';
  const key = CASKey.fromBytes(Buffer.from('abc'));
  assert.equal(key.encode(), known);
  assert.ok(key.equals(CASKey.parse(known)));
  for (const bad of [null, {}, known.toUpperCase(), known.slice(1), known + '\n', '../file']) {
    assert.throws(() => CASKey.parse(bad), /Invalid CAS key/u);
  }
});

for (const [name, open] of [['memory', () => new MemoryStore()], ['Git', root => new GitContentStore(root)]]) {
  test(name + ' CAS preserves empty, binary and full-size payloads and returns owned bytes', async t => {
    const store = open(await scratch(t));
    for (const value of [Buffer.alloc(0), Buffer.from([0, 255, 1]), Buffer.alloc(64000, 0x32)]) {
      const original = Buffer.from(value);
      const key = await store.put(value);
      value.fill(0);
      assert.ok(key.equals(CASKey.fromBytes(original)));
      assert.ok(key.equals(await store.put(original)));
      const read = await store.get(CASKey.parse(key.encode()));
      assert.deepEqual(Buffer.from(read), original);
      read.fill(0);
      assert.deepEqual(Buffer.from(await store.get(key)), original);
    }
    await assert.rejects(store.get(CASKey.fromBytes(Buffer.from('absent'))), /missing/i);
  });
}

function git(root, ...args) {
  return execFileSync('git', args, { cwd: root, encoding: 'utf8', env: { PATH: process.env.PATH, HOME: root } });
}

test('only the empty bare sidecar receives Git objects and retention refs', async t => {
  const host = await scratch(t);
  git(host, 'init', '--quiet');
  const snapshot = () => [
    git(host, 'symbolic-ref', 'HEAD'), git(host, 'for-each-ref'), git(host, 'ls-files', '--stage'),
    git(host, 'cat-file', '--batch-check', '--batch-all-objects'),
  ];
  const before = snapshot();
  const project = join(host, 'project');
  const sidecar = join(project, 'content.git');
  const module = new URL('../dist/adapters/git-content-store.js', import.meta.url).href;
  const key = execFileSync(process.execPath, ['--input-type=module', '-e',
    'import { GitContentStore } from ' + JSON.stringify(module) + ';' +
    'const store = new GitContentStore(process.argv[1]);' +
    'process.stdout.write((await store.put(Buffer.from("payload"))).encode());', project], {
    cwd: host, encoding: 'utf8', env: { PATH: process.env.PATH, HOME: host,
      GIT_DIR: join(host, '.git'), GIT_OBJECT_DIRECTORY: join(host, '.git', 'objects'), GIT_WORK_TREE: host },
  });
  assert.deepEqual(snapshot(), before);
  assert.equal(git(sidecar, 'rev-parse', '--is-bare-repository').trim(), 'true');
  assert.equal(git(sidecar, 'for-each-ref', '--format=%(refname)').trim(), 'refs/cas/rootsets/desk/' + key);
  assert.equal(git(sidecar, 'branch', '--list'), '');
  const reopened = new GitContentStore(project);
  assert.equal(Buffer.from(await reopened.get(CASKey.parse(key))).toString(), 'payload');
});

test('refuse a preexisting foreign repository or a link to one', async t => {
  const root = await scratch(t);
  const foreign = join(root, 'content.git');
  git(root, 'init', '--quiet', '--bare', foreign);
  const store = new GitContentStore(root);
  await assert.rejects(store.put(Buffer.from('data')), /invalid Desk CAS sidecar/u);
  const linked = join(root, 'linked');
  await mkdir(linked);
  await symlink(foreign, join(linked, 'content.git'));
  await assert.rejects(new GitContentStore(linked).put(Buffer.from('data')), /invalid Desk CAS sidecar/u);
  assert.equal(git(foreign, 'for-each-ref'), '');
});

test('legacy inline revisions stay readable and mixed or damaged references fail closed', async () => {
  const memory = new MemoryStore();
  const legacy = { text: 'saved before CAS' };
  assert.deepEqual(await restoreAttachments([legacy], memory), [legacy]);
  const { attachments, retain } = prepareAttachments([{ text: 'bytes' }, { op: 'read', text: 'private' }]);
  assert.equal(attachments.length, 1);
  await retain(memory);
  const [row] = attachments;
  await assert.rejects(restoreAttachments([{ ...row, text: 'fallback' }], memory), /Invalid attachment/u);
  await assert.rejects(restoreAttachments([row], { get: async () => Buffer.from('other') }), /CAS content mismatch/u);
  await assert.rejects(restoreAttachments([row], { get: async () => Buffer.from('shorter') }), /length mismatch/u);
});

// Only the external std.files response is a fixture. Desk still has to commit
// and replay through the real Echo Wasm host and retain the bytes itself.
async function fileEvaluator(t) {
  const kit = await scratch(t);
  await mkdir(join(kit, 'files'));
  const script = [
    '#!' + process.execPath,
    'let input = ""; for await (const chunk of process.stdin) input += chunk;',
    'const { actor, operations: [op] } = JSON.parse(input);',
    'if (!["create", "replace"].includes(op.op)) throw Error("expected write");',
    'const parent = op.op === "replace" ? { path: op.path, revision: op.revision } : undefined;',
    'process.stdout.write(JSON.stringify([{ ...op, author: actor, owner: actor, creator: actor,',
    '  parent, revision: (op.revision ?? 0) + 1, node: (parent ? "3" : "1").repeat(64), patch: "2".repeat(64) }]));',
  ].join('\n');
  await writeFile(join(kit, 'files', 'std-files'), script, { mode: 0o700 });
  return kit;
}

test('Echo commits the same reference with either backend and replays without the evaluator', async t => {
  const kit = await fileEvaluator(t);
  const source = '\ufefffile bytes λ\n';
  const memory = new MemoryStore();
  const ticks = [];
  for (const store of [undefined, memory]) {
    const root = await scratch(t);
    const open = tool => new Project(root, tool, 'desk', undefined, undefined, store);
    const state = await open(kit).change('ada', { action: 'create', name: 'example', source }, 'request');
    const serialized = await readFile(join(root, '1', 'tick.json'), 'utf8');
    assert.doesNotMatch(serialized, /file bytes|content\.git|refs\/cas|git-cas/u);
    const row = JSON.parse(serialized).event.change.attachments[0];
    assert.equal(row.content.key, CASKey.fromBytes(Buffer.from(source)).encode());
    assert.equal(row.content.length, Buffer.byteLength(source));
    assert.deepEqual(await open(undefined).read(), state);
    assert.equal(state.files[0].source, source);
    ticks.push(state.ticks[0]);
    if (!store) {
      await rm(join(root, 'content.git'), { recursive: true });
      await assert.rejects(open(undefined).read(), /Missing or invalid Desk CAS sidecar/u);
      assert.deepEqual(await readdir(root), ['1']);
    }
  }
  assert.deepEqual(ticks[0], ticks[1]);
});

test('a wrong CAS receipt never publishes a revision or emits a tick', async t => {
  const root = await scratch(t);
  const published = [];
  const wrong = { put: async () => CASKey.fromBytes(Buffer.alloc(0)) };
  const project = new Project(root, await fileEvaluator(t), 'desk', tick => published.push(tick), undefined, wrong);
  await assert.rejects(project.change('ada', { action: 'create', name: 'example', source: 'new' }), /CAS receipt mismatch/u);
  assert.deepEqual(published, []);
  assert.deepEqual(await readdir(root), []);
  assert.equal((await project.read()).files.length, 0);
});

test('F9 and g browse a verified project cut without publishing or disclosing source', async t => {
  const root = await scratch(t);
  const memory = new MemoryStore();
  const writer = new Project(root, await fileEvaluator(t), 'desk', undefined, undefined, memory);
  await writer.change('ada', { action: 'create', name: 'song', source: 'private verse' });
  const before = await writer.change('ada', { action: 'edit', name: 'song', revision: 1, source: 'private chorus' });
  const project = new Project(root, undefined, 'desk', undefined, undefined, memory);
  const ctx = initDefaultContext();
  const echo = openEchoDraftEngine(bindings);
  t.after(() => echo.dispose());
  const app = createDeskApp(ctx, echo, undefined, { profiles: [], project }, [], undefined, 0,
    undefined, undefined, undefined, async () => assert.fail('Inspector must not open Jim.'));
  const rt = await testRuntime(app, { ctx, pulseFps: false });
  t.after(() => rt.teardown());
  await rt.resize(90, 24);
  const press = async key => {
    await rt.press(key);
    await rt.settle();
    return Array.from({ length: 24 }, (_, i) => rt.frame.getRow(i).map(c => c.char).join('')).join('\n');
  };
  await press('i');
  assert.match(await press('\x1b[20~'), /song.ambyte/u);
  const head = await press('g');
  assert.match(head, /Revision 2/u);
  assert.doesNotMatch(head, /private chorus/u);
  const parent = await press('[');
  assert.match(parent, /Revision 1/u);
  assert.ok(parent.includes(before.ticks[0].commitId.slice(0, 24)));
  assert.ok(parent.includes(CASKey.fromBytes(Buffer.from('private verse')).encode().slice(0, 24)));
  assert.doesNotMatch(parent, /private verse/u);
  assert.match(await press(']'), /Revision 2/u);
  assert.match(await press('g'), /PROJECT FILES/u);
  assert.deepEqual(await project.read(), before);
  assert.deepEqual((await readdir(root)).sort(), ['1', '2']);
});

for (const operation of ['put', 'get']) {
  test('refusal during CAS ' + operation + ' prevents publication and cache access', { timeout: 8000 }, async t => {
    const root = await scratch(t);
    const kit = await fileEvaluator(t);
    const memory = new MemoryStore();
    const { resolveProjectHostBinary } = await import('../dist/project-echo-host.js');
    const wrapper = join(root, 'test-host');
    await writeFile(wrapper, '#!/bin/sh\necho $$ > "$1/host.pid"\nexec "'+ resolveProjectHostBinary() + '" "$@"\n', { mode: 0o700 });
    const change = { action: 'create', name: 'notes', source: 'draft' };
    if (operation === 'get') {
      await new Project(root, kit, 'desk', undefined, undefined, memory).change('ada', change);
    }
    const receipts = [];
    const project = new Project(root, kit, 'desk', tick => receipts.push(tick), undefined, memory,
      { projectHostBin: wrapper });
    t.after(() => project.close());
    await project.open();
    const original = memory[operation].bind(memory);
    memory[operation] = async input => {
      process.kill(Number(await readFile(join(root, 'host.pid'), 'utf8')), 'SIGKILL');
      const deadline = performance.now() + 2000;
      while (project.lifecycleState().status === 'ready' && performance.now() < deadline) {
        await new Promise(resolve => setImmediate(resolve));
      }
      assert.equal(project.lifecycleState().status, 'refused');
      return original(input);
    };
    const refused = err => err.code === 'Refused';
    await assert.rejects(operation === 'put' ? project.change('ada', change) : project.read(), refused);
    assert.throws(() => project.inspect({ name: 'notes', revision: 1 }), refused);
    assert.deepEqual(receipts, []);
    assert.equal((await readdir(root)).includes('1'), operation === 'get');
  });
}
