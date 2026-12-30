import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdir, mkdtemp, readFile, rm, symlink, unlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { ProjectWarpStore } from '../dist/project-warp.js';

const sha256 = (data) => createHash('sha256').update(data).digest('hex');

// Deterministic Mulberry32 PRNG for reproducible generated stress inputs (TESTING_STANDARDS rule 5 & 7).
function mulberry32(seed) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

test('Golden: agent WARP attachment and read-only disk file projection are both readable via echo.warp@1 lawpackView', async (t) => {
  const storeDir = await mkdtemp(join(tmpdir(), 'desk-warp-golden-'));
  const diskDir = await mkdtemp(join(tmpdir(), 'desk-warp-disk-'));
  t.after(async () => {
    await rm(storeDir, { recursive: true, force: true });
    await rm(diskDir, { recursive: true, force: true });
  });

  const readmePath = join(diskDir, 'README.md');
  const readmeContent = '# Desk Space\nRead-only host context.\n';
  await writeFile(readmePath, readmeContent, 'utf8');

  const store = new ProjectWarpStore(storeDir, 'desk-golden', {
    allowedHostRoots: [diskDir],
  });
  await store.configureReadOnlyFiles([
    { virtualPath: 'docs/README.md', hostPath: readmePath },
  ]);

  const payload = JSON.stringify({ bpm: 78, scale: 'Dorian' });
  const attachment = await store.recordAttachment({
    actor: 'codex',
    path: 'tracks/nebula.ambyte',
    mediaType: 'application/vnd.ambyte+json',
    payload,
  });

  // Oracle: Issue #3 section 2d & 2e Golden — deterministic metadata and SHA-256 digest.
  assert.equal(attachment.kind, 'attachment');
  assert.equal(attachment.tick, 2);
  assert.equal(attachment.actor, 'codex');
  assert.equal(attachment.path, 'tracks/nebula.ambyte');
  assert.equal(attachment.revision, 1);
  assert.equal(attachment.mediaType, 'application/vnd.ambyte+json');
  assert.equal(attachment.byteLength, Buffer.byteLength(payload, 'utf8'));
  assert.equal(attachment.digest, sha256(payload));
  assert.match(attachment.nodeId, /^[0-9a-f]{64}$/u);
  assert.match(attachment.commitId, /^[0-9a-f]{64}$/u);
  assert.equal(attachment.parentCommitId, null);
  assert.equal(attachment.parentNodeId, null);

  // Oracle: echo.warp@1 strictly read-only lawpack surface.
  const view = store.lawpackView();
  assert.equal(view.lawpackId, 'echo.warp@1');
  assert.equal(view.readOnly, true);
  assert.equal(view.maxWrites, 0);
  assert.equal(view.basisTick, 2);
  assert.equal(view.basisCommitId, attachment.commitId);

  const atomAtt = view.readAtom({ nodeId: attachment.nodeId });
  assert.equal(atomAtt.readOnly, false);
  assert.equal(atomAtt.digest, attachment.digest);
  assert.deepEqual(JSON.parse(atomAtt.bytes.toString('utf8')), { bpm: 78, scale: 'Dorian' });

  const roNode = view.resolvePath('docs/README.md');
  assert.equal(roNode.readOnly, true);
  assert.equal(roNode.kind, 'disk-snapshot');
  assert.equal(roNode.digest, sha256(readmeContent));
  assert.doesNotMatch(JSON.stringify(roNode), new RegExp(diskDir.replace(/[.*+?^${}()|[\]\\]/gu, '\\$&')));

  const atomRo = view.readAtom({ nodeId: roNode.nodeId });
  assert.equal(atomRo.readOnly, true);
  assert.equal(atomRo.bytes.toString('utf8'), readmeContent);

  const edges = view.outgoingEdges({ nodeId: view.rootNodeId });
  assert.equal(edges.length, 2);
  assert.ok(edges.some((e) => e.targetNodeId === attachment.nodeId && e.readOnly === false));
  assert.ok(edges.some((e) => e.targetNodeId === roNode.nodeId && e.readOnly === true));

  const closure = view.closure({ startNodeId: view.rootNodeId, maxDepth: 2, maxNodes: 16 });
  assert.equal(closure.truncated, false);
  assert.ok(closure.nodes.includes(view.rootNodeId));
  assert.ok(closure.nodes.includes(attachment.nodeId));
  assert.ok(closure.nodes.includes(roNode.nodeId));

  // Verify cold-open replay reproduces identical state and readable atoms.
  const cold = new ProjectWarpStore(storeDir, 'desk-golden');
  const replayed = await cold.open();
  assert.equal(replayed.ticks.length, 2);
  assert.equal(replayed.attachments.length, 1);
  assert.equal(replayed.readOnlyFiles.length, 1);
  assert.equal(cold.lawpackView().readAtom({ nodeId: roNode.nodeId }).bytes.toString('utf8'), readmeContent);
  assert.equal(cold.lawpackView().readAtom({ nodeId: attachment.nodeId }).bytes.toString('utf8'), payload);
});

