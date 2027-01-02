import assert from 'node:assert/strict';
import test from 'node:test';
import { GroupChatRoom, VirtualScheduler, normalizeHumanInput } from '../dist/group-chat.js';
import { parseAgentProfiles } from '../dist/node-agents.js';
import * as dictation from '../dist/dictation.js';

const ids = ['codex', 'grok', 'local'];
const human = text => ({ sender: { id: 'earthling', isHuman: true }, text });

test('room addresses use the current roster and preserve ordinary prose', () => {
  const route = text => normalizeHumanInput(text, ids, 'codex');
  assert.deepEqual(route('@both check'), { mentions: ['codex', 'grok'], prompt: 'check' });
  assert.deepEqual(route('both of you check'), { mentions: ['codex', 'grok'], prompt: 'check' });
  assert.deepEqual(route('Grok what do you think?'), { mentions: ['grok'], prompt: 'what do you think?' });
  assert.deepEqual(route('Hey Grok and Local can you check?').mentions, ['grok', 'local']);
  assert.deepEqual(route('Everyone, weigh in').mentions, ids);
  assert.deepEqual(route('Okay, Codex, Grok said hello.'), { mentions: ['codex'], prompt: 'Grok said hello.' });
  assert.deepEqual(route('can the other agents weigh in?').mentions, ['grok', 'local']);
  assert.deepEqual(route('Come on Grok, come on local, say something').mentions, ['grok', 'local']);
  assert.deepEqual(route('@grok, @local: compare notes'), { mentions: ['grok', 'local'], prompt: 'compare notes' });
  for (const prose of ['local files are slow', 'Grok said hello', 'both tests failed', 'how is Grok doing?', 'Grok-like']) {
    assert.deepEqual(route(prose), { mentions: [], prompt: prose });
  }
});

test('spoken aliases target active agents only and cannot hijack another profile', () => {
  const profiles = parseAgentProfiles({ agents: ids.map(id => ({ id, command: 'demo',
    ...(id === 'grok' ? { pronunciationAliases: ['Grow K'] } : {}) })) });
  assert.deepEqual(profiles[1].pronunciationAliases, ['Grow K']);
  const spoken = text => dictation.resolveSpokenAddress(text, profiles);
  assert.equal(spoken('Groc, what do you have to say about all this?'), 'grok, what do you have to say about all this?');
  assert.equal(spoken('Grow K can you check?'), 'grok can you check?');
  assert.equal(spoken('Tell me how to spell Groc.'), 'Tell me how to spell Groc.');
  assert.equal(dictation.resolveSpokenAddress('Groc, why?', profiles.slice(0, 1)), 'Groc, why?');
  assert.throws(() => parseAgentProfiles({ agents: [
    { id: 'codex', command: 'x', pronunciationAliases: ['Grok'] }, { id: 'grok', command: 'y' },
  ] }), /alias/i);
});

function roomFor(bid, generate, commit) {
  const scheduler = new VirtualScheduler();
  const called = [], events = [];
  const room = new GroupChatRoom({
    scheduler,
    agents: () => ids.map(id => ({ id, bid: () => bid(id),
      async generate() { called.push(id); return generate(id); } })),
    callbacks: { onDecision(decision) { events.push(decision); return commit?.(decision); } },
  });
  return { room, called, events, scheduler };
}

test('deadlines rotate among pending profiles, never relabel a timeout as a pass', async () => {
  const { room, scheduler, called, events } = roomFor(
    id => id === 'local' ? { pass: true, score: 0 } : new Promise(() => {}),
    () => ({ declined: true, text: '' }),
  );
  for (let i = 0; i < 3; i++) {
    room.onMessage(human('hi'));
    await scheduler.advance(1000);
  }
  assert.deepEqual(called, ['codex', 'grok', 'codex']);
  assert.deepEqual(events[0].ballots.map(b => b.status), ['timeout', 'timeout', 'pass']);
  assert.equal(events[1].reason, 'fallback');
});

