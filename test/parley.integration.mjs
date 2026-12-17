import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import resultSchema from '../schemas/desk.engine.status.v1.json' with { type: 'json' };
import { SCHEMAS, checkRecord } from '../target/desk-parley/writer.mjs';

const entry = fileURLToPath(new URL('../scripts/desk-cli.mjs', import.meta.url));
const schemas = new Map(SCHEMAS.map(({ id, version, schema }) => [`${id}@${version}`, schema]));
schemas.set('desk.engine.status@1.0.0', resultSchema);

function records(text) {
  return text.split('\n').filter(Boolean).map((line) => {
    const record = JSON.parse(line);
    const { id, version } = record._schema;
    const schema = schemas.get(`${id}@${version}`);
    assert.ok(schema, `missing schema for ${id}@${version}`);
    assert.deepEqual(checkRecord(record, schema), { ok: true }, line);
    return record;
  });
}

function invoke(t, args, echoPilot = '0') {
  const cwd = mkdtempSync(join(tmpdir(), 'desk-parley-test-'));
  t.after(() => rmSync(cwd, { recursive: true }));
  const env = { ...process.env, DESK_ECHO_PILOT: echoPilot, XDG_STATE_HOME: join(cwd, 'state') };
  delete env.PARLEY_VOUS_HISTORY;
  const child = spawnSync(process.execPath, [entry, ...args], { cwd, env, encoding: 'utf8' });
  assert.ifError(child.error);
  return child;
}

function verifyStatus(t, engine, echoPilot) {
  const child = invoke(t, ['status'], echoPilot);
  assert.equal(child.status, 0, child.stderr);
  assert.deepEqual(records(child.stderr), []);
  const [bootstrap, result, end] = records(child.stdout);
  assert.equal(bootstrap.event, 'run');
  assert.equal(result.engine, engine);
  assert.equal(end.status, 0);
  const receipt = records(readFileSync(bootstrap.paths.receipt, 'utf8'));
  assert.deepEqual(receipt.find((record) => record.event === 'result'), result);
  assert.deepEqual(receipt.at(-1), end);
}

test('status emits a schema-valid Rust/Wasm result and receipt', (t) => {
  verifyStatus(t, 'rust-wasm', '0');
});

const echoBuild = new URL('../target/desk-echo/index.cjs', import.meta.url);
test('status checks the opt-in Echo/Wasm engine', { skip: !existsSync(echoBuild) }, (t) => {
  verifyStatus(t, 'echo-wasm', '1');
});

test('discovery publishes the result schema and invalid arguments emit diagnostic JSON Lines', (t) => {
  for (const args of [['status', '--help'], ['--schema']]) {
    const discovery = invoke(t, args);
    assert.equal(discovery.status, 0, discovery.stderr);
    assert.deepEqual(records(discovery.stderr), []);
    assert.ok(records(discovery.stdout).some((record) => record.event === 'schema'
      && Object.values(record).some((value) => value?.$id === resultSchema.$id)));
  }
  const failure = invoke(t, ['status', 'unexpected']);
  assert.equal(failure.status, 3);
  assert.deepEqual(records(failure.stdout), []);
  assert.equal(records(failure.stderr)[0].code, 'startup.arguments_invalid');
});
