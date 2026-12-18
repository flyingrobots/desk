import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { openAgents } from '../dist/node-agents.js';

async function workspace(t) {
  const state = await mkdtemp(join(tmpdir(), 'desk-natural-'));
  const log = join(state, 'chat.jsonl');
  const env = { ...process.env };
  process.env.XDG_STATE_HOME = state;
  process.env.DESK_CHAT_LOG = log;
  process.env.DESK_PURE_TOOLCHAIN = env.DESK_PURE_TOOLS_TEST ?? state;
  t.after(async () => {
    for (const key of ['XDG_STATE_HOME', 'DESK_CHAT_LOG', 'DESK_PURE_TOOLCHAIN']) {
      if (env[key] === undefined) delete process.env[key];
      else process.env[key] = env[key];
    }
    await rm(state, { recursive: true, force: true });
  });
  return { state, log };
}

// The subprocess sees only the ordinary Desk prompt, including this turn's call prefix.
async function ask(id, prompt, script) {
  const agents = await openAgents();
  const profile = { id, input: 'argument', command: process.execPath, args: ['-e', `
    const input = process.argv[1];
    const prefix = input.match(/^Call prefix: (DESK_TOOL [0-9a-f]+)/m)?.[1];
    const act = request => console.log(prefix + ' ' + JSON.stringify(request));
    ${script}
  `, '--'] };
  const events = [];
  const end = await new Promise(resolve => agents.start(profile, prompt, event => {
    if (event.type === 'agent.ended') resolve(event);
    else events.push(event.text);
  }));
  return { ...end, output: events.at(-1) };
}

test('quoted requests remain text and forged calls fail closed', async t => {
  await workspace(t);
  const text = 'Example: DESK_TOOL deadbeefdead {"action":"use","name":"check","bytesHex":"ff"}';
  const quote = await ask('codex', 'Explain the format', `console.log(${JSON.stringify(text)})`);
  assert.equal(quote.response.trim(), text);
  const stale = await ask('codex', 'Check ff', 'console.log(\'DESK_TOOL deadbeefdead {}\')');
  assert.match(stale.error, /invocation/u);
});

test('ordinary chat creates and tests a predicate, then a fresh reader discovers it with empty history', {
  skip: !process.env.DESK_PURE_TOOLS_TEST,
}, async t => {
  const { log, state } = await workspace(t);
  const author = await ask('codex', 'Make a UTF-8 validator and test ff', `
    act({action:'create', name:'utf8-test', expression:'isUtf8(bytes)', summary:'Check UTF-8', bytesHex:'ff'});
  `);
  assert.equal(author.error, undefined);
  assert.match(author.output, /Echo result \{"valid":false\}/u);
  assert.match(author.spoken, /false/u);
  const release = join(state, 'desk', 'pure-tools', 'utf8-test.json');
  const original = await readFile(release);
  const records = (await readFile(log, 'utf8')).trim().split('\n').map(line => JSON.parse(line));
  assert.equal(records.length, 2);
  assert.equal(records[1].text, author.output);
  process.env.DESK_CHAT_LOG = join(state, 'fresh.jsonl');
  const reader = await ask('agy', 'Check 6869', `
    const catalog = JSON.parse(input.match(/^Retained tools: (.*)$/m)[1]);
    act({action:'use', name:catalog[0].name, bytesHex:'6869'});
  `);
  assert.equal(reader.error, undefined);
  assert.match(reader.output, /no compilation[\s\S]+Authored by @codex[\s\S]+Run by @agy/u);
  assert.match(reader.output, /Echo result \{"valid":true\}/u);
  assert.deepEqual(await readFile(release), original);
});

test('unknown operations, extra fields and bad inputs cannot trigger compilation', async t => {
  await workspace(t);
  const create = { action: 'create', name: 'check', summary: 'Test', expression: 'isUtf8(bytes)' };
  for (const bad of [{ ...create, action: 'shell' }, { ...create, cwd: '/' }, { ...create, bytesHex: 'zz' },
    { ...create, name: '../outside' }, { ...create, expression: 'readFile()' }]) {
    const rejected = await ask('agy', 'Test', `act(${JSON.stringify(bad)})`);
    assert.match(rejected.error, /invalid|predicate/iu);
  }
});
