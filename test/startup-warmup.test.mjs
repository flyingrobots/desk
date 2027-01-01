import assert from 'node:assert/strict';
import test from 'node:test';
import { warmRoom } from '../dist/node-warmup.js';

const local = { id: 'local', transport: 'openai', model: 'test-1', baseUrl: 'http://127.0.0.1:1234/v1' };

test('only committed local warm-ups run, once per active model, with no chat, tools or playback', async t => {
  const requests = [], records = [], seen = [];
  const release = Promise.withResolvers();
  const started = Promise.withResolvers();
  const signal = new AbortController().signal;
  const speech = {
    engines: ['Kokoro'],
    async warm(engine, owner, voice) {
      assert.equal(engine, 'Kokoro');
      assert.equal(owner, signal);
      assert.equal(voice, 'af_bella');
      assert.ok(records.some(r => r.id === 'Kokoro' && r.state === 'warming'));
      started.resolve();
      await release.promise;
    },
    speak: assert.fail,
  };
  t.mock.method(globalThis, 'fetch', async (url, options) => {
    requests.push({ url, options });
    assert.ok(records.some(r => r.id === 'local' && r.state === 'warming'));
    return Response.json({ choices: [{ finish_reason: 'length' }] });
  });
  const agents = {
    profiles: [
      { id: 'codex', command: 'codex', voice: 'af_bella' },
      local, { ...local, id: 'copy', baseUrl: local.baseUrl + '/' },
      { ...local, id: 'second', models: ['test-2', 'unused'], model: undefined },
      { ...local, id: 'remote', baseUrl: 'https://example.com/v1' },
    ],
    start: assert.fail, recordUserTurn: assert.fail,
    async recordRoom(fact) { records.push(fact); return fact; },
  };
  const session = warmRoom(agents, speech, signal);
  await started.promise;
  const dispose = session.subscribeWarmup(f => seen.push(f));
  release.resolve();
  await session.warmed;
  dispose();
  assert.equal(requests.length, 2);
  assert.deepEqual(requests.map(r => JSON.parse(r.options.body).model), ['test-1', 'test-2']);
  for (const { url, options } of requests) {
    assert.equal(url, local.baseUrl + '/chat/completions');
    assert.equal(options.redirect, 'error');
    const body = JSON.parse(options.body);
    assert.deepEqual(body.messages, [{ role: 'user', content: 'Hi' }]);
    assert.equal(body.max_tokens, 1);
    assert.equal(body.stream, false);
  }
  assert.deepEqual(seen.filter(f => f.state === 'ready').map(f => f.id).sort(), ['Kokoro', 'local', 'second']);
  assert.ok(records.every(f => f.kind === 'warmup' && (f.state === 'warming' || f.elapsedMs >= 0)));
  assert.doesNotMatch(JSON.stringify(records), /test-1|http:|Hi/);
});

test('failed, uncommitted and cancelled probes never masquerade as ready', async t => {
  const records = [];
  const controller = new AbortController();
  const probe = t.mock.method(globalThis, 'fetch', async () => Response.json({ error: 'private' }));
  const agents = { profiles: [local], async recordRoom(f) { records.push(f); return f; } };
  const speech = { engines: [] };
  await warmRoom(agents, speech, controller.signal).warmed;
  assert.deepEqual(records.map(r => r.state), ['warming', 'failed']);
  assert.doesNotMatch(JSON.stringify(records), /private/);
  await warmRoom({ ...agents, recordRoom: async () => { throw Error('no commit'); } }, speech, controller.signal).warmed;
  controller.abort();
  await warmRoom(agents, speech, controller.signal).warmed;
  assert.equal(probe.mock.callCount(), 1);
});

test('an empty room leaves the draft-only Echo lineage alone', async () => {
  const agents = { profiles: [], recordRoom: assert.fail };
  const speech = { engines: ['Kokoro'], warm: assert.fail };
  const session = warmRoom(agents, speech, new AbortController().signal);
  assert.deepEqual(await session.warmed, []);
});
