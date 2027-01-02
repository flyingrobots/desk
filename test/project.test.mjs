import { execFileSync } from 'node:child_process';
import assert from 'node:assert/strict';
import { mkdir, mkdtemp, readdir, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { Project } from '../dist/node-project.js';
import { ProjectLifecycleError } from '../dist/project.js';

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

test('v1 project receipts survive the typed draft graph and remain verifiable on append', async t => {
  // Frozen synthetic activity produced by 843dc07, before prompt.submit had its own rule.
  const entries = JSON.parse(await readFile(new URL('./fixtures/project-segment-v1.json', import.meta.url), 'utf8'));
  const root = await mkdtemp(join(tmpdir(), 'desk-project-v1-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const path = i => join(root, String(i + 1), 'tick.json');
  for (const [i, entry] of entries.entries()) {
    await mkdir(join(root, String(i + 1)));
    await writeFile(path(i), JSON.stringify(entry));
  }
  const emitted = [];
  const open = () => new Project(root, undefined, 'desk', tick => emitted.push(tick));
  const project = open();
  assert.deepEqual((await project.read()).ticks, entries.map(entry => entry.tick));
  assert.deepEqual(emitted, []);
  const updated = await project.change('ada', { action: 'activity', name: 'sample', detail: 'continued' }, 'room-fixture');
  assert.equal(updated.ticks.length, 3);
  assert.equal(updated.ticks[2].stateRootBefore, entries[1].tick.stateRootAfter);
  assert.deepEqual((await open().read()).ticks, updated.ticks);
  assert.deepEqual(emitted, [updated.ticks[2]]);
  for (const [i, entry] of entries.entries()) {
    assert.equal(await readFile(path(i), 'utf8'), JSON.stringify(entry));
  }

  entries[0].event.change.detail = 'altered';
  await writeFile(path(0), JSON.stringify(entries[0]));
  await assert.rejects(open().read(), /Echo project replay mismatch/u);
  assert.deepEqual(emitted, [updated.ticks[2]]);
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

async function findFilesNamed(dir, filename) {
  const found = [];
  const entries = await readdir(dir, { withFileTypes: true }).catch(() => []);
  for (const entry of entries) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) found.push(...await findFilesNamed(full, filename));
    else if (entry.name === filename) found.push(full);
  }
  return found;
}

async function findEchoWalSegment(root) {
  const segDir = join(root, '.echo-warp-wal', 'segments');
  const entries = (await readdir(segDir, { withFileTypes: true }))
    .filter(e => e.isFile() && e.name.startsWith('segment-') && e.name.endsWith('.ecwal'))
    .map(e => join(segDir, e.name))
    .sort();
  assert.ok(entries.length > 0, 'expected at least one Echo WAL segment file');
  return entries[0];
}

test('Echo Project lifecycle opens empty to Ready, rejects pre-open reads as NotReady (F-9), and creates zero warp-receipts.jsonl sidecar (F-1)', async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-echo-open-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const project = new Project(root, undefined, 'desk');
  t.after(() => project.close());

  assert.equal(project.lifecycleState().status, 'unopened');
  await assert.rejects(
    project.readWarpProjection(),
    err => err instanceof ProjectLifecycleError && err.code === 'NotReady',
  );
  await assert.rejects(
    project.verify(),
    err => err instanceof ProjectLifecycleError && err.code === 'NotReady',
  );
  await assert.rejects(
    project.attachWarpRevision({
      path: 'notes/plan.txt',
      revision: 1,
      author: 'codex',
      mediaType: 'text/plain',
      payload: 'before open',
    }),
    err => err instanceof ProjectLifecycleError && err.code === 'NotReady',
  );

  const head = await project.open();
  assert.equal(head.project, 'desk');
  assert.equal(head.worldlineTick, 0);
  assert.equal(head.attachmentCount, 0);
  assert.equal(head.commitHash, null);
  assert.equal(project.lifecycleState().status, 'ready');

  const projection = await project.readWarpProjection();
  assert.equal(projection.head.stateRoot, head.stateRoot);
  assert.deepEqual(projection.attachments, []);
  assert.deepEqual(projection.ticks, []);
  assert.deepEqual(await findFilesNamed(root, 'warp-receipts.jsonl'), []);
});

test('Echo Project records multi-turn WARP attachments, verifies re-open and cold restart state roots (F-1)', async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-echo-golden-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const emitted = [];
  const project = new Project(root, undefined, 'desk', tick => emitted.push(tick));
  t.after(() => project.close());

  const head0 = await project.open();
  const c1 = await project.attachWarpRevision({
    path: 'notes/plan.txt',
    revision: 1,
    author: 'codex',
    mediaType: 'text/plain',
    payload: 'secret turn 1 payload',
  });
  const c2 = await project.attachWarpRevision({
    path: 'notes/plan.txt',
    revision: 2,
    author: 'agy',
    mediaType: 'text/plain',
    payload: 'turn 2 revision',
    parentNodeId: c1.revisionNodeId,
  });

  assert.equal(c1.worldlineTick, 1);
  assert.equal(c1.stateRootBefore, head0.stateRoot);
  assert.equal(c2.worldlineTick, 2);
  assert.equal(c2.stateRootBefore, c1.stateRootAfter);
  assert.equal(emitted.length, 2);
  assert.doesNotMatch(JSON.stringify(emitted), /secret turn 1 payload/u);

  // Re-opening an already-open healthy project preserves authoritative Echo head state.
  const sameHead = await project.open();
  assert.equal(sameHead.worldlineTick, 2);
  assert.equal(sameHead.stateRoot, c2.stateRootAfter);

  const proj = await project.readWarpProjection();
  assert.equal(proj.attachments.length, 2);
  assert.equal(proj.ticks.length, 2);
  assert.equal(proj.ticks[0].stateRootAfter, proj.ticks[1].stateRootBefore);

  // Lawpack atom, outgoingEdges, and closure reads verify persisted Echo GraphStore & scope isolation.
  const rec2 = proj.attachments.find(a => a.revisionNodeId === c2.revisionNodeId);
  assert.ok(rec2);
  assert.equal(rec2.parentNodeId, c1.revisionNodeId);
  const bytes = await project.readWarpAtom(
    {
      allowedNodeIds: [rec2.payloadNodeId],
      allowedNodeTypes: ['desk/project/attachment_payload'],
      allowedEdgeTypes: [],
      allowedAtomTypes: ['desk/project/atom.raw.v1'],
    },
    {
      warpId: head0.warpId,
      nodeId: rec2.payloadNodeId,
      typeId: rec2.payloadAtomType,
    },
  );
  assert.equal(Buffer.from(bytes).toString('utf8'), 'turn 2 revision');

  // Out-of-scope atom read fails closed with FootprintLawViolation.
  await assert.rejects(
    project.readWarpAtom(
      {
        allowedNodeIds: [],
        allowedNodeTypes: ['desk/project/attachment_payload'],
        allowedEdgeTypes: [],
        allowedAtomTypes: ['desk/project/atom.raw.v1'],
      },
      {
        warpId: head0.warpId,
        nodeId: rec2.payloadNodeId,
        typeId: rec2.payloadAtomType,
      },
    ),
    err => err instanceof ProjectLifecycleError && err.code === 'FootprintLawViolation',
  );

  const prevEdges = await project.readWarpOutgoingEdges(
    {
      allowedNodeIds: [c2.revisionNodeId, c1.revisionNodeId],
      allowedNodeTypes: ['desk/project/agent_attachment'],
      allowedEdgeTypes: ['desk/project/prev_revision'],
      allowedAtomTypes: ['desk/project/atom.cbor.v1'],
    },
    {
      warpId: head0.warpId,
      nodeId: c2.revisionNodeId,
      edgeType: 'desk/project/prev_revision',
    },
  );
  assert.equal(prevEdges.length, 1);
  assert.equal(prevEdges[0].toId, c1.revisionNodeId);

  const closure = await project.readWarpClosure(
    {
      allowedNodeIds: [c2.revisionNodeId, c1.revisionNodeId],
      allowedNodeTypes: ['desk/project/agent_attachment'],
      allowedEdgeTypes: ['desk/project/prev_revision'],
      allowedAtomTypes: ['desk/project/atom.cbor.v1'],
    },
    {
      warpId: head0.warpId,
      nodeId: c2.revisionNodeId,
      edgeTypes: ['desk/project/prev_revision'],
      maxNodes: 4,
      maxDepth: 2,
      guide: { a: 0, b: 0, followA: true, followB: false, reach: 2 },
    },
  );
  assert.equal(closure.nodes.length, 2);
  assert.equal(closure.edges.length, 1);

  await project.close();
  assert.equal(project.lifecycleState().status, 'unopened');
  await assert.rejects(
    project.readWarpProjection(),
    err => err instanceof ProjectLifecycleError && err.code === 'NotReady',
  );

  // Cold restart in a fresh Project handle recovers exact Echo ticks and state roots.
  const cold = new Project(root, undefined, 'desk');
  t.after(() => cold.close());
  const coldHead = await cold.open();
  assert.equal(coldHead.worldlineTick, 2);
  assert.equal(coldHead.stateRoot, c2.stateRootAfter);
  assert.equal(coldHead.commitHash, c2.commitHash);
  assert.equal(coldHead.attachmentCount, 2);
  assert.deepEqual(await findFilesNamed(root, 'warp-receipts.jsonl'), []);
});

test('Echo Project transitions to Refused on WAL corruption, clears cache, and blocks reads and writes until verified recovery (F-5)', async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-echo-corrupt-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const project = new Project(root, undefined, 'desk');
  t.after(() => project.close());

  await project.open();
  const c1 = await project.attachWarpRevision({
    path: 'notes/a.txt',
    revision: 1,
    author: 'codex',
    mediaType: 'text/plain',
    payload: 'durable echo content',
  });
  assert.equal((await project.readWarpProjection()).attachments.length, 1);

  // Corrupt Echo's WAL segment on disk after initial healthy open.
  const segmentPath = await findEchoWalSegment(root);
  const original = await readFile(segmentPath);
  const tampered = Buffer.from(original);
  tampered[Math.floor(tampered.length / 2)] ^= 0xff;
  await writeFile(segmentPath, tampered);

  // Re-verification fails closed -> transitions to Refused and invalidates cached projection.
  await assert.rejects(
    project.verify(),
    err => err instanceof ProjectLifecycleError && err.code === 'Refused',
  );
  assert.equal(project.lifecycleState().status, 'refused');

  // Subsequent reads (both WARP and legacy) AND new writes are ALL blocked while Refused.
  await assert.rejects(
    project.readWarpProjection(),
    err => err instanceof ProjectLifecycleError && err.code === 'Refused',
  );
  await assert.rejects(
    project.read(),
    err => err instanceof ProjectLifecycleError && err.code === 'Refused',
  );
  await assert.rejects(
    project.attachWarpRevision({
      path: 'notes/b.txt',
      revision: 1,
      author: 'agy',
      mediaType: 'text/plain',
      payload: 'must fail closed',
    }),
    err => err instanceof ProjectLifecycleError && err.code === 'Refused',
  );
  await assert.rejects(
    project.recover(),
    err => err instanceof ProjectLifecycleError && err.code === 'Refused',
  );

  // Fresh handle opening a corrupted WAL also refuses fail-closed and drops into Refused state.
  const fresh = new Project(root, undefined, 'desk');
  t.after(() => fresh.close());
  await assert.rejects(
    fresh.open(),
    err => err instanceof ProjectLifecycleError && err.code === 'Refused',
  );
  assert.equal(fresh.lifecycleState().status, 'refused');
  await assert.rejects(
    fresh.readWarpProjection(),
    err => err instanceof ProjectLifecycleError && err.code === 'Refused',
  );

  // Restore valid WAL bytes and run explicit verified recovery.
  await writeFile(segmentPath, original);
  const recovered = await project.recover();
  assert.equal(recovered.worldlineTick, 1);
  assert.equal(recovered.stateRoot, c1.stateRootAfter);
  assert.equal(project.lifecycleState().status, 'ready');
  assert.equal((await project.readWarpProjection()).attachments.length, 1);
});

