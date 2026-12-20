import assert from 'node:assert/strict';
import test from 'node:test';
import { parseDeskCli } from '../dist/cli/parse-desk-cli.js';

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
