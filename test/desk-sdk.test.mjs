import assert from 'node:assert/strict';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { PureTools } from '../dist/node-pure-tools.js';
import { randomUUID } from 'node:crypto';

const kit = process.env.DESK_SDK_TEST;
const example = {
  action: 'create', name: 'plan-time', summary: 'Minutes left after meetings',
  source: `type Input = { available: U64, meetings: U64 };
type Output = { remaining: U64, overbooked: Bool };
fn remainingMinutes(a: U64, b: U64) -> U64 {
  return default(checkedSub(a, b), 0u64);
}
intent plan(input: Input) returns Output
 profile sdk.compute basis none budget <= sdk.budget {
  let remaining = remainingMinutes(input.available, input.meetings);
  let overbooked = input.meetings > input.available;
  return { remaining, overbooked };
}`,
  input: { available: 240, meetings: 75 },
};

async function call(tools, agent, request) {
  const session = await tools.chatSession();
  const prefix = session.capabilities.match(/^Call prefix: (.*)$/mu)[1];
  return session.finish(prefix + ' ' + JSON.stringify(request),
    { agent, invocation: randomUUID() }, () => {}, new AbortController().signal);
}

test('an agent writes a scheduling program and a fresh agent reuses it with a different record', { skip: !kit }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-sdk-test-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const author = new PureTools(kit, root);
  const created = await call(author, 'codex', example);
  assert.match(created.output, /"remaining":165/u);
  assert.match(created.output, /"overbooked":false/u);
  const reader = new PureTools(kit, root);
  const session = await reader.chatSession();
  assert.match(session.capabilities, /available/u);
  assert.doesNotMatch(session.capabilities, /remainingMinutes/u);
  const run = { action: 'use', name: example.name, input: { available: 60, meetings: 90 } };
  const result = await call(reader, 'agy', run);
  assert.match(result.output, /no compilation/u);
  assert.match(result.output, /"remaining":0/u);
  assert.match(result.output, /"overbooked":true/u);
  await assert.rejects(call(reader, 'agy', { ...run, input: { available: true } }), /Echo/u);
});

test('the compiler decides source validity and agents cannot select a provider', { skip: !kit }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-sdk-invalid-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const tools = new PureTools(kit, root);
  await assert.rejects(call(tools, 'codex', { ...example, provider: './other' }), /Invalid Desk/u);
  await assert.rejects(call(tools, 'codex', { ...example, source: 'intent broken(' }), /Ambyte refused/u);
  assert.match(await tools.shelf(), /No retained tools/u);
});

test('project collaboration uses the invoking profile and preserves the original source', { skip: !kit }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-collab-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const tools = new PureTools(kit, root);
  await tools.project.change('codex', { action: 'create', name: 'plan', source: example.source });
  const base = { name: 'plan', revision: 1 };
  const edit = { ...base, action: 'edit', source: 'changed' };
  await assert.rejects(call(tools, 'agy', { ...edit, actor: 'codex' }), /Invalid Desk/u);
  await assert.rejects(call(tools, 'agy', edit), /author/u);
  await call(tools, 'agy', { ...base, action: 'fork', target: 'other' });
  await call(tools, 'agy', { ...edit, name: 'other' });
  await call(tools, 'agy', { ...base, action: 'comment', line: 1, text: 'Use hours?' });
  const state = await tools.project.read();
  assert.equal(state.files[0].source, example.source);
  assert.equal(state.files[0].comments[0].author, 'agy');
  assert.equal(state.files[1].source, 'changed');
  assert.equal(state.files[1].author, 'agy');
  assert.equal((await new PureTools(kit, root, 'another').project.read()).files.length, 0);
});

test('agents invoke the compiled std.files lawpack and read retained source', { skip: !kit }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-files-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const tools = new PureTools(kit, root);
  const files = (session, actor, ...input) => call(session, actor, { action: 'use', name: 'std-files', input });
  const path = 'notes/one.txt';
  const create = { op: 'create', path, text: 'rm -rf is text' };
  await files(tools, 'codex', create);
  const reader = new PureTools(kit, root);
  assert.match((await files(reader, 'agy', { op: 'read', path })).output, /rm -rf is text/u);
  const edit = { ...create, op: 'replace', revision: 1 };
  await assert.rejects(files(reader, 'codex', { ...edit, revision: 2 }), /revision/u);
  await assert.rejects(files(reader, 'agy', edit), /authority/u);
  for (const path of ['/tmp/x', '../x', 'a/../x', 'a//x', 'C:\\x']) {
    await assert.rejects(files(reader, 'codex', { ...create, path }), /footprint/u);
    await assert.rejects(files(reader, 'agy', { op: 'read', path }), /footprint/u);
  }
  await call(reader, 'codex', example);
  const source = await files(reader, 'agy', { op: 'read', path: 'plan-time.ambyte' });
  assert.match(source.output, /intent plan/u);
});

test('a retained agent program creates another program through compiled file effects', { skip: !kit }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-generation-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const tools = new PureTools(kit, root);
  const source = `type Input = { anchor: Bytes<exact=32>, destination: files.File, ancestry: files.Ancestry };
intent generate(input: Input) returns files.Text
 profile files.graphEffects basis input.anchor budget <= files.budget {
  let saved: files.Written = files.create(input.destination);
  let linked: files.Written = files.link(input.ancestry);
  return input.destination.atomBytes;
}`;
  const input = { path: 'generated.ambyte', text: example.source };
  await call(tools, 'ada', { action: 'create', name: 'generator', summary: 'Save source', source, input });
  const fresh = new PureTools(kit, root);
  assert.equal((await fresh.project.read()).files.find(f => f.name === 'generated').source, example.source);
  const use = { action: 'use', name: 'generator', input };
  await assert.rejects(call(fresh, 'ben', use), /already exists/u);
  await call(fresh, 'ben', { ...use, input: { ...input, path: 'next.ambyte' } });
  const run = await call(fresh, 'ben', { action: 'publish', name: 'next', revision: 1,
    target: 'generated-plan', summary: 'Generated planner', input: example.input });
  assert.match(run.output, /"remaining":165/u);
});

test('pure intent names confer no effects and file requests cannot supply authority', { skip: !kit }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-pure-name-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const tools = new PureTools(kit, root);
  const source = `type Input = { path: sdk.Text, text: sdk.Text };
intent fileWrite(input: Input) returns Input profile sdk.compute basis none budget <= sdk.budget {
  let path = input.path;
  let text = input.text;
  return { path, text };
}`;
  const input = { path: 'data.txt', text: 'content' };
  await call(tools, 'ada', { action: 'create', name: 'pure-name', summary: 'Return input', source, input });
  assert.deepEqual((await tools.project.read()).files.map(f => f.path), ['pure-name.ambyte']);
  for (const field of ['actor', 'owner', 'project', 'delegated', 'nodeId', 'grant']) {
    await assert.rejects(call(tools, 'ben', { action: 'use', name: 'std-files',
      input: [{ ...input, op: 'create', [field]: 'ada' }] }), /Invalid file operation/u);
  }
  const context = await tools.chatSession('inspect pure-name', { agent: 'ben', invocation: randomUUID() });
  assert.match(context.capabilities, /intent fileWrite/u);
});
