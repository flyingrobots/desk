import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { parseDeskCli } from '../dist/cli/parse-desk-cli.js';
import { DeskEchoTickSchema, DeskEngineStatusSchema } from '../dist/generated/cli/cli.zod.js';
import { resultSchemas } from '../dist/generated/cli/cli.schemas.js';

const root = fileURLToPath(new URL('..', import.meta.url));
const sha256 = (buf) => createHash('sha256').update(buf).digest('hex');

test('the Desk CLI parser accepts open from the shared GraphQL command model', () => {
  const parsed = parseDeskCli(['open']);
  assert.equal(parsed.ok, true);
  if (!parsed.ok) return;
  assert.equal(parsed.value.kind, 'command');
  if (parsed.value.kind !== 'command') return;
  assert.equal(parsed.value.invocation.command, 'open');
});

test('the Desk CLI parser rejects an unknown command', () => {
  const parsed = parseDeskCli(['explode']);
  assert.equal(parsed.ok, false);
});

test('cli.provenance.json digests match schemas/desk.application.graphql and all generated CLI outputs', () => {
  const cliDir = join(root, 'src/generated/cli');
  const provenance = JSON.parse(readFileSync(join(cliDir, 'cli.provenance.json'), 'utf8'));
  const schemaBytes = readFileSync(join(root, 'schemas/desk.application.graphql'));
  assert.equal(provenance.sourceDigest, sha256(schemaBytes), 'sourceDigest must match schemas/desk.application.graphql');
  assert.ok(provenance.outputs.length >= 4, 'expected generated CLI outputs in provenance');
  for (const output of provenance.outputs) {
    const fileBytes = readFileSync(join(cliDir, output.path));
    assert.equal(fileBytes.length, output.bytes, `${output.path} byte count mismatch`);
    assert.equal(sha256(fileBytes), output.sha256, `${output.path} SHA-256 mismatch`);
  }
});

test('generated CLI result schemas validate real emitted Parley wire records and reject malformed records', () => {
  const producer = { tool: 'desk', v: '0.1.0', hostname: 'test-host', pid: 4242 };
  const realStatus = {
    event: 'result',
    t: 1798629132223,
    seq: 2,
    run: '01MB3AD1QRZPH68WD7161CYPTD',
    engine: 'echo-wasm',
    _schema: { id: 'desk.engine.status', version: '1.0.0' },
    producer,
  };
  const realTick = {
    event: 'result',
    posture: 'committed',
    commitId: 'a'.repeat(64),
    stateRootBefore: '0'.repeat(64),
    stateRootAfter: '1'.repeat(64),
    worldlineTickAfter: '1',
    basisDigestBefore: '2'.repeat(64),
    basisDigestAfter: '3'.repeat(64),
    basisTickBefore: '0',
    startByte: 0,
    endByte: 0,
    insertedBytes: 1,
    t: 1798629132223,
    seq: 3,
    run: '01MB3AD1QRZPH68WD7161CYPTD',
    _schema: { id: 'desk.echo.tick', version: '1.0.0' },
    producer,
  };

  assert.equal(DeskEngineStatusSchema.safeParse(realStatus).success, true, 'DeskEngineStatusSchema must accept real wire record');
  assert.equal(DeskEngineStatusSchema.safeParse({ ...realStatus, session: 'ses_test' }).success, true, 'DeskEngineStatusSchema must accept optional session');
  assert.equal(DeskEchoTickSchema.safeParse(realTick).success, true, 'DeskEchoTickSchema must accept real wire record');
  assert.equal(DeskEchoTickSchema.safeParse({ ...realTick, session: 'ses_test' }).success, true, 'DeskEchoTickSchema must accept optional session');
  assert.equal(DeskEngineStatusSchema.safeParse({ ...realStatus, engine: 'bogus' }).success, false, 'DeskEngineStatusSchema must reject unknown engine');
  assert.equal(DeskEchoTickSchema.safeParse({ ...realTick, commitId: 'not-hex' }).success, false, 'DeskEchoTickSchema must reject malformed commitId');
  const { producer: _omittedStatusProducer, ...statusWithoutProducer } = realStatus;
  const { producer: _omittedTickProducer, ...tickWithoutProducer } = realTick;
  assert.equal(DeskEngineStatusSchema.safeParse(statusWithoutProducer).success, false, 'DeskEngineStatusSchema must require producer');
  assert.equal(DeskEchoTickSchema.safeParse(tickWithoutProducer).success, false, 'DeskEchoTickSchema must require producer');

  const statusEntry = resultSchemas.find((entry) => entry.id === 'desk.engine.status');
  const tickEntry = resultSchemas.find((entry) => entry.id === 'desk.echo.tick');
  assert.ok(statusEntry, 'expected desk.engine.status in resultSchemas');
  assert.ok(tickEntry, 'expected desk.echo.tick in resultSchemas');
  assert.ok(statusEntry.schema.required.includes('_schema'), 'status JSON schema must include Parley envelope');
  assert.ok(statusEntry.schema.required.includes('producer'), 'status JSON schema must require producer');
  assert.ok(tickEntry.schema.required.includes('commitId'), 'tick JSON schema must include commitId');
  assert.ok(tickEntry.schema.required.includes('producer'), 'tick JSON schema must require producer');
});