test('Echo Project competing writer handles and processes fail closed without corrupting history (F-6)', async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-echo-writer-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const handleA = new Project(root, undefined, 'desk');
  const handleB = new Project(root, undefined, 'desk');
  t.after(() => handleA.close());
  t.after(() => handleB.close());

  await handleA.open();
  const c1 = await handleA.attachWarpRevision({
    path: 'notes/a.txt',
    revision: 1,
    author: 'codex',
    mediaType: 'text/plain',
    payload: 'writer A',
  });

  // Second in-process handle fails closed with WriterHeadBusy.
  await assert.rejects(
    handleB.open(),
    err => err instanceof ProjectLifecycleError && err.code === 'WriterHeadBusy',
  );
  assert.equal(handleB.lifecycleState().status, 'unopened');

  // Separate OS child process also fails closed with WriterHeadBusy.
  const probeScript = `
    import { Project } from './dist/node-project.js';
    import { ProjectLifecycleError } from './dist/project.js';
    const p = new Project(process.argv[1], undefined, 'desk');
    try {
      await p.open();
      console.log(JSON.stringify({ status: 'unexpected_open' }));
    } catch (err) {
      console.log(JSON.stringify({ status: 'rejected', code: err instanceof ProjectLifecycleError ? err.code : 'other' }));
    } finally {
      await p.close();
    }
  `;
  const childResult = JSON.parse(
    execFileSync(process.execPath, ['--input-type=module', '-e', probeScript, root], { encoding: 'utf8' }),
  );
  assert.deepEqual(childResult, { status: 'rejected', code: 'WriterHeadBusy' });

  // Handle A remains healthy; after Handle A closes, Handle B opens cleanly and continues ticks.
  assert.equal((await handleA.verify()).worldlineTick, 1);
  await handleA.close();

  const headB = await handleB.open();
  assert.equal(headB.worldlineTick, 1);
  assert.equal(headB.stateRoot, c1.stateRootAfter);
  const c2 = await handleB.attachWarpRevision({
    path: 'notes/b.txt',
    revision: 1,
    author: 'agy',
    mediaType: 'text/plain',
    payload: 'writer B',
  });
  assert.equal(c2.worldlineTick, 2);
  assert.equal(c2.stateRootBefore, c1.stateRootAfter);
});

