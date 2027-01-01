import { execFileSync } from 'node:child_process';
import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { Project } from '../dist/node-project.js';

const kit = process.env.DESK_SDK_TEST;
test('project revisions require Ambyte and replayable Echo ticks, with authorship and line anchors', { skip: !kit }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-project-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const project = new Project(root, kit);
  const source = 'first\nsecond';
  const create = { action: 'create', name: 'plan', source };
  await assert.rejects(new Project(root, undefined).change('codex', create));
  assert.equal((await project.read()).files.length, 0);
  await project.change('codex', create);
  const base = { name: 'plan', revision: 1 };
  const edit = { ...base, action: 'edit', source: 'revised' };
  await assert.rejects(project.change('agy', edit), /author/u);
  await assert.rejects(project.change('agy', { ...base, action: 'comment', line: 3, text: 'outside' }), /line/u);
  await project.change('agy', { ...base, action: 'comment', line: 2, text: 'Check this' });
  await project.change('agy', { ...base, action: 'fork', target: 'copy' });
  await project.change('codex', edit);
  await assert.rejects(project.change('codex', edit), /revision/u);
  const snapshot = await new Project(root, kit).read();
  assert.deepEqual(snapshot.files.map(f => [f.name, f.author, f.source]), [['plan','codex','revised'], ['copy','agy',source]]);
  assert.equal(snapshot.history[0].comments[0].line, 2);
  assert.equal(snapshot.files[0].comments.length, 0);
  assert.equal(snapshot.ticks.length, 4);
  assert.equal(snapshot.ticks[0].stateRootAfter, snapshot.ticks[1].stateRootBefore);
  const file = join(root, '1', 'plan.ambyte');
  await assert.rejects(readFile(file), { code: 'ENOENT' });
  assert.equal(snapshot.files[1].attachment.parent, snapshot.history[0].attachment.commit);
  assert.equal(snapshot.files[0].attachment.parent, snapshot.history[0].attachment.commit);
  const tick = join(root, '1', 'tick.json');
  const entry = JSON.parse(await readFile(tick, 'utf8'));
  entry.event.change.attachments[0].content.key = '0'.repeat(64);
  await writeFile(tick, JSON.stringify(entry));
  await assert.rejects(new Project(root, kit).read(), /mismatch/u);
});

test('project history publishes only newly committed ticks and excludes private content', async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-project-stream-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const published = [];
  const open = () => new Project(root, undefined, 'desk', tick => published.push(tick));
  const change = { action: 'activity', name: 'test', detail: 'private text' };
  const first = await open().change('codex', change);
  await open().read();
  assert.deepEqual(published, first.ticks);
  const next = await open().change('agy', change);
  assert.deepEqual(published, next.ticks);
  assert.doesNotMatch(JSON.stringify(published), /private text/u);
});

test('Ada and Ben recover independent programs after a historical fork', { skip: !kit }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-fork-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const project = new Project(root, kit);
  const program = n => `intent value(input: U64) returns U64 profile sdk.compute basis none budget <= sdk.budget { let n = ${n}u64; return n; }`;
  await project.change('ada', { action: 'create', name: 'plan', source: program(1) });
  await project.change('ada', { action: 'edit', name: 'plan', revision: 1, source: program(2) });
  await project.change('ben', { action: 'fork', name: 'plan', revision: 1, target: 'forecast' });
  await project.change('ben', { action: 'edit', name: 'forecast', revision: 1, source: program(3) });
  const before = await project.change('ada', { action: 'edit', name: 'plan', revision: 2, source: program(4) });
  const recover = `import { Project } from './dist/node-project.js';
    const project = new Project(process.argv[1], process.env.DESK_SDK_TEST);
    console.log(JSON.stringify(await project.read()));`;
  const recovered = JSON.parse(execFileSync(process.execPath, ['--input-type=module', '-e', recover, root]));
  assert.deepEqual(recovered, before);
  assert.deepEqual(recovered.history.map(f => [f.source, f.creator, f.author, f.owner]), [
    [program(1), 'ada', 'ada', 'ada'], [program(2), 'ada', 'ada', 'ada'],
    [program(1), 'ben', 'ben', 'ben'], [program(3), 'ben', 'ben', 'ben'], [program(4), 'ada', 'ada', 'ada'],
  ]);
  const [a, b, c, d, e] = recovered.history.map(f => f.attachment);
  assert.deepEqual([b.parent, c.parent, d.parent, e.parent], [a.commit, a.commit, c.commit, b.commit]);
});

