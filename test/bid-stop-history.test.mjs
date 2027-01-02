import assert from 'node:assert/strict';
import { channel } from 'node:diagnostics_channel';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { setImmediate } from 'node:timers/promises';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { openEchoDraftEngine } from '../dist/echo-draft-engine.js';
import { Project } from '../dist/node-project.js';
import bindings from '../target/desk-echo/index.cjs';
import { openHumanRoom } from './human-room.mjs';

function projectRoot(env) {
  return join(env.XDG_STATE_HOME, 'desk', 'pure-tools', 'projects', 'desk');
}

test('a denied stop reaches Echo after the winning reply without reopening the vote', { timeout: 10000 }, async t => {
  const { agents, env } = await openHumanRoom(t);
  const spawned = Promise.withResolvers();
  const won = Promise.withResolvers();
  const late = Promise.withResolvers();
  const stopped = Promise.withResolvers();
  const marker = 'desk-denied-bid';
  const releases = [], attempts = [];
  const deny = (_pid, signal) => {
    attempts.push(signal);
    throw Object.assign(Error('private host detail'), { code: 'EPERM' });
  };
  t.mock.method(process, 'kill', deny);
  const children = channel('child_process');
  const observe = ({ process: child }) => child.once('spawn', () => {
    if (child.spawnargs.at(-1) !== marker) return;
    releases.push(marker);
    t.mock.method(child, 'kill', signal => deny(child.pid, signal));
    child.once('close', stopped.resolve);
    spawned.resolve();
  });
  children.subscribe(observe);
  t.after(() => children.unsubscribe(observe));

  const ctx = initDefaultContext();
  const engine = openEchoDraftEngine(bindings);
  const runtime = await testRuntime(createDeskApp(ctx, engine, undefined, {
    ...agents,
    async bid(profile, window, signal) {
      if (profile.id === 'codex') {
        await spawned.promise;
        return { pass: false, score: 9, prepared: 'Only this answer.' };
      }
      const result = await agents.bid({ ...profile, args: ['-e', 'process.stdin.resume()', '--', marker] }, window, signal);
      await late.promise;
      return result;
    },
    async recordPrepared(...args) {
      await agents.recordPrepared(...args);
      won.resolve(args);
    },
  }), { ctx, pulseFps: false });
  t.after(async () => { await runtime.teardown(); engine.dispose(); });
  await runtime.resize(100, 24);
  for (const key of 'ihello\r') await runtime.press(key);
  await runtime.pulse(0.01);
  const [turn, speaker, answer] = await won.promise;
  assert.deepEqual([speaker, answer], ['codex', 'Only this answer.']);
  await stopped.promise;
  assert.deepEqual(attempts, ['SIGKILL']);
  await agents.recordUserTurn('next', 'floor', turn, 'replacement');
  late.resolve();
  await setImmediate();
  const state = await agents.project.read();
  const facts = state.activity.flatMap(row => row.room ? [row.room] : []);
  const prepare = facts.find(room => room.fact.kind === 'prepare');
  const decisions = facts.filter(room => room.fact.kind === 'decision');
  assert.deepEqual(decisions.map(room => room.fact.selected), [['codex']]);
  assert.equal(decisions[0].fact.ballots[1].status, 'cancelled');
  const errors = facts.filter(room => room.fact.kind === 'bidStopFailed');
  assert.equal(errors.length, 1, 'the cancelled ballot must retain the denied stop in verified room history');
  assert.equal(errors[0].session, prepare.session);
  assert.equal(errors[0].turn, turn);
  assert.deepEqual(errors[0].fact, {
    kind: 'bidStopFailed', id: 'local', code: 'EPERM', preparationEpoch: prepare.fact.epoch, human: prepare.fact.human,
  });
  await assert.rejects(agents.recordRoom({ ...errors[0].fact, id: speaker }, turn), /settled seat/iu);
  await runtime.settle();
  assert.ok(runtime.model.ledger.some(line => line.tone === 'warning' && /local.*EPERM/u.test(line.text)));
  assert.doesNotMatch(JSON.stringify(state), /private host detail/u);
  assert.deepEqual(await new Project(projectRoot(env)).read(), state);
  assert.deepEqual(releases, [marker], 'cold replay must not execute the bidder');
});