test('Edges: empty project with no attachments or projected disk files opens cleanly', async (t) => {
  const storeDir = await mkdtemp(join(tmpdir(), 'desk-warp-empty-'));
  t.after(() => rm(storeDir, { recursive: true, force: true }));

  const store = new ProjectWarpStore(storeDir, 'desk-empty');
  const state = await store.open();
  assert.equal(state.projectName, 'desk-empty');
  assert.equal(state.headCommitId, '');
  assert.deepEqual(state.attachments, []);
  assert.deepEqual(state.readOnlyFiles, []);
  assert.deepEqual(state.ticks, []);

  const view = store.lawpackView();
  assert.equal(view.basisTick, 0);
  assert.equal(view.basisCommitId, '');
  assert.deepEqual(view.outgoingEdges({ nodeId: view.rootNodeId }), []);
  assert.throws(() => view.resolvePath('missing.txt'), /Missing WARP node/iu);
});

test('Edges: updating a read-only disk file reflects on next snapshot without corrupting prior committed ticks', async (t) => {
  const storeDir = await mkdtemp(join(tmpdir(), 'desk-warp-disk-update-'));
  const diskDir = await mkdtemp(join(tmpdir(), 'desk-warp-disk-src-'));
  t.after(async () => {
    await rm(storeDir, { recursive: true, force: true });
    await rm(diskDir, { recursive: true, force: true });
  });

  const notePath = join(diskDir, 'notes.txt');
  await writeFile(notePath, 'v1\n', 'utf8');

  const store = new ProjectWarpStore(storeDir, 'desk-edges', {
    allowedHostRoots: [diskDir],
  });
  await store.configureReadOnlyFiles([{ virtualPath: 'notes.txt', hostPath: notePath }]);

  // Idempotent re-snapshot with unchanged disk contents produces no duplicate tick.
  const snap1 = await store.snapshotDiskFiles();
  assert.equal(snap1.ticks.length, 1);
  const viewAtTick1 = store.lawpackView();
  const tick1Node = viewAtTick1.resolvePath('notes.txt');
  assert.equal(tick1Node.revision, 1);

  // Update file on disk and take next deterministic snapshot.
  await writeFile(notePath, 'v2\n', 'utf8');
  const snap2 = await store.snapshotDiskFiles();
  assert.equal(snap2.ticks.length, 2);
  assert.deepEqual(snap2.ticks[0], snap1.ticks[0]);
  assert.equal(snap2.ticks[1].kind, 'disk-snapshot');
  assert.equal(snap2.ticks[1].revision, 2);
  assert.equal(snap2.ticks[1].parentCommitId, snap1.ticks[0].commitId);
  assert.equal(snap2.ticks[1].parentNodeId, snap1.ticks[0].nodeId);
  assert.equal(snap2.ticks[1].previousCommitId, snap1.ticks[0].commitId);

  // Prior view and prior tick node remain intact with v1; latest view serves v2.
  assert.equal(viewAtTick1.readAtom({ nodeId: tick1Node.nodeId }).bytes.toString('utf8'), 'v1\n');
  const viewAtTick2 = store.lawpackView();
  const tick2Node = viewAtTick2.resolvePath('notes.txt');
  assert.equal(tick2Node.revision, 2);
  assert.equal(viewAtTick2.readAtom({ nodeId: tick2Node.nodeId }).bytes.toString('utf8'), 'v2\n');
  assert.equal(viewAtTick2.readAtom({ nodeId: tick1Node.nodeId }).bytes.toString('utf8'), 'v1\n');

  // Historical lawpackView pinned to tick 1 still sees v1.
  const historicalView = store.lawpackView({ tick: 1 });
  assert.equal(historicalView.basisTick, 1);
  assert.equal(historicalView.resolvePath('notes.txt').nodeId, tick1Node.nodeId);
  assert.equal(historicalView.readAtom({ nodeId: tick1Node.nodeId }).bytes.toString('utf8'), 'v1\n');

  // Lineage edge links rev 2 node back to rev 1 node.
  const lineageEdges = viewAtTick2.outgoingEdges({ nodeId: tick2Node.nodeId });
  assert.equal(lineageEdges.length, 1);
  assert.equal(lineageEdges[0].edgeKind, 'lineage-parent');
  assert.equal(lineageEdges[0].targetNodeId, tick1Node.nodeId);

  // Cold-open replays both ticks cleanly.
  const replayed = await new ProjectWarpStore(storeDir, 'desk-edges').open();
  assert.deepEqual(replayed, snap2);
});