test('a human request for multiple replies survives a bot yielding the floor', async () => {
  const { room, scheduler, called } = roomFor(() => ({ pass: true, score: 0 }), () => ({ text: 'Answer.\n@earthling' }));
  room.onMessage(human('@all explain this'));
  await scheduler.advance(1500);
  assert.deepEqual(called, ids);
  assert.equal(room.isBusy, false);
});

test('a round records bids and explains why nobody won', async () => {
  const { room, scheduler, events, called } = roomFor(id => {
    if (id === 'grok') throw Error('private provider detail');
    return { score: 4, pass: id === 'local' };
  });
  room.onMessage(human('hello'));
  await scheduler.advance(10);
  assert.deepEqual(called, []);
  assert.deepEqual(events[0].ballots.map(b => b.status), ['bid', 'error', 'pass']);
  assert.equal(events[0].threshold, 7);
  assert.equal(events[0].reason, 'silence');
  assert.doesNotMatch(JSON.stringify(events), /private provider detail/);
});

test('generation waits for a committed decision and stale awards are discarded', async () => {
  const barrier = Promise.withResolvers();
  const { room, scheduler, called } = roomFor(() => ({ score: 8, pass: false }), () => ({ text: 'done' }), () => barrier.promise);
  room.onMessage(human('@local test'));
  await scheduler.advance(10);
  assert.deepEqual(called, []);
  room.stop();
  barrier.resolve();
  await scheduler.advance(10);
  assert.deepEqual(called, []);
});

test('overlapping sessions append to one Echo lineage and replay without a provider or a new receipt', async t => {
  const { mkdtemp, readFile, rm, writeFile } = await import('node:fs/promises');
  const { tmpdir } = await import('node:os');
  const { join } = await import('node:path');
  const { openAgents } = await import('../dist/node-agents.js');
  const dir = await mkdtemp(join(tmpdir(), 'desk-ledger-'));
  const env = {
    XDG_STATE_HOME: dir, DESK_AGENTS_CONFIG: join(dir, 'agents.json'), DESK_PROJECT: 'desk',
    DESK_PURE_TOOLCHAIN: join(dir, 'missing'), DESK_CHAT_LOG: join(dir, 'chat.jsonl'),
  };
  const old = { ...process.env };
  t.after(async () => {
    for (const key of Object.keys(env)) {
      if (old[key] === undefined) delete process.env[key];
      else process.env[key] = old[key];
    }
    await rm(dir, { recursive: true, force: true });
  });
  Object.assign(process.env, env);
  await writeFile(env.DESK_AGENTS_CONFIG, JSON.stringify({
    agents: [{ id: 'grok', command: process.execPath, args: ['-e', 'console.log("Hello from the test room.")'] }],
  }));
  const ticks = [];
  const capture = tick => ticks.push(tick.commitId);
  const a = await openAgents(undefined, capture);
  const b = await openAgents(undefined, capture);
  const post = { submissionId: 'ask', text: 'what do you think?', agent: 'grok', mentions: ['grok'] };
  const turn = await a.recordUserTurn(post.text, post.agent, undefined, post.submissionId, post.mentions);
  const human = await a.verifyHumanPost(post, turn);
  const award = { kind: 'decision', reason: 'direct', selected: ['grok'], ballots: [], threshold: 7, human };
  await Promise.all([a.recordRoom({ kind: 'roster', ids: ['grok'] }), b.recordRoom({ kind: 'interrupted', id: 'grok' })]);
  assert.deepEqual(await a.recordRoom(award, turn), award);
  const result = await new Promise(resolve => a.start(a.profiles[0], 'what do you think?', event => {
    if (event.type === 'agent.ended') resolve(event);
  }, turn, true));
  assert.equal(result.error, undefined);
  await a.recordRoom({ kind: 'reply', id: 'grok' }, turn);
  const before = await a.project.read();
  const reopened = await openAgents(undefined, capture);
  const state = await reopened.project.read();
  assert.deepEqual(state, before);
  assert.deepEqual(ticks, state.ticks.map(t => t.commitId));
  assert.equal(ticks.length, new Set(ticks).size);
  const facts = state.activity.map(row => row.room).filter(Boolean);
  assert.notEqual(facts.find(r => r.fact.kind === 'roster').session, facts.find(r => r.fact.kind === 'interrupted').session);
  assert.ok(facts.every(r => Number.isSafeInteger(r.recordedAtMs)));
  assert.deepEqual(facts.filter(r => r.turn === turn).map(r => r.fact.kind), ['human', 'decision', 'reply']);
  assert.ok(state.activity.some(row => row.text.includes('Invoked')));
  assert.ok(!state.activity.some(row => row.text.includes('Joined ')));
  const chat = (await readFile(env.DESK_CHAT_LOG, 'utf8')).trim().split('\n').map(JSON.parse);
  assert.deepEqual(chat.map(row => [row.turn, row.role]), [[turn, 'user'], [turn, 'assistant']]);
});