test('Echo Project alternating commits and reads across sequential turns maintain monotonic ticks and state roots', async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-echo-stress-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const project = new Project(root, undefined, 'desk');
  t.after(() => project.close());

  let prevRoot = (await project.open()).stateRoot;
  let prevNode = null;
  for (let turn = 1; turn <= 10; turn++) {
    const committed = await project.attachWarpRevision({
      path: 'notes/turn.txt',
      revision: turn,
      author: turn % 2 === 0 ? 'agy' : 'codex',
      mediaType: 'text/plain',
      payload: `turn-${turn}`,
      parentNodeId: prevNode,
    });
    assert.equal(committed.worldlineTick, turn);
    assert.equal(committed.stateRootBefore, prevRoot);
    assert.notEqual(committed.stateRootAfter, prevRoot);

    const proj = await project.readWarpProjection();
    assert.equal(proj.head.worldlineTick, turn);
    assert.equal(proj.head.stateRoot, committed.stateRootAfter);
    assert.equal(proj.attachments.length, turn);

    prevRoot = committed.stateRootAfter;
    prevNode = committed.revisionNodeId;
  }
  assert.deepEqual(await findFilesNamed(root, 'warp-receipts.jsonl'), []);
});

test('an idle host exit invalidates cached reads and close preserves refusal', { timeout: 6000 }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-idle-'));
  const wrapper = join(root, 'test-host');
  const { resolveProjectHostBinary } = await import('../dist/project-echo-host.js');
  await writeFile(wrapper, '#!/bin/sh\necho $$ > "$1/host.pid"\nexec "' + resolveProjectHostBinary() + '" "$@"\n', {mode: 0o700});
  const p = new Project(root, undefined, 'desk', undefined, undefined, undefined, { projectHostBin: wrapper });
  t.after(async () => { await p.close(); await rm(root, { recursive:true, force:true }); });
  await p.open();
  await p.read();
  process.kill(Number(await readFile(join(root, 'host.pid'), 'utf8')), 'SIGKILL');
  const deadline = performance.now() + 1500;
  while (p.lifecycleState().status === 'ready' && performance.now() < deadline) await new Promise(r => setImmediate(r));
  assert.equal(p.lifecycleState().status, 'refused');
  await assert.rejects(p.read(), { code: 'Refused' });
  await p.close();
  assert.equal(p.lifecycleState().status, 'refused');
  await p.recover();
  assert.equal(p.lifecycleState().status, 'ready');
});