test('Edges: multi-revision attachments track revision lineage and explicit fork parents across cold open', async (t) => {
  const storeDir = await mkdtemp(join(tmpdir(), 'desk-warp-lineage-'));
  t.after(() => rm(storeDir, { recursive: true, force: true }));

  const store = new ProjectWarpStore(storeDir, 'desk-lineage');
  const rev1 = await store.recordAttachment({
    actor: 'ada',
    path: 'tracks/plan.ambyte',
    mediaType: 'text/plain',
    payload: 'v1',
  });
  const rev2 = await store.recordAttachment({
    actor: 'ben',
    path: 'tracks/plan.ambyte',
    mediaType: 'text/plain',
    payload: 'v2',
  });
  const forked = await store.recordAttachment({
    actor: 'ben',
    path: 'tracks/forecast.ambyte',
    mediaType: 'text/plain',
    payload: 'v1-fork',
    parentCommitId: rev1.commitId,
  });

  assert.equal(rev1.revision, 1);
  assert.equal(rev1.parentCommitId, null);
  assert.equal(rev2.revision, 2);
  assert.equal(rev2.parentCommitId, rev1.commitId);
  assert.equal(rev2.parentNodeId, rev1.nodeId);
  assert.equal(forked.revision, 1);
  assert.equal(forked.parentCommitId, rev1.commitId);
  assert.equal(forked.parentNodeId, rev1.nodeId);

  const cold = new ProjectWarpStore(storeDir, 'desk-lineage');
  const replayed = await cold.open();
  assert.equal(replayed.attachments.length, 3);
  assert.deepEqual(
    replayed.attachments.map((a) => [a.path, a.revision, a.actor, a.parentCommitId]),
    [
      ['tracks/plan.ambyte', 1, 'ada', null],
      ['tracks/plan.ambyte', 2, 'ben', rev1.commitId],
      ['tracks/forecast.ambyte', 1, 'ben', rev1.commitId],
    ],
  );
  assert.equal(cold.lawpackView().readAtom({ nodeId: rev1.nodeId }).bytes.toString('utf8'), 'v1');
  assert.equal(cold.lawpackView().readAtom({ nodeId: rev2.nodeId }).bytes.toString('utf8'), 'v2');
  assert.equal(cold.lawpackView().readAtom({ nodeId: forked.nodeId }).bytes.toString('utf8'), 'v1-fork');
});

