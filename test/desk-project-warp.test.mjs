import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { ProjectWarpStore } from '../dist/project-warp.js';

const sha256 = (text) => createHash('sha256').update(text).digest('hex');

test('Golden: agent WARP attachment and read-only disk file projection are both readable via echo.warp@1 bindings', async (t) => {
  const dir = await mkdtemp(join(tmpdir(), 'desk-warp-golden-'));
  const diskDir = await mkdtemp(join(tmpdir(), 'desk-warp-disk-'));
  t.after(async () => {
    await rm(dir, { recursive: true, force: true });
    await rm(diskDir, { recursive: true, force: true });
  });

  const readmePath = join(diskDir, 'README.md');
  await writeFile(readmePath, '# Desk Space\nRead-only host context.\n', 'utf8');

  const store = new ProjectWarpStore(dir, 'desk-golden');
  await store.configureReadOnlyFiles([{ virtualPath: 'docs/README.md', hostPath: readmePath }]);
  const attachment = await store.recordAttachment({
    actor: 'codex',
    path: 'tracks/nebula.ambyte',
    mediaType: 'application/vnd.ambyte+json',
    payload: JSON.stringify({ bpm: 78, scale: 'Dorian' }),
  });

  assert.equal(attachment.actor, 'codex');
  assert.equal(attachment.digest, sha256(JSON.stringify({ bpm: 78, scale: 'Dorian' })));
  assert.ok(attachment.nodeId);
  assert.ok(attachment.commitId);

  const view = store.lawpackView();
  const atomAtt = view.readAtom({ nodeId: attachment.nodeId });
  assert.equal(JSON.parse(atomAtt.bytes.toString('utf8')).bpm, 78);

  const roNode = view.resolvePath('docs/README.md');
  assert.equal(roNode.readOnly, true);
  const atomRo = view.readAtom({ nodeId: roNode.nodeId });
  assert.match(atomRo.bytes.toString('utf8'), /Desk Space/);

  const edges = view.outgoingEdges({ nodeId: view.rootNodeId });
  assert.ok(edges.some((e) => e.targetNodeId === attachment.nodeId));
  assert.ok(edges.some((e) => e.targetNodeId === roNode.nodeId));
});

test('Edges: empty project behaves cleanly and disk file updates reflect on next snapshot without corrupting prior ticks', async (t) => {
  const dir = await mkdtemp(join(tmpdir(), 'desk-warp-edges-'));
  const diskDir = await mkdtemp(join(tmpdir(), 'desk-warp-disk2-'));
  t.after(async () => {
    await rm(dir, { recursive: true, force: true });
    await rm(diskDir, { recursive: true, force: true });
  });

  const emptyStore = new ProjectWarpStore(dir, 'desk-empty');
  const emptyState = await emptyStore.open();
  assert.equal(emptyState.attachments.length, 0);
  assert.equal(emptyState.readOnlyFiles.length, 0);
  assert.equal(emptyState.ticks.length, 0);

  const notePath = join(diskDir, 'notes.txt');
  await writeFile(notePath, 'v1\n', 'utf8');
  await emptyStore.configureReadOnlyFiles([{ virtualPath: 'notes.txt', hostPath: notePath }]);
  const snap1 = await emptyStore.snapshotDiskFiles();
  assert.equal(snap1.ticks.length, 1);

  await writeFile(notePath, 'v2\n', 'utf8');
  const snap2 = await emptyStore.snapshotDiskFiles();
  assert.equal(snap2.ticks.length, 2);
  assert.equal(snap2.ticks[0].commitId, snap1.ticks[0].commitId);

  const roNode = emptyStore.lawpackView().resolvePath('notes.txt');
  assert.equal(emptyStore.lawpackView().readAtom({ nodeId: roNode.nodeId }).bytes.toString('utf8'), 'v2\n');
});

test('Known failure modes: writes to read-only projections are rejected and corrupted attachment digests fail cold-open replay', async (t) => {
  const dir = await mkdtemp(join(tmpdir(), 'desk-warp-fail-'));
  const diskDir = await mkdtemp(join(tmpdir(), 'desk-warp-disk3-'));
  t.after(async () => {
    await rm(dir, { recursive: true, force: true });
    await rm(diskDir, { recursive: true, force: true });
  });

  const roPath = join(diskDir, 'locked.txt');
  await writeFile(roPath, 'immutable', 'utf8');

  const store = new ProjectWarpStore(dir, 'desk-fail');
  await store.configureReadOnlyFiles([{ virtualPath: 'locked.txt', hostPath: roPath }]);
  await store.snapshotDiskFiles();

  await assert.rejects(
    store.recordAttachment({
      actor: 'agy',
      path: 'locked.txt',
      mediaType: 'text/plain',
      payload: 'tamper',
    }),
    /read-only/iu,
  );

  await store.recordAttachment({
    actor: 'agy',
    path: 'agent/out.txt',
    mediaType: 'text/plain',
    payload: 'valid',
  });

  // Corrupt the persisted receipt digest on disk
  const receiptFile = join(dir, 'warp-receipts.jsonl');
  const raw = await readFile(receiptFile, 'utf8');
  await writeFile(receiptFile, raw.replace(sha256('valid'), '0'.repeat(64)), 'utf8');

  const cold = new ProjectWarpStore(dir, 'desk-fail');
  await assert.rejects(cold.open(), /digest|mismatch|corrupt/iu);
});

test('Fuzz and stress: replaying many agent attachments preserves order and receipt integrity', async (t) => {
  const dir = await mkdtemp(join(tmpdir(), 'desk-warp-stress-'));
  t.after(() => rm(dir, { recursive: true, force: true }));

  const store = new ProjectWarpStore(dir, 'desk-stress');
  const expected = [];
  for (let i = 0; i < 20; i++) {
    const payload = `note-${i}-${'x'.repeat((i % 5) * 17)}`;
    const att = await store.recordAttachment({
      actor: i % 2 === 0 ? 'codex' : 'agy',
      path: `jam/step-${i}.json`,
      mediaType: 'application/json',
      payload,
    });
    expected.push(att.commitId);
  }

  const cold = new ProjectWarpStore(dir, 'desk-stress');
  const replayed = await cold.open();
  assert.equal(replayed.attachments.length, 20);
  assert.deepEqual(
    replayed.attachments.map((a) => a.commitId),
    expected,
  );
});
