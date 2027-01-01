import assert from 'node:assert/strict';
import { test } from 'node:test';
import { kittenIdentity, kittenIdentityDigest, syncKittensToWarp } from '../dist/kittens.js';
import { parseAgentProfiles } from '../dist/node-agents.js';
import { agentColor } from '../dist/ui/agent-colors.js';

test('parseAgentProfiles preserves unified Kitten appearance fields and agentColor honors them', () => {
  const profiles = parseAgentProfiles({
    agents: [
      {
        id: 'local',
        transport: 'openai',
        baseUrl: 'http://127.0.0.1:1234/v1',
        voice: 'af_bella',
        color: 'success',
        shape: 'figure8',
        mesh: 'assets/bennu.glb',
      },
    ],
  });

  const local = profiles[0];
  assert.ok(local !== undefined);
  assert.equal(local.voice, 'af_bella');
  assert.equal(local.color, 'success');
  assert.equal(local.shape, 'figure8');
  assert.equal(local.mesh, 'assets/bennu.glb');
  assert.equal(agentColor('local', profiles), 'success');

  const identity = kittenIdentity(local);
  assert.equal(identity.id, 'local');
  assert.equal(identity.voice, 'af_bella');
  assert.equal(kittenIdentityDigest(identity).length, 64);
});

test('syncKittensToWarp commits new and changed Kitten identities into the WARP graph store', async () => {
  const profiles = parseAgentProfiles({
    agents: [
      { id: 'codex', command: 'codex', args: ['exec', '-'] },
      { id: 'local', transport: 'openai', voice: 'af_bella', color: 'success' },
    ],
  });

  const files = new Map();
  const transactions = [];
  const store = {
    async read() {
      return { files: [...files.values()] };
    },
    async transact(agent, ops, invocation) {
      transactions.push({ agent, ops, invocation });
      for (const op of ops) {
        files.set(op.path, { path: op.path, revision: 1, source: op.text });
      }
      return ops;
    },
  };

  await syncKittensToWarp(profiles, store, 'inv-1');
  assert.equal(transactions.length, 1);
  assert.equal(transactions[0]?.ops.length, 2);
  assert.equal(transactions[0]?.ops[0]?.path, 'kittens/codex.json');
  assert.equal(transactions[0]?.ops[1]?.path, 'kittens/local.json');

  // Re-running with identical profiles produces zero writes (idempotent).
  await syncKittensToWarp(profiles, store, 'inv-2');
  assert.equal(transactions.length, 1);
});

test('Kitten sync preserves every change and its writer across profile reordering', async () => {
  const profiles = parseAgentProfiles({ agents: Array.from({ length: 17 }, (_, i) =>
    ({ id: 'local' + i, transport: 'openai' })) });
  const writes = [];
  const store = {
    async read() { return { files: [] }; },
    async transact(actor, ops) {
      assert.ok(ops.length <= 16);
      writes.push(...ops.map(op => [op.path, actor]));
    },
  };
  await syncKittensToWarp(profiles, store, 'first');
  assert.equal(new Map(writes).size, 17);
  const first = new Map(writes.splice(0));
  await syncKittensToWarp(profiles.reverse(), store, 'second');
  assert.deepEqual(new Map(writes), first);
});

test('Project buttons select configured profiles', async () => {
  const { avatarButtons } = await import('../dist/ui/project-drawer.js');
  assert.deepEqual(avatarButtons(120, 40, ['local']).map(b => b.agent), ['local']);
});

test('the profile writer identity is reserved to Desk', () => {
  assert.throws(() => parseAgentProfiles({ agents: [{ id: 'desk', transport: 'openai' }] }), /reserved/u);
});

test('syncKittensToWarp aborts before committing transactions when its signal is aborted', async () => {
  const profiles = parseAgentProfiles({
    agents: [{ id: 'codex', command: 'codex', args: ['exec', '-'] }],
  });
  const controller = new AbortController();
  let committed = 0;
  const store = {
    async read() {
      controller.abort();
      return { files: [] };
    },
    async transact() {
      committed += 1;
    },
  };
  await syncKittensToWarp(profiles, store, 'inv-abort', controller.signal);
  assert.equal(committed, 0, 'aborted kitten sync must not commit ticks');
});