test('Known failure modes: attempting to write to a read-only disk projection or mutate lawpackView is rejected', async (t) => {
  const storeDir = await mkdtemp(join(tmpdir(), 'desk-warp-ro-reject-'));
  const diskDir = await mkdtemp(join(tmpdir(), 'desk-warp-ro-disk-'));
  t.after(async () => {
    await rm(storeDir, { recursive: true, force: true });
    await rm(diskDir, { recursive: true, force: true });
  });

  const roPath = join(diskDir, 'locked.txt');
  await writeFile(roPath, 'immutable', 'utf8');

  const store = new ProjectWarpStore(storeDir, 'desk-ro', { allowedHostRoots: [diskDir] });
  await store.configureReadOnlyFiles([{ virtualPath: 'locked.txt', hostPath: roPath }]);

  // Live store rejects write to read-only projected path.
  await assert.rejects(
    store.recordAttachment({
      actor: 'agy',
      path: 'locked.txt',
      mediaType: 'text/plain',
      payload: 'tamper',
    }),
    /read-only/iu,
  );

  // Cold-opened store without configureReadOnlyFiles STILL refuses writes to historical read-only path.
  const cold = new ProjectWarpStore(storeDir, 'desk-ro');
  await cold.open();
  await assert.rejects(
    cold.recordAttachment({
      actor: 'agy',
      path: 'locked.txt',
      mediaType: 'text/plain',
      payload: 'tamper-after-restart',
    }),
    /read-only/iu,
  );

  // lawpackView is frozen and returned buffers are defensive copies.
  const view = cold.lawpackView();
  assert.equal(Object.isFrozen(view), true);
  assert.throws(() => {
    view.readOnly = false;
  }, TypeError);

  const roNode = view.resolvePath('locked.txt');
  const firstRead = view.readAtom({ nodeId: roNode.nodeId });
  firstRead.bytes.fill(0x58); // Mutate caller's buffer in-place.
  const secondRead = view.readAtom({ nodeId: roNode.nodeId });
  assert.equal(secondRead.bytes.toString('utf8'), 'immutable');
});

test('Known failure modes: path traversal, absolute paths, symlinks, and host-root escapes are rejected', async (t) => {
  const storeDir = await mkdtemp(join(tmpdir(), 'desk-warp-confinement-'));
  const diskDir = await mkdtemp(join(tmpdir(), 'desk-warp-allowed-'));
  const outsideDir = await mkdtemp(join(tmpdir(), 'desk-warp-outside-'));
  t.after(async () => {
    await rm(storeDir, { recursive: true, force: true });
    await rm(diskDir, { recursive: true, force: true });
    await rm(outsideDir, { recursive: true, force: true });
  });

  const secretPath = join(outsideDir, 'secret.txt');
  await writeFile(secretPath, 'top-secret', 'utf8');
  const fileSymlink = join(diskDir, 'symlink.txt');
  await symlink(secretPath, fileSymlink);
  const dirSymlink = join(diskDir, 'escape-dir');
  await symlink(outsideDir, dirSymlink);
  const subDir = join(diskDir, 'nested-dir');
  await mkdir(subDir);
  const nestedTarget = join(subDir, 'inside.txt');
  await writeFile(nestedTarget, 'inside', 'utf8');
  const intraRootDirSymlink = join(diskDir, 'intra-link-dir');
  await symlink(subDir, intraRootDirSymlink);

  const store = new ProjectWarpStore(storeDir, 'desk-confined', {
    allowedHostRoots: [diskDir],
  });

  // Invalid virtual paths rejected for attachments and lawpackView.resolvePath.
  const invalidPaths = [
    '',
    '../outside.txt',
    'a/../b.txt',
    './local.txt',
    '/etc/passwd',
    'dir/',
    'a//b.txt',
    'a\\b.txt',
    'C:drive.txt',
    'bad\0null.txt',
    'bad\nline.txt',
  ];
  for (const badPath of invalidPaths) {
    await assert.rejects(
      store.recordAttachment({
        actor: 'codex',
        path: badPath,
        mediaType: 'text/plain',
        payload: 'x',
      }),
      /Invalid virtual project path/iu,
      `expected virtual path ${JSON.stringify(badPath)} to be rejected`,
    );
    assert.throws(
      () => store.lawpackView().resolvePath(badPath),
      /Invalid virtual project path/iu,
    );
  }

  // Symlink leaf rejected.
  await assert.rejects(
    store.configureReadOnlyFiles([{ virtualPath: 'escape.txt', hostPath: fileSymlink }]),
    /symbolic link|symlink|confined|regular file/iu,
  );

  // Symlink intermediate directory escaping allowedHostRoots rejected.
  await assert.rejects(
    store.configureReadOnlyFiles([{ virtualPath: 'dir-escape.txt', hostPath: join(dirSymlink, 'secret.txt') }]),
    /escape|allowed host root|symbolic link/iu,
  );

  // Intra-root symlinked directory rejected (no symlink traversal even within allowedHostRoots).
  await assert.rejects(
    store.configureReadOnlyFiles([{ virtualPath: 'intra-escape.txt', hostPath: join(intraRootDirSymlink, 'inside.txt') }]),
    /symbolic link/iu,
  );

  // Host file outside allowedHostRoots rejected.
  await assert.rejects(
    store.configureReadOnlyFiles([{ virtualPath: 'outside.txt', hostPath: secretPath }]),
    /escape|allowed host root/iu,
  );

  // Non-regular file (directory) rejected.
  await assert.rejects(
    store.configureReadOnlyFiles([{ virtualPath: 'folder.txt', hostPath: subDir }]),
    /regular file/iu,
  );

  // Reserved actor identity rejected.
  await assert.rejects(
    store.recordAttachment({
      actor: 'host:readonly',
      path: 'spoof.txt',
      mediaType: 'text/plain',
      payload: 'x',
    }),
    /reserved|actor/iu,
  );

  // Read-only mapping cannot shadow an existing agent attachment.
  await store.recordAttachment({
    actor: 'codex',
    path: 'owned.txt',
    mediaType: 'text/plain',
    payload: 'agent-owned',
  });
  const legitFile = join(diskDir, 'legit.txt');
  await writeFile(legitFile, 'disk-data', 'utf8');
  await assert.rejects(
    store.configureReadOnlyFiles([{ virtualPath: 'owned.txt', hostPath: legitFile }]),
    /attachment|conflict|shadow/iu,
  );

  // Host paths never appear in persisted receipts.
  await store.configureReadOnlyFiles([{ virtualPath: 'docs/legit.txt', hostPath: legitFile }]);
  const receiptText = await readFile(join(storeDir, 'warp-receipts.jsonl'), 'utf8');
  assert.doesNotMatch(receiptText, new RegExp(diskDir.replace(/[.*+?^${}()|[\]\\]/gu, '\\$&')));
});