test('the attachment adapter commits an explicit snapshot without populating the legacy store', async t => {
  const { warpAttachmentRequestForFile } = await import('../dist/project-files.js');
  const root = await mkdtemp(join(tmpdir(), 'desk-snapshot-'));
  const p = new Project(root, undefined, 'desk');
  t.after(async () => { await p.close(); await rm(root, { recursive:true, force:true }); });
  await p.open();
  const file = { path: 'notes/new.txt', revision: 1, author: 'codex', source: 'text 🐱' };
  const request = warpAttachmentRequestForFile(file);
  assert.deepEqual(request, {path:file.path, revision:1, author:'codex', mediaType:'text/plain', payloadAtomKind:'raw', payload:file.source, parentNodeId:null});
  await p.attachWarpRevision(request);
  assert.equal((await p.readWarpProjection()).head.attachmentCount,1);
  assert.deepEqual((await p.read()).files,[]);
});

test('the binary resolver respects CARGO_TARGET_DIR and uses the newest build', async t => {
  const { mkdir, utimes } = await import('node:fs/promises');
  const { resolveProjectHostBinary } = await import('../dist/project-echo-host.js');
  const root = await mkdtemp(join(tmpdir(), 'desk-bin-'));
  const previous = process.env.CARGO_TARGET_DIR;
  const pinned = process.env.DESK_PROJECT_HOST_BIN;
  t.after(async () => {
    if (previous === undefined) delete process.env.CARGO_TARGET_DIR;
    else process.env.CARGO_TARGET_DIR = previous;
    if (pinned !== undefined) process.env.DESK_PROJECT_HOST_BIN = pinned;
    await rm(root, {recursive:true,force:true});
  });
  delete process.env.DESK_PROJECT_HOST_BIN;
  process.env.CARGO_TARGET_DIR = root;
  for (const [mode, at] of [['release', 100], ['debug', 200]]) {
    const binary = join(root, mode, 'desk-project-host');
    await mkdir(join(root, mode));
    await writeFile(binary, '', {mode:0o700});
    await utimes(binary, at, at);
    assert.equal(resolveProjectHostBinary(), binary);
  }
});

