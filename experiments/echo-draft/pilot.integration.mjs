import assert from 'node:assert/strict';
import { mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { openHumanRoom } from '../../test/human-room.mjs';
import { deskWindowMain } from '../../scripts/desk-cli.mjs';
import { DeskEchoTickSchema } from '../../dist/generated/cli/cli.zod.js';
import { setImmediate } from 'node:timers/promises';
import { createRequire } from 'node:module';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../../dist/desk-app.js';
import { openInspection } from '../../dist/draft-inspection.js';
import { openEchoDraftEngine } from '../../dist/echo-draft-engine.js';

const directory = new URL('../../target/desk-echo/', import.meta.url);
const bindings = createRequire(directory)('./index.cjs');

test('the pilot Wasm binary excludes trusted control exports', () => {
  const binary = readFileSync(new URL('desk_echo_draft_bg.wasm', directory));
  const exports = WebAssembly.Module.exports(new WebAssembly.Module(binary)).map(({ name }) => name);
  assert.deepEqual(Object.keys(bindings), ['PilotDraft']);
  assert.ok(exports.includes('pilotdraft_replace'));
  assert.ok(exports.includes('pilotdraft_openInspection'));
  assert.ok(exports.includes('pilotinspection_inspect'));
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
    assert.match(runtime.frame.getRow(21).map(({ char }) => char).join(''), /^:: D/u);
    await runtime.press('\x1b');
    await runtime.press('i');
    await runtime.pulse(0.25);
    assert.match(runtime.frame.getRow(21).map(({ char }) => char).join(''), /^:: D/u);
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

for (const edits of [1, 255]) {
  test(`over-budget replacement preserves the verified draft after ${edits} edits`, t => {
    const ticks = [];
    const engine = openEchoDraftEngine(bindings, 'normal', tick => ticks.push(tick), true);
    let draft;
    const subscription = engine.subscribeToDraft(value => { draft = value; });
    t.after(() => { subscription.dispose(); engine.dispose(); });
    for (let n = 1; n <= edits; n++) {
      engine.dispatch({ type: 'draft.replace', basis: draft.basis, text: String(n) });
    }
    const before = draft;
    const text = 'x'.repeat(256 * 1024 + 1);
    engine.dispatch({ type: 'draft.replace', basis: before.basis, text });
    assert.equal(draft.basis, before.basis);
    assert.equal(draft.text, before.text);
    assert.equal(draft.commitId, ticks.at(-1).commitId);
    assert.equal(engine.dispatch({ type: 'prompt.submit', text }), undefined);
    assert.equal(ticks.length, edits);
    engine.dispatch({ type: 'draft.replace', basis: before.basis, text: 'next' });
    assert.equal(draft.text, 'next');
    assert.equal(ticks.length, edits + 1);
    assert.equal(draft.commitId, ticks.at(-1).commitId);
  });
}

test('a bounded asynchronous subscriber restores the committed Wasm head without proposing again', async (t) => {
  for (const fault of ['overflow', 'publication failure']) {
    await t.test(fault, async () => {
      let pilot;
      let proposals = 0;
      let recoveryReads = 0;
      let pending;
      let stale = false;
      let scheduled;
      let live;
      const commits = [];
      const exports = {
        PilotDraft: class extends bindings.PilotDraft {
          constructor() {
            super();
            pilot = this;
          }

          replace(basis, text) {
            proposals += 1;
            return super.replace(basis, text);
          }
        },
      };
      const core = openEchoDraftEngine(exports, 'normal', (artifact) => commits.push(artifact));
      const projections = [];
      const subscription = core.subscribeToDraft((reading) => {
        live = reading;
        if (reading.revision === 0n) {
          projections.push(reading);
          return;
        }
        if (pending !== undefined || (fault === 'publication failure' && reading.revision === 1n)) {
          stale = true;
          pending = undefined;
        } else if (!stale) {
          pending = reading;
        }
        scheduled ??= setImmediate().then(() => {
          scheduled = undefined;
          if (!stale) {
            projections.push(pending);
          } else {
            recoveryReads += 1;
            const head = pilot.read();
            try {
              projections.push({ text: head.text, revision: head.revision, commitId: head.commitId });
            } finally {
              head.free();
            }
          }
          stale = false;
          pending = undefined;
        });
      });

      try {
        core.dispatch({ type: 'draft.replace', basis: live.basis, text: 'A' });
        if (fault === 'overflow') core.dispatch({ type: 'draft.replace', basis: live.basis, text: 'B' });
        assert.equal(stale, true);
        assert.equal(projections.length, 1);
        const before = { proposals, ticks: commits.length, revision: live.revision, commitId: live.commitId };
        await scheduled;
        assert.equal(recoveryReads, 1);
        assert.equal(projections.at(-1).text, fault === 'overflow' ? 'B' : 'A');
        assert.equal(projections.at(-1).revision, before.revision);
        assert.equal(projections.at(-1).commitId, before.commitId);
        assert.equal(proposals, before.proposals);
        assert.equal(commits.length, before.ticks);
        core.dispatch({ type: 'draft.replace', basis: live.basis, text: 'C' });
        await scheduled;
        assert.equal(projections.at(-1).text, 'C');
        assert.equal(projections.at(-1).revision, before.revision + 1n);
        assert.equal(recoveryReads, 1);
      } finally {
        subscription.dispose();
        core.dispose();
      }
    });
  }
});

test('the Desk Wasm pilot retains A’s tick identity but has no historical text read port', () => {
  const draft = new bindings.PilotDraft();
  try {
    const initial = draft.read();
    const a = draft.replace(initial.basis, 'A');
    initial.free();
    const first = draft.tickArtifact(0);
    const b = draft.replace(a.basis, 'B');
    a.free();
    try {
      assert.equal(draft.tickArtifact(0).commitId, first.commitId);
      assert.notEqual(first.commitId, b.commitId);
      assert.equal(first.worldlineTickAfter, '1');
      assert.ok(!Object.hasOwn(first, 'text'));
      assert.equal(typeof draft.readAt, 'undefined');
      assert.equal(typeof draft.observe, 'undefined');
      const head = draft.read();
      try {
        assert.equal(head.text, 'B');
        assert.equal(head.commitId, b.commitId);
      } finally {
        head.free();
      }
    } finally {
      b.free();
    }
  } finally {
    draft.free();
  }
});

test('the submission rule binds clearing to the observed active draft', t => {
  const pilot = new bindings.PilotDraft();
  const first = pilot.read();
  const active = pilot.replace(first.basis, '@ada hello');
  t.after(() => { first.free(); active.free(); pilot.free(); });
  const before = pilot.tickArtifact(0);
  for (const [text, clear, prefix] of [
    ['forged', true, undefined], ['hello', true, undefined], ['hello', true, '@amy '],
    ['ello', true, '@ada h'], ['hello', false, '@ada '], ['  ', true, undefined],
  ]) {
    const refused = pilot.submitPrompt(active.basis, text, clear, prefix);
    try { assert.equal(refused, undefined); } finally { refused?.free(); }
    assert.equal(pilot.tickArtifact(1), undefined);
    const current = pilot.read();
    try {
      assert.equal(current.basis, active.basis);
      assert.equal(current.commitId, before.commitId);
      assert.equal(current.text, '@ada hello');
    } finally { current.free(); }
  }
  const sent = pilot.submitPrompt(active.basis, 'hello', true, '@ada ');
  t.after(() => sent.free());
  assert.equal(sent.text, '');
  assert.equal(sent.submission, 'hello');
  const tick = pilot.tickArtifact(1);
  assert.equal(tick.commitId, sent.commitId);
  assert.equal(tick.basisDigestBefore, before.basisDigestAfter);
  assert.equal(tick.worldlineTickAfter, '2');
  assert.equal(pilot.tickArtifact(2), undefined);
  assert.throws(() => pilot.submitPrompt(active.basis, 'hello', true, '@ada '), /stale/u);
});

test('Echo commits prompt content, clears an active draft and preserves queued input', t => {
  const ticks = [];
  const engine = openEchoDraftEngine(bindings, 'normal', tick => ticks.push(tick));
  t.after(() => engine.dispose());
  let draft;
  engine.subscribeToDraft(value => { draft = value; });
  const stale = draft.basis;
  const text = 'Café 🌱\nline 2';
  engine.dispatch({ type: 'draft.replace', text, basis: stale });
  assert.equal(engine.dispatch({ type: 'prompt.submit', text: ' \t\n' }), undefined);
  assert.throws(() => engine.dispatch({ type: 'prompt.submit', text, basis: stale }), /stale/u);
  assert.equal(ticks.length, 1);
  const submitted = engine.dispatch({ type: 'prompt.submit', text });
  assert.equal(ticks.length, 2);
  assert.equal(draft.text, '');
  assert.equal(ticks[1].worldlineTickAfter, '2');
  assert.equal(ticks[1].basisDigestBefore, ticks[0].basisDigestAfter);
  assert.ok(ticks[1].insertedBytes >= Buffer.byteLength(text));
  assert.deepEqual(submitted, { type: 'prompt.submitted', text, basis: draft.basis, commitId: ticks[1].commitId });
  assert.equal(draft.commitId, submitted.commitId);
  const retained = '\0prompt.submit:1:2:hi\nnew';
  for (let i = 0; i < 20; i++) {
    const next = retained + i;
    engine.dispatch({ type: 'draft.replace', text: next, basis: draft.basis });
    const queued = engine.dispatch({ type: 'prompt.submit', text, basis: draft.basis });
    assert.equal(draft.text, next);
    assert.equal(queued.basis, draft.basis);
    assert.equal(queued.commitId, ticks.at(-1).commitId);
    assert.equal(ticks.at(-1).basisDigestBefore, ticks.at(-2).basisDigestAfter);
    assert.equal(ticks.at(-1).worldlineTickAfter, String(4 + i * 2));
  }
  const duplicate = draft.text;
  engine.dispatch({ type: 'prompt.submit', text: duplicate, clearDraft: false, basis: draft.basis });
  assert.equal(draft.text, duplicate);
  assert.equal(ticks.length, 43);
});

for (const suffix of ['rselves', '\u017felves', '\u212Aids', '_all']) {
  test('the pair address cannot split a longer word before ' + suffix, t => {
    const pilot = new bindings.PilotDraft();
    const first = pilot.read();
    const active = pilot.replace(first.basis, 'both of you' + suffix);
    t.after(() => { first.free(); active.free(); pilot.free(); });
    assert.equal(pilot.submitPrompt(active.basis, suffix, true, 'both of you'), undefined);
    assert.equal(pilot.tickArtifact(1), undefined);
  });
}

test('equal-length edits and queued prompts commit distinct reachable content', () => {
  function submit(text, type = 'prompt.submit') {
    const ticks = [];
    const engine = openEchoDraftEngine(bindings, 'normal', tick => ticks.push(tick));
    let draft;
    const subscription = engine.subscribeToDraft(value => { draft = value; });
    try {
      engine.dispatch({ type, text, ...(type === 'draft.replace' ? { basis: draft.basis } : {}) });
      assert.equal(ticks.length, 1);
      return ticks[0].stateRootAfter;
    } finally {
      subscription.dispose();
      engine.dispose();
    }
  }
  assert.notEqual(submit('one'), submit('two'));
  assert.notEqual(submit('one', 'draft.replace'), submit('two', 'draft.replace'));
  assert.notEqual(submit('one', 'draft.replace'), submit('one'));
});

test('Desk sends normalized input with one correlated prompt tick in Parley history', { timeout: 10000 }, async t => {
  const cwd = process.cwd();
  const dir = mkdtempSync(join(tmpdir(), 'desk-submit-'));
  const history = join(dir, 'history');
  t.after(() => {
    process.chdir(cwd);
    rmSync(dir, { recursive: true, force: true });
  });
  process.chdir(dir);
  const input = '@ada hello';
  let submitted;
  const status = await deskWindowMain(history, async emit => {
    const engine = openEchoDraftEngine(bindings, 'normal', emit, true);
    const ctx = initDefaultContext();
    const { agents } = await openHumanRoom(t, ['ada']);
    const started = Promise.withResolvers();
    const app = createDeskApp(ctx, engine, undefined, {
      ...agents,
      start(profile, prompt, _emit, turn) {
        started.resolve({ id: profile.id, prompt, turn });
        return { turnId: turn, dispose() {} };
      },
    });
    const runtime = await testRuntime(app, { ctx, pulseFps: false });
    try {
      for (const key of ['i', ...input, '\r']) await runtime.press(key);
      await runtime.pulse(0.1);
      const invocation = await started.promise;
      await runtime.settle();
      const posts = (await agents.project.read()).activity.filter(row => row.room?.fact.kind === 'human');
      assert.equal(posts.length, 1);
      assert.deepEqual(invocation, { id: 'ada', prompt: 'hello', turn: posts[0].room.turn });
      submitted = runtime.messages.find(message => message.type === 'prompt.submitted');
      assert.equal(runtime.model.text, '');
      assert.equal(runtime.model.basis, submitted.basis);
    } finally {
      await runtime.teardown();
      engine.dispose();
    }
  });
  assert.equal(status, 0);
  assert.equal(submitted.text, 'hello');
  const records = readdirSync(history).flatMap(file => readFileSync(join(history, file), 'utf8').trim().split('\n').map(JSON.parse));
  const ticks = records.filter(record => record._schema?.id === 'desk.echo.tick');
  assert.equal(ticks.length, input.length + 1);
  const last = DeskEchoTickSchema.parse(ticks.at(-1));
  assert.equal(last.commitId, submitted.commitId);
  assert.equal(last.worldlineTickAfter, String(input.length + 1));
  assert.equal(last.basisDigestBefore, ticks.at(-2).basisDigestAfter);
  assert.ok(!JSON.stringify(ticks).includes('hello'));
});

for (const [text, expected] of [
  ['both of you, please check', 'please check'],
  ['both of you—please check', '—please check'],
  ['BOTH OF YOU…please check', '…please check'],
]) {
  test('active pair address keeps its routed suffix · ' + text, t => {
    const ticks = [];
    const engine = openEchoDraftEngine(bindings, 'normal', tick => ticks.push(tick));
    let receipt;
    const app = createDeskApp(initDefaultContext(), {
      ...engine,
      dispatch(command) {
        const result = engine.dispatch(command);
        if (command.type === 'prompt.submit') receipt = result;
        return result;
      },
    }, undefined, {
      profiles: ['ada', 'ben'].map(id => ({ id, command: id, args: [], input: 'stdin' })),
      start() { assert.fail('provider release outside the prompt test'); },
    });
    const [initial, commands] = app.init();
    const pending = [];
    const emit = event => pending.push(event);
    const subscription = commands[0](emit);
    t.after(() => { subscription.dispose(); engine.dispose(); });
    let model = initial;
    pending.push({ type: 'terminal.paste', text });
    while (pending.length) {
      const [next, effects] = app.update(pending.shift(), model);
      model = next;
      for (const effect of effects) {
        const event = effect(emit);
        if (event?.type) emit(event);
      }
    }
    assert.equal(model.text, text);
    // Enter commits the prompt synchronously. Stop before releasing room effects.
    const [after] = app.update({ type: 'key', key: 'enter', ctrl: false, alt: false, shift: false }, model);
    assert.equal(ticks.length, 2);
    assert.equal(after.editorLayer, undefined);
    assert.equal(ticks[1].basisDigestBefore, ticks[0].basisDigestAfter);
    assert.equal(receipt?.text, expected);
    assert.equal(receipt?.commitId, ticks[1].commitId);
    assert.equal(pending.at(-1)?.text, '');
  });
}

for (const route of ['editor', 'room', 'tool']) {
  test('a refused Echo prompt keeps the editor and active work intact · ' + route, async t => {
    const ticks = [];
    const engine = openEchoDraftEngine(bindings, 'normal', tick => ticks.push(tick));
    const calls = [];
    const agents = route === 'editor' ? undefined : {
      profiles: [{ id: 'ada', command: 'ada', args: [], input: 'stdin' }],
      async recordUserTurn() { calls.push('record'); },
      start() { calls.push('start'); return { dispose() {} }; },
    };
    const app = createDeskApp(initDefaultContext(), engine, undefined, agents);
    const [initial, commands] = app.init();
    const pending = [];
    const emit = event => pending.push(event);
    const subscription = commands[0](emit);
    t.after(() => { subscription.dispose(); engine.dispose(); });
    const prefix = route === 'tool' ? '/tool use ' : '';
    const text = prefix.padEnd(256 * 1024, 'x');
    let model = initial;
    function apply(message) {
      const [next, effects] = app.update(message, model);
      model = next;
      for (const effect of effects) {
        const event = effect(emit);
        if (event?.type) emit(event);
      }
    }
    apply({ type: 'terminal.paste', text });
    while (pending.length) apply(pending.shift());
    assert.equal(ticks.length, 1);
    const layer = model.editorLayer;
    const basis = model.basis;
    assert.ok(layer);
    const active = { id: 'ada', output: '', running: true };
    model = { ...model, agentRun: active };
    apply({ type: 'key', key: 'enter', ctrl: false, alt: false, shift: false });
    await setImmediate();
    while (pending.length) apply(pending.shift());
    assert.equal(ticks.length, 1);
    assert.equal(model.text, text);
    assert.equal(model.editorLayer, layer);
    assert.equal(model.basis, basis);
    assert.equal(model.focus.active, 'main');
    assert.equal(model.agentRun.running, true);
    assert.equal(model.reviewDraft, true);
    assert.ok(model.notifications.items.some(item => item.title === 'Prompt not sent'));
    assert.deepEqual(calls, []);
  });
}

test('an uncertain Echo receipt never invites an automatic retry or launches a provider', async t => {
  const ticks = [];
  const engine = openEchoDraftEngine(bindings, 'normal', tick => {
    ticks.push(tick);
    if (ticks.length === 2) throw Error('receipt unavailable');
  });
  const dispatch = engine.dispatch;
  const attempts = [];
  engine.dispatch = command => { attempts.push(command.type); return dispatch(command); };
  let paste;
  const ctx = initDefaultContext();
  const calls = [];
  const app = createDeskApp(ctx, engine, undefined, {
    profiles: [{ id: 'ada', command: 'ada', args: [], input: 'stdin' }],
    async recordUserTurn() { calls.push('record'); },
    start() { calls.push('start'); return { dispose() {} }; },
  }, [], undefined, 0, undefined, emit => { paste = emit; return { dispose() {} }; });
  const runtime = await testRuntime(app, { ctx, pulseFps: false });
  t.after(async () => { await runtime.teardown(); engine.dispose(); });
  await runtime.resize(100, 24);
  for (const key of 'ix\r') await runtime.press(key);
  await runtime.pulse(3);
  assert.equal(ticks.length, 2);
  assert.equal(runtime.model.text, 'x');
  assert.ok(runtime.model.editorLayer);
  assert.equal(runtime.model.pendingSend, undefined);
  assert.deepEqual(calls, []);
  assert.ok(runtime.model.notifications.items.some(item => item.title === 'Prompt status unknown'));
  const basis = runtime.model.basis;
  await runtime.press('y');
  paste('discarded');
  await runtime.settle();
  await runtime.press('\r');
  await runtime.pulse(1);
  assert.deepEqual(attempts, ['draft.replace', 'prompt.submit']);
  assert.equal(runtime.model.basis, basis);
  assert.equal(runtime.model.text, 'x');
  assert.equal(ticks.length, 2);
  assert.deepEqual(calls, []);
  const label = Array.from({ length: 24 }, (_, y) => runtime.frame.getRow(y).map(c => c.char).join('')).join('\n');
  assert.match(label, /Echo unavailable/u);
  assert.doesNotMatch(label, /Enter to (send|retry)/u);
});

for (const [where, keys, expected, reject] of [
  ['empty', [], 'hello there', 'prompt.submit'],
  ['between words', ['i', 'a', 'b', '\x1b[D'], 'a hello there b', 'prompt.submit'],
  ['failed edit', [], '', 'draft.replace'],
  ['confirmed', [], '', undefined],
]) {
  test(`paused dictation submits only confirmed words and retains the last verified draft (${where})`, async t => {
    const attempts = [];
    const engine = openEchoDraftEngine(bindings, 'normal', () => {
      if (attempts.at(-1).type === reject) throw Error('receipt unavailable');
    });
    const dispatch = engine.dispatch;
    engine.dispatch = command => { attempts.push(command); return dispatch(command); };
    let receive;
    const mic = { start(_name, emit) { receive = emit; }, finish() {}, cancel() {} };
    const ctx = initDefaultContext();
    const app = createDeskApp(ctx, engine, undefined, undefined, [], undefined, 0, undefined,
      undefined, undefined, undefined, undefined, mic);
    const runtime = await testRuntime(app, { ctx, pulseFps: false });
    t.after(async () => { await runtime.teardown(); engine.dispose(); });
    await runtime.resize(100, 24);
    for (const key of keys) await runtime.press(key);
    await runtime.press('\x04');
    receive({ text: 'hello there', paused: true });
    await runtime.settle();
    await runtime.pulse(3);
    assert.equal(runtime.model.text, expected);
    assert.equal(runtime.model.pendingSend, undefined);
    assert.equal(engine.unavailable, !!reject);
    if (reject) assert.equal(runtime.model.reviewDraft, true);
    if (reject === 'draft.replace') {
      assert.deepEqual(attempts.map(c => c.type), ['draft.replace']);
      assert.ok(runtime.model.notifications.items.some(item => item.title === 'Dictation not sent'));
      return;
    }
    const words = expected || 'hello there';
    assert.deepEqual(attempts.slice(-2).map(c => [c.type, c.text]), [
      ['draft.replace', words], ['prompt.submit', words],
    ]);
    assert.equal(attempts.filter(c => c.type === 'prompt.submit').length, 1);
    assert.notEqual(attempts.at(-2).basis, attempts.at(-1).basis);
    if (reject) assert.equal(attempts.at(-1).basis, runtime.model.basis);
  });
}

test('the pilot owns inspection admission and does not accept a caller-selected position', t => {
  const draft = new bindings.PilotDraft();
  const initial = draft.read();
  const posted = draft.replace(initial.basis, 'x👩‍💻y');
  const submission = draft.submitPrompt(posted.basis, posted.text, true);
  t.after(() => { initial.free(); posted.free(); submission.free(); draft.free(); });
  assert.equal(draft.openInspection('foreign'), undefined);
  const view = draft.openInspection(posted.basis);
  t.after(() => view.free());
  const request = { type: 'draft.inspect', source: posted.basis, from: 3, key: 'left' };
  const move = input => view.inspect(JSON.stringify(input));
  assert.equal(move({ ...request, cursor: 7 }), undefined);
  assert.equal(move({ ...request, previous: null }), undefined);
  assert.equal(move({ ...request, actor: 'agent' }), undefined);
  assert.equal(view.inspect('{'), undefined);
  assert.equal(view.inspect(' '.repeat(4097)), undefined);
  assert.equal(move({ ...request, source: initial.basis }), undefined);
  assert.equal(move({ ...request, key: 'delete' }), undefined);
  const first = JSON.parse(move(request));
  assert.equal(first.cursor, 1);
  assert.match(first.commitId, /^[0-9a-f]{64}$/u);
  const next = { ...request, from: 1, previous: first.commitId, key: 'right' };
  assert.equal(move(request), undefined);
  assert.equal(move({ ...next, previous: '0'.repeat(64) }), undefined);
  assert.equal(move({ ...next, from: 0 }), undefined);
  assert.equal(move({ ...next, cursor: 0 }), undefined);
  const second = JSON.parse(move(next));
  assert.equal(second.cursor, 6);
  assert.equal(second.previous, first.commitId);
  assert.notEqual(second.commitId, first.commitId);
  assert.equal(move(next), undefined);
  const latest = draft.read();
  t.after(() => latest.free());
  assert.equal(latest.basis, submission.basis);
  assert.equal(latest.text, '');
  assert.equal(draft.tickArtifact(2), undefined);
});

function capturePilot() {
  let pilot;
  return {
    get pilot() { return pilot; },
    PilotDraft: class extends bindings.PilotDraft {
      constructor() { super(); pilot = this; }
    },
  };
}

function firstPosition(pilot, source, from, key) {
  const view = openInspection(pilot.openInspection(source));
  try {
    return view.move({ type: 'draft.inspect', source, from, key })?.cursor;
  } finally {
    view.dispose();
  }
}

test('inspection respects emoji boundaries and CRLF', t => {
  const text = '🌱\r\nx';
  const pilot = new bindings.PilotDraft();
  const initial = pilot.read();
  const source = pilot.replace(initial.basis, text);
  t.after(() => { initial.free(); source.free(); pilot.free(); });
  const first = (from, key) => firstPosition(pilot, source.basis, from, key);
  assert.equal(first(0, 'end'), 2);
  assert.equal(first(2, 'right'), 4);
  assert.equal(first(1, 'home'), undefined);
  assert.equal(first(5, 'home'), 4);
  assert.equal(first(3, 'home'), 0);
  assert.equal(first(3, 'end'), 2);
  assert.equal(first(3, 'left'), 2);
  assert.equal(first(3, 'right'), 4);
  assert.equal(first(text.length + 1, 'right'), undefined);
});

test('read-only recovery can scroll through a long draft without editing', async t => {
  let ticks = 0;
  const module = capturePilot();
  const engine = openEchoDraftEngine(module, 'normal', () => {
    if (++ticks === 2) throw Error('receipt unavailable');
  });
  const ctx = initDefaultContext();
  let paste;
  const app = createDeskApp(ctx, engine, undefined, undefined, [], undefined, 0,
    undefined, emit => { paste = emit; return { dispose() {} }; });
  const runtime = await testRuntime(app, { ctx, pulseFps: false });
  t.after(async () => { await runtime.teardown(); engine.dispose(); });
  await runtime.resize(100, 24);
  const text = 'prefix\nb\nc\nd\ne\nf\ng\nh';
  paste(text);
  await runtime.settle();
  await runtime.press('\r');
  await runtime.pulse(7);
  const frame = () => Array.from({ length: 24 }, (_, y) => runtime.frame.getRow(y).map(c => c.char).join('')).join('\n');
  assert.match(frame(), /Echo unavailable/u);
  assert.doesNotMatch(frame(), /prefix/u);
  const { cursor, basis } = runtime.model;
  const trace = [];
  const move = async (key, expected) => {
    const previous = runtime.model.inspection?.commitId;
    await runtime.press(key);
    assert.equal(runtime.model.cursor, cursor);
    assert.equal(runtime.model.basis, basis);
    const cut = runtime.model.inspection;
    assert.equal(cut.source, basis);
    assert.equal(cut.previous, previous);
    assert.equal(cut.cursor, expected);
    assert.match(cut.commitId, /^[a-f0-9]{64}$/u);
    trace.push(cut);
  };
  for (let n = text.length - 1; n >= 0; n--) await move('\x1b[D', n);
  assert.match(frame(), /prefix/u);
  await move('\x1b[F', 6);
  await move('\x1b[H', 0);
  for (let n = 1; n <= text.length; n++) await move('\x1b[C', n);
  assert.doesNotMatch(frame(), /prefix/u);
  const last = trace.at(-1);
  assert.equal(engine.inspect({ type: 'draft.inspect', source: basis, key: 'left',
    from: last.cursor, previous: trace[0].commitId }), undefined);
  await move('\x1b[D', text.length - 1);
  assert.equal(runtime.model.inspection.previous, last.commitId);
  assert.equal(trace.length, 43);
  // Replay the same observed keys offline against the original confirmed cut.
  const replay = openInspection(module.pilot.openInspection(basis));
  t.after(() => replay.dispose());
  for (const { cursor: expected, commitId, ...input } of trace) {
    assert.deepEqual(replay.move(input), { ...input, cursor: expected, commitId });
  }
  const head = trace.at(-1);
  const next = { type: 'draft.inspect', from: head.cursor, previous: head.commitId, key: 'home', source: basis };
  assert.equal(replay.move({ ...next, source: 'foreign' }), undefined);
  assert.equal(replay.move({ ...next, from: 1 }), undefined);
  assert.equal(replay.move(next).previous, head.commitId);
  assert.equal(runtime.model.text, text);
  assert.equal(ticks, 2);
});

for (const [first, second] of [['🇺', '🇸'], ['a', '\u0301']]) {
  test('inspection can leave a cursor inside a newly combined grapheme ' + first + second, async t => {
    let ticks = 0;
    const module = capturePilot();
    const engine = openEchoDraftEngine(module, 'normal', () => {
      if (++ticks === 3) throw Error('receipt unavailable');
    });
    const ctx = initDefaultContext();
    let paste;
    const app = createDeskApp(ctx, engine, undefined, undefined, [], undefined, 0,
      undefined, emit => { paste = emit; return { dispose() {} }; });
    const runtime = await testRuntime(app, { ctx, pulseFps: false });
    t.after(async () => { await runtime.teardown(); engine.dispose(); });
    await runtime.resize(100, 24);
    const prefix = 'prefix\nb\nc\nd\ne\nf\ng\n';
    paste(prefix + second);
    await runtime.settle();
    await runtime.press('\x1b[D');
    paste(first);
    await runtime.settle();
    await runtime.press('\r');
    assert.equal(engine.unavailable, true);
    assert.equal(runtime.model.text, prefix + first + second);
    const original = runtime.model.cursor;
    const basis = runtime.model.basis;
    assert.equal(original, prefix.length + first.length);
    const text = runtime.model.text;
    for (const [key, target] of [['left', prefix.length], ['right', text.length], ['home', prefix.length], ['end', text.length]]) {
      assert.equal(firstPosition(module.pilot, basis, original, key), target);
    }
    await runtime.press('\x1b[D');
    const firstStep = runtime.model.inspection;
    assert.equal(runtime.model.inspection?.cursor, prefix.length);
    await runtime.press('\x1b[C');
    assert.equal(runtime.model.inspection.cursor, runtime.model.text.length);
    for (const _ of text) await runtime.press('\x1b[D');
    await runtime.pulse(1);
    const rows = Array.from({ length: 24 }, (_, y) => runtime.frame.getRow(y).map(c => c.char).join(''));
    assert.match(rows.join('\n'), /prefix/u);
    const replay = openInspection(module.pilot.openInspection(basis));
    t.after(() => replay.dispose());
    assert.deepEqual(replay.move({ type: 'draft.inspect', source: basis, from: original, key: 'left' }), firstStep);
    assert.equal(runtime.model.cursor, original);
    assert.equal(runtime.model.text, text);
    assert.equal(runtime.model.basis, basis);
    assert.equal(ticks, 3);
  });
}

for (const committed of [false, true]) {
  test(`failed pilot readback stops the adapter, committed=${committed}`, async t => {
    const ticks = [];
    const module = {
      PilotDraft: class extends bindings.PilotDraft {
        submitPrompt(...args) {
          if (committed) super.submitPrompt(...args)?.free();
          throw Error('pilot could not confirm the outcome');
        }
      },
    };
    const engine = openEchoDraftEngine(module, 'normal', tick => ticks.push(tick), true);
    let draft;
    const sub = engine.subscribeToDraft(event => { draft = event; });
    // At the rotation boundary a new edit could otherwise open a fresh pilot.
    for (let n = 1; n <= 255; n++) {
      engine.dispatch({ type: 'draft.replace', basis: draft.basis, text: String(n) });
    }
    const before = draft;
    const calls = [];
    const ctx = initDefaultContext();
    const app = createDeskApp(ctx, engine, undefined, {
      profiles: [{ id: 'ada', command: 'ada', args: [], input: 'stdin' }],
      async recordUserTurn() { calls.push('record'); },
      start() { calls.push('start'); return { dispose() {} }; },
    });
    const runtime = await testRuntime(app, { ctx, pulseFps: false });
    t.after(async () => { await runtime.teardown(); sub.dispose(); engine.dispose(); });
    await runtime.resize(100, 24);
    await runtime.press('i');
    await runtime.press('\r');
    await runtime.pulse(1);
    assert.equal(engine.unavailable, true);
    assert.match(runtime.frame.getRow(0).map(c => c.char).join(''), /Echo unavailable/u);
    assert.throws(() => engine.dispatch({ type: 'draft.replace', basis: draft.basis, text: 'later' }), /stopped/u);
    assert.throws(() => engine.dispatch({ type: 'prompt.submit', text: 'later' }), /stopped/u);
    assert.equal(ticks.length, committed ? 256 : 255);
    assert.equal(draft, before);
    assert.deepEqual(calls, []);
  });
}

for (const input of ['typing', 'paste', 'middle']) {
  test(`rotation recovery uses the last verified editor after ${input}`, async t => {
    let ticks = 0;
    const engine = openEchoDraftEngine(bindings, 'normal', () => {
      if (++ticks === 256) throw Error('receipt unavailable');
    }, true);
    let draft;
    const sub = engine.subscribeToDraft(event => { draft = event; });
    for (let n = 1; n <= 254; n++) {
      engine.dispatch({ type: 'draft.replace', basis: draft.basis, text: String(n) });
    }
    const ctx = initDefaultContext();
    let paste;
    const app = createDeskApp(ctx, engine, undefined, undefined, [], undefined, 0,
      undefined, emit => { paste = emit; return { dispose() {} }; });
    const runtime = await testRuntime(app, { ctx, pulseFps: false });
    t.after(async () => { await runtime.teardown(); sub.dispose(); engine.dispose(); });
    await runtime.resize(100, 24);
    await runtime.press('i');
    await runtime.press('\x1b[F');
    await runtime.press('5');
    assert.equal(runtime.model.cursor, 4);
    assert.equal(ticks, 255);
    if (input === 'middle') await runtime.press('\x1b[D');
    const from = input === 'middle' ? 3 : 4;
    assert.equal(runtime.model.cursor, from);
    const before = draft;
    if (input === 'typing') await runtime.press('x');
    else paste('x');
    await runtime.settle();
    await runtime.pulse(1);
    assert.equal(engine.unavailable, true);
    assert.equal(draft, before);
    assert.equal(runtime.model.text, before.text);
    assert.equal(runtime.model.basis, before.basis);
    assert.equal(runtime.model.cursor, from);
    assert.equal(runtime.model.pendingSend, undefined);
    await runtime.press('\x1b[D');
    const move = runtime.model.inspection;
    assert.equal(move?.cursor, from - 1);
    assert.equal(move.source, before.basis);
    assert.equal(move.from, from);
    assert.equal(engine.inspect({ type: 'draft.inspect', source: before.basis, from, key: 'left' }), undefined);
    assert.throws(() => engine.dispatch({ type: 'prompt.submit', text: 'later' }), /stopped/u);
    assert.equal(ticks, 256);
  });
}

test('successful rotation frees the confirmed pilot only after the new receipt', t => {
  const events = [];
  let created = 0;
  const module = {
    PilotDraft: class extends bindings.PilotDraft {
      id = ++created;
      free() {
        events.push(`free ${this.id}`);
        super.free();
      }
    },
  };
  let published = 0;
  const engine = openEchoDraftEngine(module, 'normal', () => {
    if (++published === 256) events.push('receipt');
  }, true);
  let draft;
  const sub = engine.subscribeToDraft(event => { draft = event; });
  t.after(() => { sub.dispose(); engine.dispose(); });
  for (let n = 1; n <= 257; n++) {
    engine.dispatch({ type: 'draft.replace', basis: draft.basis, text: String(n) });
  }
  assert.equal(draft.text, '257');
  assert.equal(draft.revision, 257n);
  assert.equal(published, 257);
  assert.deepEqual(events, ['receipt', 'free 1']);
  engine.dispose();
  assert.deepEqual(events, ['receipt', 'free 1', 'free 2']);
});

test('failed receipt at rotation keeps the last confirmed pilot readable', t => {
  let published = 0;
  const engine = openEchoDraftEngine(bindings, 'normal', () => {
    if (++published === 256) throw Error('rotation receipt unavailable');
  }, true);
  let draft;
  const sub = engine.subscribeToDraft(event => { draft = event; });
  t.after(() => { sub.dispose(); engine.dispose(); });
  for (let n = 1; n <= 255; n++) {
    engine.dispatch({ type: 'draft.replace', basis: draft.basis, text: String(n) });
  }
  const before = draft;
  assert.throws(() => engine.dispatch({
    type: 'draft.replace', basis: before.basis, text: 'replacement',
  }), /rotation receipt unavailable/u);
  assert.equal(engine.unavailable, true);
  assert.equal(draft, before);
  const command = { type: 'draft.inspect', source: before.basis, from: 3, key: 'left' };
  const move = engine.inspect(command);
  assert.equal(move?.cursor, 2);
  assert.equal(engine.inspect(command), undefined);
  assert.equal(engine.inspect({
    ...command, from: 2, key: 'end', previous: move.commitId,
  })?.cursor, 3);
  assert.throws(() => engine.dispatch({ type: 'prompt.submit', text: 'later' }), /stopped/u);
  assert.equal(published, 256);
});

test('receipt delivery failure stops the pilot before it can release another prompt', t => {
  let calls = 0;
  const engine = openEchoDraftEngine(bindings, 'normal', () => {
    calls++;
    throw new Error('receipt unavailable');
  });
  t.after(() => engine.dispose());
  const submit = () => engine.dispatch({ type: 'prompt.submit', text: 'one' });
  assert.throws(submit, /receipt unavailable/u);
  assert.throws(submit, /stopped/u);
  assert.equal(calls, 1);
});
