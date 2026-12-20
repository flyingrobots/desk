import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { Project } from '../dist/node-project.js';
import { PureTools } from '../dist/node-pure-tools.js';

const kit = process.env.DESK_SDK_TEST;

test('empty Desk Project backed by std.files starts with zero attachments and ticks', { skip: !kit }, async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-warp-empty-'));
  t.after(() => rm(root, { recursive: true, force: true }));

  const project = new Project(root, kit);
  const state = await project.read();
  assert.deepEqual(state.files, []);
  assert.deepEqual(state.history, []);
  assert.deepEqual(state.ticks, []);
});

test('std.files enforces creator/author/owner, historical forks, footprint confinement, and cold-open replay', { skip: !kit }, async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-warp-rfc0011-'));
  t.after(() => rm(root, { recursive: true, force: true }));

  const project = new Project(root, kit, 'desk', undefined, (actor, path) => actor === 'ben' && path === 'tracks/nebula.ambyte');
  const [created] = await project.transact('ada', [
    { op: 'create', path: 'tracks/nebula.ambyte', text: 'v1' },
  ]);
  assert.ok(created.node);
  assert.ok(created.commit);

  await project.transact('ben', [
    { op: 'replace', path: 'tracks/nebula.ambyte', revision: 1, text: 'v2' },
    { op: 'fork', path: 'tracks/nebula.ambyte', revision: 1, destination: 'tracks/nebula-fork.ambyte' },
  ]);

  await assert.rejects(
    project.transact('ben', [{ op: 'read', path: '../outside.txt' }]),
    /footprint/iu,
  );

  const cold = await new Project(root, kit).read();
  const mainFile = cold.files.find((f) => f.path === 'tracks/nebula.ambyte');
  const forkFile = cold.files.find((f) => f.path === 'tracks/nebula-fork.ambyte');
  assert.deepEqual([mainFile?.creator, mainFile?.author, mainFile?.owner, mainFile?.source], ['ada', 'ben', 'ada', 'v2']);
  assert.deepEqual([forkFile?.creator, forkFile?.author, forkFile?.owner, forkFile?.source], ['ben', 'ben', 'ben', 'v1']);
  assert.equal(forkFile?.attachment?.parent, created.commit);
});

test('std.files preserves order across 20 attachments and rejects tampered tick receipts on cold open', { skip: !kit }, async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-warp-stress-'));
  t.after(() => rm(root, { recursive: true, force: true }));

  const project = new Project(root, kit);
  const expectedCommits = [];
  for (let i = 0; i < 20; i++) {
    const actor = i % 2 === 0 ? 'codex' : 'agy';
    const [row] = await project.transact(actor, [
      { op: 'create', path: `jam/step-${i}.json`, text: `{"step":${i}}` },
    ]);
    expectedCommits.push(row.commit);
  }

  const cold = await new Project(root, kit).read();
  assert.equal(cold.files.length, 20);
  assert.deepEqual(
    cold.files.map((f) => f.attachment?.commit),
    expectedCommits,
  );

  const tickPath = join(root, '1', 'tick.json');
  const parsed = JSON.parse(await readFile(tickPath, 'utf8'));
  parsed.event.change.attachments[0].text = '{"step":999}';
  await writeFile(tickPath, JSON.stringify(parsed), 'utf8');
  await assert.rejects(new Project(root, kit).read(), /mismatch|digest|corrupt/iu);
});

test('pure sdk.compute releases and std.files project attachments coexist in PureTools', { skip: !kit }, async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-warp-pure-coexist-'));
  t.after(() => rm(root, { recursive: true, force: true }));

  const tools = new PureTools(kit, root);
  const session = await tools.chatSession();
  const prefix = session.capabilities.match(/^Call prefix: (.*)$/mu)[1];
  const controller = new AbortController();

  const pureReply = await session.finish(
    prefix + ' ' + JSON.stringify({
      action: 'create',
      name: 'add-one',
      summary: 'Increment a U64',
      source: 'intent addOne(n: U64) returns U64 profile sdk.compute basis none budget <= sdk.budget { let out = default(checkedAdd(n, 1u64), 0u64); return out; }',
      input: 41,
    }),
    { agent: 'codex', invocation: randomUUID() },
    () => {},
    controller.signal,
  );
  assert.match(pureReply.output, /42/u);

  const fileReply = await session.finish(
    prefix + ' ' + JSON.stringify({
      action: 'use',
      name: 'std-files',
      input: [{ op: 'create', path: 'notes/pure.txt', text: 'ok' }],
    }),
    { agent: 'agy', invocation: randomUUID() },
    () => {},
    controller.signal,
  );
  assert.match(fileReply.output, /Echo std\.files/u);
});