async function preparedRoom(t) {
  const { agents, env } = await openHumanRoom(t);
  const post = { submissionId: 'first', agent: 'floor', text: 'hello', mentions: [] };
  const turn = await agents.recordUserTurn(post.text, post.agent, undefined, post.submissionId);
  const human = await agents.verifyHumanPost(post, turn);
  const preparation = { kind: 'prepare', ids: ['local', 'codex'], epoch: 4, threshold: 7, penalties: [0, 0], deadlineMs: 30000, human };
  await agents.recordRoom(preparation, turn);
  const fact = { kind: 'bidStopFailed', id: 'local', code: 'EACCES', preparationEpoch: preparation.epoch, human };
  return { agents, turn, fact, root: projectRoot(env) };
}

for (const status of ['cancelled', 'timeout']) {
  test('an early denied stop rules out a ready ballot but allows ' + status, async t => {
    const { agents, turn, fact } = await preparedRoom(t);
    await agents.recordRoom(fact, turn);
    const { human, preparationEpoch } = fact;
    const ready = id => ({ id, status: 'bid', score: 9, penalty: 0 });
    const award = id => ({ selected: [id], reason: 'bid', prepared: { id, epoch: preparationEpoch, text: 'Reply.' } });
    const base = { kind: 'decision', human, preparationEpoch, threshold: 7, elapsedMs: 30000 };
    const conflict = { ...base, ...award('local'), ballots: [ready('local'), { id: 'codex', status: 'cancelled' }] };
    await assert.rejects(agents.recordRoom(conflict, turn), /settled seat/iu);
    const allowed = status === 'cancelled'
      ? { ...base, ...award('codex'), ballots: [{ id: 'local', status }, ready('codex')] }
      : { ...base, selected: [], reason: 'silence', ballots: [{ id: 'local', status }, { id: 'codex', status: 'pass' }] };
    await agents.recordRoom(allowed, turn);
    await agents.verifyRoomRelease(allowed, turn);
  });
}

test('stop evidence rejects stale or foreign bindings, raw diagnostics and duplicate seats', async t => {
  const { agents, turn, fact } = await preparedRoom(t);
  const { recordRoom, project } = agents;
  const before = await project.read();
  await assert.rejects(recordRoom({ ...fact, preparationEpoch: 3 }, turn), /bid stop/iu);
  await assert.rejects(recordRoom({ ...fact, id: 'other' }, turn), /bid stop/iu);
  await assert.rejects(recordRoom({ ...fact, human: { ...fact.human, commitId: 'other' } }, turn), /bid stop/iu);
  await assert.rejects(recordRoom({ ...fact, human: { ...fact.human, submissionId: 'other' } }, turn), /bid stop/iu);
  await assert.rejects(recordRoom(fact, 'other'), /bid stop/iu);
  await assert.rejects(recordRoom({ ...fact, code: 'private detail' }, turn), /bid stop/iu);
  await assert.rejects(recordRoom({ ...fact, detail: 'private detail' }, turn), /bid stop/iu);
  const room = { fact, turn, session: 'foreign', recordedAtMs: 1 };
  const change = { action: 'activity', name: 'floor', detail: '', room };
  await assert.rejects(project.change('desk', change, room.session), /bid stop/iu);
  const { session } = before.activity.at(-1).room;
  const local = { ...change, room: { ...room, session } };
  await assert.rejects(project.change('human:local', local, session), /bid stop/iu);
  await assert.rejects(project.change('desk', local, 'foreign'), /bid stop/iu);
  assert.deepEqual(await project.read(), before);
  await recordRoom({ kind: 'cancel', human: fact.human }, turn);
  await recordRoom(fact, turn);
  const after = await project.read();
  await assert.rejects(recordRoom(fact, turn), /duplicate bid stop/iu);
  await assert.rejects(recordRoom({ ...fact, code: 'signal failed' }, turn), /bid stop/iu);
  assert.deepEqual(await project.read(), after);
});

test('cold replay reapplies the versioned stop guard before trusting a receipt', async t => {
  const { agents, turn, fact, root } = await preparedRoom(t);
  await agents.recordRoom(fact, turn);
  const state = await agents.project.read();
  const path = join(root, String(state.ticks.length), 'tick.json');
  const entry = JSON.parse(await readFile(path, 'utf8'));
  assert.equal(entry.admission, 'desk.bid-stop.v1');
  await writeFile(path, JSON.stringify({ ...entry, admission: '' }));
  await assert.rejects(new Project(root).read(), /bid stop/iu);
  entry.event.change.room.fact.preparationEpoch++;
  await writeFile(path, JSON.stringify(entry));
  await assert.rejects(new Project(root).read(), /bid stop/iu);
});