test('file overlay publishes once, rolls back on refusal and keeps delegated authorship', { skip: !kit }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-overlay-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const project = new Project(root, kit, 'desk', undefined, (actor, path) => actor === 'ben' && path === 'notes.txt');
  const path = 'notes.txt';
  const create = { op: 'create', path, text: 'hello' };
  const read = { op: 'read', path };
  const result = await project.transact('ada', [create, read]);
  assert.equal(result[1].text, 'hello');
  assert.equal((await project.read()).ticks.length, 1);
  const edit = { op: 'replace', path, revision: 1, text: 'edited' };
  await assert.rejects(project.transact('ben', [edit, create]), /already exists/u);
  assert.equal((await project.read()).ticks.length, 1);
  await project.transact('ben', [edit, read]);
  const recovered = await new Project(root, kit).read();
  assert.equal(recovered.ticks.length, 2);
  const file = recovered.files[0];
  assert.deepEqual([file.creator, file.author, file.owner, file.source], ['ada', 'ben', 'ada', 'edited']);
});

test('a cold process reads the committed revision identity after a later replacement', { skip: !kit }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-cold-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const project = new Project(root, kit);
  const path = 'notes/empty.txt';
  const [first] = await project.transact('ada', [{ op: 'create', path, text: '' }]);
  await project.transact('ada', [{ op: 'replace', path, revision: 1, text: 'λ'.repeat(32000) }]);
  const run = `import { Project } from './dist/node-project.js';
    const project = new Project(process.argv[1], process.env.DESK_SDK_TEST);
    const rows = await project.transact('ben', [{op:'read',path:process.argv[2],revision:1},{op:'read',path:process.argv[2]}]);
    console.log(JSON.stringify(rows));`;
  const [old, current] = JSON.parse(execFileSync(process.execPath, ['--input-type=module', '-e', run, root, path]));
  assert.equal(old.text, '');
  assert.equal(current.text, 'λ'.repeat(32000));
  assert.equal(old.commit, first.commit);
  assert.notEqual(current.commit, old.commit);
  await assert.rejects(project.transact('ada', [{ op: 'replace', path, revision: 2, text: current.text + '!' }]), /oversized/u);
});

test('stale concurrent replacements and an invalid second write cannot publish partial changes', { skip: !kit }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-conflict-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const project = new Project(root, kit);
  const path = 'a.txt';
  await project.transact('ada', [{ op: 'create', path, text: 'start' }]);
  const edit = { op: 'replace', path, revision: 1, text: 'first' };
  const [first, second] = await Promise.allSettled([
    project.transact('ada', [edit]), project.transact('ada', [{ ...edit, text: 'second' }]),
  ]);
  assert.equal(first.status, 'fulfilled');
  assert.equal(second.status, 'rejected');
  await assert.rejects(project.transact('ada', [{ ...edit, revision: 2 }, { op: 'read', path: '../other' }]), /footprint/u);
  const state = await new Project(root, kit).read();
  assert.equal(state.files[0].source, 'first');
  assert.equal(state.ticks.length, 2);
});

test('an invalid verifier binding cannot publish a file even with a genuine package', { skip: !kit }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-binding-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const project = new Project(root, kit);
  const artifact = {
    executable: (await readFile(join(kit, 'files/create/executable-operation-package.cbor'))).toString('hex'),
    report: (await readFile(join(kit, 'files/read/verification-report.cbor'))).toString('hex'),
    packageId: '0'.repeat(64),
  };
  await assert.rejects(project.transact('ada', [{ op: 'create', path: 'x', text: 'no' }], 'test', artifact), /digest mismatch/u);
  assert.deepEqual((await project.read()).ticks, []);
});
