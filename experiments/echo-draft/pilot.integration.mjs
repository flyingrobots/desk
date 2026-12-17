import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../../dist/desk-app.js';
import { openEchoDraftEngine } from '../../dist/echo-draft-engine.js';

const directory = new URL('../../target/desk-echo/', import.meta.url);
const bindings = createRequire(directory)('./index.cjs');

test('the pilot Wasm binary excludes trusted control exports', () => {
  const binary = readFileSync(new URL('desk_echo_draft_bg.wasm', directory));
  const exports = WebAssembly.Module.exports(new WebAssembly.Module(binary)).map(({ name }) => name);
  assert.deepEqual(Object.keys(bindings), ['PilotDraft']);
  assert.ok(exports.includes('pilotdraft_replace'));
  assert.ok(!exports.includes('dispatch_control_intent_trusted'));
  assert.ok(!exports.includes('witness_committing_tick'));
  assert.ok(!exports.includes('edit_propose'));
});

test('Desk renders the Echo reading and recovers a dropped publication without another commit', async () => {
  const engine = openEchoDraftEngine(bindings, 'drop-first');
  const ctx = initDefaultContext();
  const app = createDeskApp(ctx, engine);
  let runtime;
  try {
    runtime = await testRuntime(app, { ctx, width: 80, height: 24 });
    await runtime.press('i');
    await runtime.pulse(0.25);
    await runtime.press('D');
    assert.equal(runtime.model.text, 'D');
    assert.match(runtime.frame.getRow(22).map(({ char }) => char).join(''), /^:: D/u);
    await runtime.press('\x1b');
    await runtime.press('i');
    await runtime.pulse(0.25);
    assert.match(runtime.frame.getRow(22).map(({ char }) => char).join(''), /^:: D/u);
    await runtime.press('\x7f');
    assert.equal(runtime.model.text, '');
    const changes = runtime.messages.filter(({ type }) => type === 'draft.changed');
    assert.deepEqual(changes.map(({ revision, text }) => [revision, text]), [[0n, ''], [1n, 'D'], [2n, '']]);
    assert.equal(changes[1].recovered, true);
    assert.equal(changes[2].recovered, undefined);
    assert.match(changes[1].commitId, /^[0-9a-f]{64}$/u);
    assert.match(changes[2].commitId, /^[0-9a-f]{64}$/u);
    assert.notEqual(changes[1].commitId, changes[2].commitId);
  } finally {
    await runtime?.teardown();
    engine.dispose();
  }
});

test('stale and foreign bases refuse while unchanged text keeps the same commit', () => {
  const artifacts = [];
  const engine = openEchoDraftEngine(bindings, 'normal', (artifact) => artifacts.push(artifact));
  const other = openEchoDraftEngine(bindings);
  const changes = [];
  const foreign = [];
  const listener = engine.subscribeToDraft((change) => changes.push(change));
  const otherListener = other.subscribeToDraft((change) => foreign.push(change));
  try {
    const replace = (basis, text) => engine.dispatch({ type: 'draft.replace', basis, text });
    const initial = changes[0];
    assert.throws(() => replace(foreign[0].basis, 'foreign'), /stale or foreign/u);
    replace(initial.basis, 'Café 🌱');
    const committed = changes[1];
    replace(committed.basis, committed.text);
    assert.throws(() => replace(initial.basis, 'stale'), /stale or foreign/u);
    assert.equal(changes.length, 2);
    replace(committed.basis, '');
    assert.throws(() => replace(initial.basis, 'ABA'), /stale or foreign/u);
    assert.deepEqual(changes.map(({ revision }) => revision), [0n, 1n, 2n]);
    assert.deepEqual(artifacts.map(({ commitId }) => commitId), changes.slice(1).map(({ commitId }) => commitId));
    assert.deepEqual(artifacts.map(({ insertedBytes }) => insertedBytes), [10, 0]);
  } finally {
    listener.dispose();
    otherListener.dispose();
    engine.dispose();
    other.dispose();
  }
});

test('replaying the same synthetic edits in fresh sessions reproduces commit IDs', () => {
  function replay() {
    const engine = openEchoDraftEngine(bindings);
    const readings = [];
    const listener = engine.subscribeToDraft((reading) => readings.push(reading));
    try {
      for (const text of ['Café 🌱', '', 'Desk']) {
        engine.dispatch({ type: 'draft.replace', text, basis: readings.at(-1).basis });
      }
      return readings.map(({ text, revision, commitId }) => ({ text, revision, commitId }));
    } finally {
      listener.dispose();
      engine.dispose();
    }
  }
  assert.deepEqual(replay(), replay());
});

test('a prompt beyond the Echo budget remains editable and submits through Rust without a tick artifact', () => {
  const artifacts = [];
  const engine = openEchoDraftEngine(bindings, 'normal', (artifact) => artifacts.push(artifact));
  let reading;
  const listener = engine.subscribeToDraft((latest) => { reading = latest; });
  try {
    const text = `first line\n${'x'.repeat(256 * 1024 + 1)}`;
    engine.dispatch({ type: 'draft.replace', basis: reading.basis, text });
    assert.equal(reading.text, text);
    assert.equal(reading.commitId, undefined);
    assert.deepEqual(engine.dispatch({ type: 'prompt.submit', text: reading.text }), { type: 'prompt.submitted', text });
    engine.dispatch({ type: 'draft.replace', basis: reading.basis, text: '' });
    assert.equal(reading.text, '');
    assert.deepEqual(artifacts, []);
  } finally {
    listener.dispose();
    engine.dispose();
  }
});
