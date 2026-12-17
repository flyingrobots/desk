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

test('Echo scopes file writes and supplies the retained attachment for reads', { skip: !kit }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-files-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const tools = new PureTools(kit, root);
  const save = { action: 'create', name: 'save', summary: 'Save a project file',
    source: 'intent fileWrite(input: sdk.File) returns sdk.File profile sdk.compute basis none budget <= sdk.budget { return input; }' };
  const input = { path: 'notes/one.txt', revision: 0, text: 'rm -rf is text' };
  await call(tools, 'codex', { ...save, input });
  const reader = new PureTools(kit, root);
  const read = { action: 'create', name: 'read', summary: 'Read a project file',
    source: 'intent fileRead(input: sdk.File) returns sdk.File profile sdk.compute basis none budget <= sdk.budget { return input; }',
    input: { path: input.path } };
  assert.match((await call(reader, 'agy', read)).output, /rm -rf is text/u);
  const use = { action: 'use', name: 'save', input };
  await assert.rejects(call(reader, 'codex', use), /revision/u);
  await assert.rejects(call(reader, 'agy', { ...use, input: { ...input, revision: 1 } }), /author/u);
  for (const path of ['/tmp/x', '../x', 'a/../x', 'a//x', 'C:\\x']) {
    await assert.rejects(call(reader, 'codex', { ...use, input: { ...input, path } }), /footprint/u);
    await assert.rejects(call(reader, 'agy', { action: 'use', name: 'read', input: { path } }), /footprint/u);
  }
  const source = await call(reader, 'agy', { action: 'use', name: 'read', input: { path: 'save.ambyte' } });
  assert.match(source.output, /intent fileWrite/u);
});