test('cold replay reads unversioned floor history but refuses a versioned award without its human basis', async t => {
  const { mkdir, mkdtemp, rm, writeFile } = await import('node:fs/promises');
  const { tmpdir } = await import('node:os');
  const { join } = await import('node:path');
  const { Project } = await import('../dist/node-project.js');
  const { openEchoDraftEngine } = await import('../dist/echo-draft-engine.js');
  const { default: bindings } = await import('../target/desk-echo/index.cjs');
  const dir = await mkdtemp(join(tmpdir(), 'desk-replay-'));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const fact = { kind: 'decision', reason: 'direct', selected: ['codex'], ballots: [], threshold: 7 };
  const room = { session: 'legacy', turn: 'old', recordedAtMs: 1, fact };
  const change = { action: 'activity', name: 'floor', detail: 'direct', room };
  const event = { project: 'desk', previous: '', actor: 'desk', invocation: 'legacy', change };
  for (const admission of ['', 'desk.human-post.v1']) {
    const root = join(dir, admission || 'legacy');
    await mkdir(join(root, '1'), { recursive: true });
    let tick, basis;
    const engine = openEchoDraftEngine(bindings, 'normal', artifact => { tick = artifact; });
    try {
      engine.subscribeToDraft(reading => { basis = reading.basis; });
      engine.dispatch({ type: 'draft.replace', basis, text: JSON.stringify({ event, admission }) });
    } finally {
      engine.dispose();
    }
    assert.equal(tick.posture, 'committed');
    await writeFile(join(root, '1', 'tick.json'), JSON.stringify({ event, admission, tick }));
    const project = new Project(root);
    if (admission) {
      await assert.rejects(project.read(), /human submission/iu);
    } else {
      assert.deepEqual((await project.read()).activity[0].room, room);
      await assert.rejects(project.change('desk', change, 'legacy'), /human submission/iu);
    }
  }
});

test('aborting queued speech does not report a playback failure, genuine errors do', async () => {
  const { SentenceQueue } = await import('../dist/agent-reply.js');
  for (const interrupt of [false, true]) {
    const owner = new AbortController();
    const queue = new SentenceQueue(1, owner.signal, async () => {
      if (interrupt) owner.abort();
      throw new Error('player exited');
    });
    queue.append('Hello.');
    const finished = queue.finish('Hello.');
    if (interrupt) await finished;
    else await assert.rejects(finished, /Speech playback failed/);
  }
});

test('a pass then a yield on a joint invitation does not restart bidding', async () => {
  const { room, scheduler, called, events } = roomFor(() => ({ pass: false, score: 10 }),
    id => id === 'grok' ? { declined: true, text: '' } : { text: 'Hello.\n@earthling' });
  room.onMessage(human('Grok and Local, discuss this.'));
  await scheduler.advance(1600);
  assert.deepEqual(called, ['grok', 'local']);
  assert.deepEqual(events.map(d => d.reason), ['direct', 'direct', 'yield']);
});