test('Known failure modes: lawpackView enforces footprint read scope and byte/edge bounds', async (t) => {
  const storeDir = await mkdtemp(join(tmpdir(), 'desk-warp-bounds-'));
  const diskDir = await mkdtemp(join(tmpdir(), 'desk-warp-bounds-disk-'));
  t.after(async () => {
    await rm(storeDir, { recursive: true, force: true });
    await rm(diskDir, { recursive: true, force: true });
  });

  const roFile = join(diskDir, 'context.txt');
  await writeFile(roFile, '0123456789', 'utf8');

  const store = new ProjectWarpStore(storeDir, 'desk-bounds', { allowedHostRoots: [diskDir] });
  await store.configureReadOnlyFiles([{ virtualPath: 'context.txt', hostPath: roFile }]);
  const att = await store.recordAttachment({
    actor: 'codex',
    path: 'out.txt',
    mediaType: 'text/plain',
    payload: 'abcdefghij',
  });

  const fullView = store.lawpackView();
  const roNode = fullView.resolvePath('context.txt');

  // Footprint read-scope restriction denies nodes outside allowedNodeIds.
  const scopedView = store.lawpackView({ allowedNodeIds: [att.nodeId] });
  assert.equal(scopedView.readAtom({ nodeId: att.nodeId }).bytes.toString('utf8'), 'abcdefghij');
  assert.throws(
    () => scopedView.readAtom({ nodeId: roNode.nodeId }),
    /FootprintLawViolation/u,
  );
  assert.equal(scopedView.outgoingEdges({ nodeId: scopedView.rootNodeId }).length, 1);

  // Byte bound exceeded on readAtom.
  assert.throws(
    () => fullView.readAtom({ nodeId: roNode.nodeId, maxBytes: 4 }),
    /AtomByteBoundExceeded/u,
  );

  // Edge bound exceeded on outgoingEdges.
  assert.throws(
    () => fullView.outgoingEdges({ nodeId: fullView.rootNodeId, maxEdges: 1 }),
    /EdgeBoundExceeded/u,
  );
});

