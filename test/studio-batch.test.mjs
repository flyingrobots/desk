import assert from 'node:assert/strict';
import { test } from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { silentTrack } from './studio-fixture.mjs';
import { studioReply, validateStudioBatch } from '../dist/studio-bridge.js';
import { cli } from './agent-cli-fixture.mjs';

function block(actions) {
  return '```desk-studio\n' + JSON.stringify(actions) + '\n```';
}

async function studioRuntime(t, event, { canPlay = true, exitCode = 0 } = {}) {
  const ctx = initDefaultContext();
  let draft;
  const engine = {
    subscribeToDraft(handler) {
      draft = handler;
      return { dispose() {} };
    },
    dispatch(command) {
      if (command.type === 'prompt.submit') return { type: 'prompt.submitted', text: command.text };
      draft({ type: 'draft.changed', text: command.text, revision: 1n });
    },
  };
  const { agents: admitted } = await cli(t, event.response, exitCode);
  const finished = Promise.withResolvers();
  const agents = {
    ...admitted,
    start(profile, prompt, emit, prior, required) {
      return admitted.start(profile, prompt, message => {
        if (message.type === 'agent.ended') {
          emit(event.studioActions === undefined ? message : { ...message, studioActions: event.studioActions });
          finished.resolve();
        } else emit(message);
      }, prior, required);
    },
  };
  const calls = [];
  let playingAmbient = false;
  const player = {
    available: true,
    start() { playingAmbient = true; calls.push('start'); },
    stop() { playingAmbient = false; calls.push('stop'); },
    stopTrack() { calls.push('stopTrack'); },
    setParams() { calls.push('setParams'); },
    ...(canPlay ? { playTrack(track) { calls.push(['playTrack', track.notes.length]); return true; } } : {}),
  };
  const speech = [];
  const voice = { canInstallKokoro: false, engines: ['test'], async speak(_id, text) { speech.push(text); } };
  const runtime = await testRuntime(createDeskApp(ctx, engine, undefined, agents,
    [], voice, 0, undefined, undefined, player), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  assert.equal(playingAmbient, true, 'ambient fixture must be active before submitting a reply');
  const drawer = runtime.model.studio.spec;
  calls.length = 0;
  for (const key of 'i@local Studio test\r') await runtime.press(key);
  await runtime.pulse(4.5);
  await finished.promise;
  await runtime.settle();
  return {
    before: drawer,
    after: runtime.model.studio.spec,
    playingAmbient,
    ambientEnabled: runtime.model.settings.ambientMusic,
    calls: [...calls],
    speech,
    flash: runtime.model.flash?.text,
    diagnostic: runtime.model.notifications.items.find((item) => item.title === 'Studio playback failed')?.message,
  };
}

test('a rejected resolved Studio batch leaves ambient and drawer unchanged with zero player calls', async (t) => {
  const result = await studioRuntime(t, {
    response: 'Studio request.',
    studioActions: [
      { type: 'ambient.stop' },
      { type: 'studio.configure', visible: true },
      { type: 'synth.play', track: { ...silentTrack(0), name: 'Empty' } },
    ],
  });
  t.diagnostic(JSON.stringify(result));
  assert.deepEqual(result.calls, []);
  assert.equal(result.playingAmbient, true);
  assert.equal(result.ambientEnabled, true);
  assert.deepEqual(result.after, result.before);
  assert.match(result.flash, /Studio request\./u);
  assert.match(result.diagnostic, /^actions\[1\]\.spec/u);
});

test('a misnested configure after prose refuses the entire batch before an ambient stop', async (t) => {
  const result = await studioRuntime(t, { response: 'Studio request.\n' + block([
    { op: 'ambient.stop' },
    { op: 'studio.configure', visible: true },
    { op: 'synth.play', track: silentTrack(0) },
  ]) });
  t.diagnostic(JSON.stringify(result));
  assert.deepEqual(result.calls, []);
  assert.equal(result.playingAmbient, true);
  assert.equal(result.ambientEnabled, true);
  assert.deepEqual(result.after, result.before);
  assert.equal(result.flash, '[AI] local\nStudio request.');
  assert.match(result.diagnostic, /^actions\[1\]\.spec/u);
});

test('a valid standalone stop followed by configure applies once', async (t) => {
  const result = await studioRuntime(t, { response: block([
    { op: 'ambient.stop' },
    { op: 'studio.configure', spec: { visible: true, title: 'Configured' } },
  ]) });
  assert.deepEqual(result.calls, ['stop']);
  assert.equal(result.ambientEnabled, false);
  assert.deepEqual(result.after, { ...result.before, visible: true, title: 'Configured' });
});

test('completed CLI replies isolate release and narration at the rendered Desk ports', async t => {
  const actions = [{ op: 'ambient.stop' }, { op: 'studio.configure', spec: { visible: true, title: 'Configured' } }];
  const tool = JSON.stringify({ type: 'tool', name: 'studio', args: { actions }, when: 'immediate' });
  const jsonl = tool + '\n{"type":"reply","display":"Ready."}';
  for (const [label, raw, exitCode, words] of [
    ['structured proposal', jsonl, 0, ['Ready.']],
    ['failed after immediate', jsonl, 1, []],
    ['failed standalone', block(actions), 1, []],
    ['declined after immediate', tool + '\n{"type":"pass"}', 0, []],
    ['bad tail after immediate', jsonl + '\n{', 0, []],
    ['mixed stop and configure', 'Example.\n' + block(actions), 0, ['Example.']],
    ['malformed control in spoken', JSON.stringify({ type: 'reply', display: 'Ready.', spoken: '```desk-studio\n{broken.' }), 0, []],
  ]) {
    await t.test(label, async t => {
      const result = await studioRuntime(t, { response: raw }, { exitCode });
      assert.deepEqual(result.calls, []);
      assert.deepEqual(result.speech, words);
      assert.deepEqual(result.after, result.before);
      assert.equal(result.ambientEnabled, true);
      if (label === 'structured proposal') assert.match(result.diagnostic, /verified.*unavailable/iu);
      t.diagnostic(JSON.stringify({ label, dispatch: result.calls, speech: result.speech }));
    });
  }
});

test('valid 64-note silent score reaches the player intact', async (t) => {
  const result = await studioRuntime(t, { response: block({ op: 'synth.play', track: silentTrack(64) }) });
  assert.deepEqual(result.calls, [['playTrack', 64]]);
});

test('a valid batch needing an unavailable player refuses before stopping ambient', async (t) => {
  const result = await studioRuntime(t, { response: block([
    { op: 'ambient.stop' },
    { op: 'synth.play', track: silentTrack(1) },
  ]) }, { canPlay: false });
  assert.deepEqual(result.calls, []);
  assert.equal(result.ambientEnabled, true);
  assert.equal(result.playingAmbient, true);
  assert.match(result.diagnostic, /^actions\[1\]\.op/u);
});

const stop = { op: 'ambient.stop' };
for (const [label, member, path, code] of [
  ['unknown operation', { op: 'ambient.rewind' }, 'op', 'unknown_operation'],
  ['misnested configure', { op: 'studio.configure', visible: true }, 'spec', 'invalid_field'],
  ['flat play', { op: 'synth.play', ...silentTrack(1) }, 'track', 'invalid_field'],
  ['empty patches', { op: 'synth.play', track: { ...silentTrack(1), patches: [] } }, 'track.patches', 'invalid_count'],
  ['empty notes', { op: 'synth.play', track: silentTrack(0) }, 'track.notes', 'invalid_count'],
  ['null note', { op: 'synth.play', track: { ...silentTrack(1), notes: [null] } }, 'track.notes[0]', 'invalid_field'],
  ['empty note', { op: 'synth.play', track: { ...silentTrack(1), notes: [{}] } }, 'track.notes[0]', 'invalid_field'],
  ['wrong note field type', { op: 'synth.play', track: { ...silentTrack(1), notes: [{ midi: '60' }] } }, 'track.notes[0].midi', 'invalid_field'],
  ['invalid channel', { op: 'synth.play', track: { ...silentTrack(1), notes: [{ channel: 1 }] } }, 'track.notes[0].channel', 'invalid_field'],
  ['65 notes', { op: 'synth.play', track: silentTrack(65) }, 'track.notes', 'invalid_count'],
  ['140 notes', { op: 'synth.play', track: silentTrack(140) }, 'track.notes', 'invalid_count'],
]) {
  for (const [index, batch] of [[0, [member, stop, stop]], [1, [stop, member, stop]], [2, [stop, stop, member]]]) {
    test(`Studio refuses ${label} at batch index ${index}`, () => {
      const reply = studioReply(block(batch));
      assert.deepEqual(reply.actions, [], `invalid member ${index} must suppress valid siblings`);
      assert.deepEqual(reply.refusal, { index, path, code });
    });
  }
}

for (const count of [0, 17]) {
  test(`Studio refuses a batch of ${count} actions`, () => {
    const batch = Array.from({ length: count }, () => stop);
    assert.deepEqual(studioReply(block(batch)).refusal, { path: 'actions', code: 'invalid_count' });
  });
}

test('bridge output survives app admission without changing the plan', () => {
  const parsed = studioReply(block([
    { op: 'studio.enter' },
    { op: 'studio.configure', spec: { visible: true } },
    { op: 'synth.play', track: silentTrack(64) },
  ]));
  assert.equal(parsed.refusal, undefined);
  assert.deepEqual(validateStudioBatch(parsed.actions), { actions: parsed.actions });
});