test('a malformed host response cannot return the handle to legacy access', async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-protocol-'));
  const wrapper = join(root, 'malformed');
  await writeFile(wrapper, '#!' + process.execPath + '\nprocess.stdin.once("data", () => console.log("{")); process.stdin.resume();\n', {mode: 0o700});
  const p = new Project(root, undefined, 'desk', undefined, undefined, undefined, { projectHostBin: wrapper });
  t.after(async () => { await p.close(); await rm(root, { recursive:true, force:true }); });
  await assert.rejects(p.open(), {code: 'ProtocolError'});
  assert.equal(p.lifecycleState().status, 'refused');
  await assert.rejects(p.read(), {code: 'Refused'});
});

test('unrepaired torn WAL stays refused until the original bytes return', async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-torn-'));
  const p = new Project(root, undefined, 'desk');
  t.after(async () => { await p.close(); await rm(root, { recursive: true, force: true }); });
  await p.open();
  await p.attachWarpRevision({ path: 'notes/a.txt', author: 'ada', revision: 1, mediaType: 'text/plain', payload: 'first' });
  const segment = await findEchoWalSegment(root);
  const saved = await readFile(segment);
  const torn = Buffer.concat([saved, Buffer.from([1, 2, 3])]);
  await writeFile(segment, torn);
  await assert.rejects(p.verify(), { code: 'Refused' });
  await assert.rejects(p.recover(), { code: 'Refused' });
  assert.deepEqual(await readFile(segment), torn);
  await writeFile(segment, saved);
  assert.equal((await p.recover()).worldlineTick, 1);
});