test('Known failure modes: corrupted receipt digest fails cold-open verification', async (t) => {
  const storeDir = await mkdtemp(join(tmpdir(), 'desk-warp-corrupt-digest-'));
  t.after(() => rm(storeDir, { recursive: true, force: true }));

  const store = new ProjectWarpStore(storeDir, 'desk-corrupt');
  await store.recordAttachment({
    actor: 'agy',
    path: 'agent/out.txt',
    mediaType: 'text/plain',
    payload: 'valid',
  });

  const receiptFile = join(storeDir, 'warp-receipts.jsonl');
  const raw = await readFile(receiptFile, 'utf8');
  await writeFile(receiptFile, raw.replace(sha256('valid'), '0'.repeat(64)), 'utf8');

  const cold = new ProjectWarpStore(storeDir, 'desk-corrupt');
  await assert.rejects(cold.open(), /digest|mismatch|corrupt/iu);
});

test('Known failure modes: tampered receipt metadata field fails cold-open commit verification', async (t) => {
  const storeDir = await mkdtemp(join(tmpdir(), 'desk-warp-corrupt-meta-'));
  t.after(() => rm(storeDir, { recursive: true, force: true }));

  const store = new ProjectWarpStore(storeDir, 'desk-meta');
  await store.recordAttachment({
    actor: 'agy',
    path: 'agent/out.txt',
    mediaType: 'text/plain',
    payload: 'valid',
  });

  const receiptFile = join(storeDir, 'warp-receipts.jsonl');
  const raw = await readFile(receiptFile, 'utf8');
  await writeFile(receiptFile, raw.replace('text/plain', 'application/octet-stream'), 'utf8');

  const cold = new ProjectWarpStore(storeDir, 'desk-meta');
  await assert.rejects(cold.open(), /commit|digest|mismatch/iu);
});

test('Known failure modes: missing atom file fails cold-open verification', async (t) => {
  const storeDir = await mkdtemp(join(tmpdir(), 'desk-warp-missing-atom-'));
  t.after(() => rm(storeDir, { recursive: true, force: true }));

  const store = new ProjectWarpStore(storeDir, 'desk-missing');
  const att = await store.recordAttachment({
    actor: 'codex',
    path: 'agent/out.txt',
    mediaType: 'text/plain',
    payload: 'present-once',
  });

  await unlink(join(storeDir, 'warp-atoms', `${att.digest}.bin`));

  const cold = new ProjectWarpStore(storeDir, 'desk-missing');
  await assert.rejects(cold.open(), /missing|atom|ENOENT/iu);
});

test('Known failure modes: corrupted atom bytes on disk fail both live readAtom and cold-open verification', async (t) => {
  const storeDir = await mkdtemp(join(tmpdir(), 'desk-warp-corrupt-atom-'));
  t.after(() => rm(storeDir, { recursive: true, force: true }));

  const store = new ProjectWarpStore(storeDir, 'desk-atom');
  const att = await store.recordAttachment({
    actor: 'codex',
    path: 'agent/out.txt',
    mediaType: 'text/plain',
    payload: 'exact-bytes',
  });

  // Corrupt the stored atom in-place with same length to verify SHA-256 checking, not just length.
  await writeFile(join(storeDir, 'warp-atoms', `${att.digest}.bin`), 'EXACT-BYTES', 'utf8');

  assert.throws(
    () => store.lawpackView().readAtom({ nodeId: att.nodeId }),
    /corrupt|digest|mismatch/iu,
  );

  const cold = new ProjectWarpStore(storeDir, 'desk-atom');
  await assert.rejects(cold.open(), /corrupt|digest|mismatch/iu);
});

test('Known failure modes: malformed or truncated receipt line fails cold-open without leaving partial state', async (t) => {
  const storeDir = await mkdtemp(join(tmpdir(), 'desk-warp-truncated-'));
  t.after(() => rm(storeDir, { recursive: true, force: true }));

  const store = new ProjectWarpStore(storeDir, 'desk-trunc');
  await store.recordAttachment({
    actor: 'codex',
    path: 'agent/ok.txt',
    mediaType: 'text/plain',
    payload: 'ok',
  });

  const receiptFile = join(storeDir, 'warp-receipts.jsonl');
  const raw = await readFile(receiptFile, 'utf8');
  await writeFile(receiptFile, `${raw}{"kind":"attachment","tick":2`, 'utf8');

  const cold = new ProjectWarpStore(storeDir, 'desk-trunc');
  await assert.rejects(cold.open(), /Corrupted WARP receipt/iu);
  assert.equal(cold.lawpackView().basisTick, 0);
});