test('prepared floor races eligible replies, never regenerates or awards a timeout', async () => {
  const scheduler = new VirtualScheduler();
  let ready;
  const posts = [], awards = [], starts = [];
  const room = new GroupChatRoom({
    scheduler,
    agents: () => ids.map(id => ({
      id,
      async bid(_, signal) {
        starts.push([id, signal]);
        if (id === 'codex') return { pass: false, score: 5, prepared: 'Below threshold.' };
        return new Promise(resolve => { if (id === 'grok') ready = resolve; });
      },
      async generate() { throw Error('no second invocation'); },
    })),
    callbacks: {
      async onPrepare(poll) { return poll; },
      async onDecision(decision) { awards.push(decision); return decision; },
      onPostMessage(id, text) { posts.push([id, text]); },
    },
  });
  room.onMessage(human('hello'));
  await scheduler.advance(1500);
  assert.equal(awards.length, 0);
  assert.equal(starts.length, 3);
  ready({ pass: false, score: 9, prepared: 'Ready now.' });
  await scheduler.advance(1);
  assert.deepEqual(posts, [['grok', 'Ready now.']]);
  assert.deepEqual(awards[0].ballots.map(b => b.status), ['bid', 'bid', 'cancelled']);
  assert.ok(starts[2][1].aborted);
  room.onMessage(human('again'));
  await scheduler.advance(31000);
  assert.equal(awards.at(-1).reason, 'silence');
  assert.equal(posts.length, 1);
});

test('missing preparation authority prevents every model launch', async () => {
  const scheduler = new VirtualScheduler();
  const calls = [];
  const room = new GroupChatRoom({
    scheduler,
    agents: () => [{ id: 'codex', async bid() { calls.push('bid'); return { pass: true, score: 0 }; } }],
    callbacks: { async onPrepare() { throw Error('storage unavailable'); } },
  });
  room.onMessage(human('hello'));
  await scheduler.advance(10);
  assert.deepEqual(calls, []);
  assert.equal(room.isBusy, false);
});

test('follow-ups prepare during playback but wait for release and respect cancellation', async () => {
  for (const cancel of [true, false]) {
    const scheduler = new VirtualScheduler();
    const starts = [], posts = [];
    const room = new GroupChatRoom({
      scheduler,
      agents: () => [{ id: 'grok', async bid() {
        starts.push('prepared');
        return { score: 10, pass: false, prepared: 'Another point.' };
      } }],
      callbacks: {
        async onPrepare(intent) { return intent; },
        async onDecision(decision) { return decision; },
        onPostMessage(id) { posts.push(id); },
      },
    });
    room.setBotDebounceHold(true);
    room.onMessage({ sender: { id: 'codex', isHuman: false }, text: 'First point.' });
    await scheduler.advance(1);
    assert.deepEqual(starts, ['prepared']);
    assert.deepEqual(posts, []);
    if (cancel) room.stop();
    room.setBotDebounceHold(false);
    await scheduler.advance(1);
    assert.deepEqual(posts, cancel ? [] : ['grok']);
  }
});

test('Echo admission rejects wrong seat, duplicate close, stale award and missing answer', async () => {
  const { admitPreparedFloor } = await import('../dist/room-ledger.js');
  const wrap = fact => ({ session: 'desk', recordedAtMs: 1, turn: 't', fact });
  const prepare = wrap({ kind: 'prepare', ids: ['local'], epoch: 3, deadlineMs: 30000, threshold: 7, penalties: [0] });
  const decision = { kind: 'decision', reason: 'bid', preparationEpoch: 3, elapsedMs: 250,
    threshold: 7, ballots: [{ id: 'local', status: 'bid', score: 8, penalty: 0 }],
    selected: ['local'], prepared: { id: 'local', epoch: 3, text: 'Hello.' } };
  const history = [{ room: prepare }];
  admitPreparedFloor([], prepare);
  admitPreparedFloor(history, wrap(decision));
  assert.throws(() => admitPreparedFloor(history, wrap({ ...decision, selected: ['grok'] })));
  assert.throws(() => admitPreparedFloor(history, wrap({ ...decision, prepared: undefined })));
  for (const room of [wrap(decision), wrap({ kind: 'cancel' })]) {
    assert.throws(() => admitPreparedFloor([...history, { room }], wrap(decision)));
  }
});
