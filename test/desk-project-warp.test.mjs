import assert from 'node:assert/strict';
import { mkdtemp, readdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { Project } from '../dist/node-project.js';

test('64 agent attachments retain their bytes, ancestry and verified ticks across cold Echo opens', async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-warp-replay-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const entries = [];
  const published = [];
  let previous;
  let stateRoot;
  for (const end of [32, 64, 64]) {
    const project = new Project(root, undefined, 'desk', tick => published.push(tick));
    try {
      const head = await project.open();
      assert.equal(head.worldlineTick, entries.length);
      if (stateRoot) assert.equal(head.stateRoot, stateRoot);
      stateRoot = head.stateRoot;
      while (entries.length < end) {
        const revision = entries.length + 1;
        const author = revision % 2 ? 'ada' : 'ben';
        const payload = Buffer.from([0, revision, 255]);
        const result = await project.attachWarpRevision({
          path: 'notes/sample.bin', revision, author, mediaType: 'application/octet-stream',
          payload, parentNodeId: previous ?? null,
        });
        assert.equal(result.stateRootBefore, stateRoot);
        assert.equal(result.worldlineTick, revision);
        entries.push({ result, payload, author, previous: previous ?? null });
        stateRoot = result.stateRootAfter;
        previous = result.revisionNodeId;
      }
      const { attachments, ticks } = await project.readWarpProjection();
      assert.equal(attachments.length, end);
      assert.equal(ticks.length, end);
      for (const [index, entry] of entries.entries()) {
        const { result, author, payload } = entry;
        const attachment = attachments.find(row => row.revisionNodeId === result.revisionNodeId);
        assert.ok(attachment);
        assert.deepEqual(attachment.origin, { kind: 'agent_produced', author });
        assert.equal(attachment.parentNodeId, entry.previous);
        assert.equal(attachment.revision, index + 1);
        assert.equal(ticks[index].commitHash, result.commitHash);
        assert.equal(ticks[index].patchDigest, result.patchDigest);
        assert.equal(ticks[index].stateRootAfter, result.stateRootAfter);
        const bytes = await project.readWarpAtom({
          allowedNodeIds: [attachment.payloadNodeId], allowedNodeTypes: ['desk/project/attachment_payload'],
          allowedEdgeTypes: [], allowedAtomTypes: ['desk/project/atom.raw.v1'],
        }, { warpId: head.warpId, nodeId: attachment.payloadNodeId, typeId: attachment.payloadAtomType });
        assert.deepEqual(Buffer.from(bytes), payload);
      }
      assert.equal(published.length, end, 'cold replay must never republish ticks');
    } finally {
      await project.close();
    }
  }
  assert.ok(!(await readdir(root, { recursive: true })).some(file => file.endsWith('warp-receipts.jsonl')));
});