test('Fuzz and stress: replaying 64 seeded agent attachments and disk snapshots preserves order and receipt integrity', async (t) => {
  const seed = 0x5eed1728;
  const rng = mulberry32(seed);
  const storeDir = await mkdtemp(join(tmpdir(), 'desk-warp-stress-'));
  const diskDir = await mkdtemp(join(tmpdir(), 'desk-warp-stress-disk-'));
  t.after(async () => {
    await rm(storeDir, { recursive: true, force: true });
    await rm(diskDir, { recursive: true, force: true });
  });

  const roFile = join(diskDir, 'spec.md');
  await writeFile(roFile, 'spec-v0', 'utf8');

  const store = new ProjectWarpStore(storeDir, 'desk-stress', { allowedHostRoots: [diskDir] });
  await store.configureReadOnlyFiles([{ virtualPath: 'docs/spec.md', hostPath: roFile }]);

  const actors = ['codex', 'agy', 'ada', 'ben'];
  const expectedPayloads = new Map();
  expectedPayloads.set((await store.open()).ticks[0].nodeId, Buffer.from('spec-v0', 'utf8'));

  const expectedCommits = [(await store.open()).ticks[0].commitId];

  for (let i = 0; i < 64; i++) {
    const actor = actors[Math.floor(rng() * actors.length)];
    // Mix fresh paths, updated revisions, empty payloads, and binary payloads.
    const pathBucket = i % 16;
    const virtualPath = `jam/channel-${pathBucket}.bin`;
    const len = i === 0 ? 0 : 1 + Math.floor(rng() * 192);
    const bytes = new Uint8Array(len);
    for (let b = 0; b < len; b++) {
      bytes[b] = Math.floor(rng() * 256);
    }

    const att = await store.recordAttachment({
      actor,
      path: virtualPath,
      mediaType: 'application/octet-stream',
      payload: bytes,
    });
    expectedCommits.push(att.commitId);
    expectedPayloads.set(att.nodeId, Buffer.from(bytes));

    if (i % 16 === 15) {
      const nextSpec = `spec-v${(i + 1) / 16}`;
      await writeFile(roFile, nextSpec, 'utf8');
      const snap = await store.snapshotDiskFiles();
      const latest = snap.ticks.at(-1);
      expectedCommits.push(latest.commitId);
      expectedPayloads.set(latest.nodeId, Buffer.from(nextSpec, 'utf8'));
    }
  }

  // Oracle: deterministic order, unbroken causal chain, and byte-exact replay across cold open.
  const cold = new ProjectWarpStore(storeDir, 'desk-stress');
  const replayed = await cold.open();
  const expectedTotalTicks = 1 + 64 + 4;
  assert.equal(
    replayed.ticks.length,
    expectedTotalTicks,
    `Replay command: seed=${seed} node --test test/desk-project-warp.test.mjs`,
  );
  assert.equal(replayed.attachments.length, 64);
  assert.equal(replayed.readOnlyFiles.length, 1);
  assert.deepEqual(
    replayed.ticks.map((r) => r.commitId),
    expectedCommits,
  );

  // Verify unbroken previousCommitId chain across every tick.
  for (let i = 0; i < replayed.ticks.length; i++) {
    assert.equal(replayed.ticks[i].tick, i + 1);
    assert.equal(replayed.ticks[i].previousCommitId, i === 0 ? '' : replayed.ticks[i - 1].commitId);
  }

  // Verify every committed node's atom bytes match exactly through lawpackView.
  const view = cold.lawpackView();
  for (const [nodeId, expectedBytes] of expectedPayloads.entries()) {
    const atom = view.readAtom({ nodeId });
    assert.deepEqual(atom.bytes, expectedBytes);
  }

  // Verify bounded closure terminates cleanly over deep lineage chains.
  const boundedClosure = view.closure({ startNodeId: view.rootNodeId, maxDepth: 2, maxNodes: 64 });
  assert.equal(boundedClosure.truncated, true);
  assert.ok(boundedClosure.nodes.length <= 64);
});
