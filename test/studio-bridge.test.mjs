import assert from 'node:assert/strict';
import { test } from 'node:test';
import { parseStudioActions, serializeTrackSpec } from '../dist/studio-bridge.js';

test('parseStudioActions parses studio, ambient, and synth.play actions', () => {
  const reply = [
    'Entering the studio now.',
    '```desk-studio',
    JSON.stringify([
      { op: 'ambient.stop' },
      { op: 'studio.enter', title: 'CODEX STU', activeTrackName: 'Midnight Sub' },
      { op: 'studio.configure', spec: { heightRows: 16, showWaveform: true, showTracks: true, showMeters: false } },
      {
        op: 'synth.play',
        track: {
          name: 'Midnight Sub',
          bpm: 66,
          ticksPerBeat: 4,
          patches: [{ waveform: 5, detuneCents: 8, cutoffHz: 260, resonance: 350, attackMs: 30, decayMs: 300, sustain: 800, releaseMs: 450 }],
          notes: [{ channel: 0, midi: 38, startTick: 0, durationTicks: 16, velocity: 920 }],
          delay: { leftMs: 351, rightMs: 468, feedback: 580, damp: 500, mix: 420 },
          reverb: { roomSize: 820, damp: 320, mix: 540 },
        },
      },
    ]),
    '```',
  ].join('\n');

  const actions = parseStudioActions(reply);
  assert.equal(actions.length, 4);
  assert.equal(actions[0]?.type, 'ambient.stop');
  assert.equal(actions[1]?.type, 'studio.enter');
  assert.equal(actions[2]?.type, 'studio.configure');
  assert.equal(actions[3]?.type, 'synth.play');

  if (actions[3]?.type === 'synth.play') {
    const serialized = serializeTrackSpec(actions[3].track);
    assert.match(serialized, /^DESK-TRACK\/1 patches=1 notes=1\n/);
    assert.match(serialized, /^TRACK bpm=66 ticks_per_beat=4/m);
    assert.match(serialized, /^PATCH waveform=5 /m);
    assert.match(serialized, /^NOTE channel=0 midi=38 start=0 dur=16 /m);
    assert.match(serialized, /^END$/m);
  }
});

test('parseStudioActions ignores malformed or invalid blocks', () => {
  const reply = '```desk-studio\n{not json}\n```\n```desk-studio\n{"op":"synth.play","track":{"bpm":70}}\n```';
  assert.deepEqual(parseStudioActions(reply), []);
});

test('Studio rejects notes beginning beyond the native render limit', () => {
  const track = { bpm: 60, ticksPerBeat: 1, patches: [{ waveform: 'sine' }], notes: [{ startTick: 400, velocity: 0 }] };
  assert.deepEqual(parseStudioActions('```desk-studio\n' + JSON.stringify({ op: 'synth.play', track }) + '\n```'), []);
});

test('saved tracks accept waveform names and distinguish MIDI velocity from thousandths', async () => {
  const { validateTrackSpec } = await import('../dist/studio-bridge.js');
  const song = validateTrackSpec({ patches: [{ waveform: 'sine' }], notes: [{ velocity: 58 }, { velocity: 920 }] });
  assert.equal(song.patches[0].waveform, 0);
  assert.equal(song.notes[0].velocity, 58 / 127);
  assert.equal(song.notes[1].velocity, 0.92);
});

test('one trailing Studio block separates conversation from project playback', async () => {
  const { studioReply } = await import('../dist/studio-bridge.js');
  const block = '```desk-studio\n{"op":"synth.play","path":"cosmic-drift.json","loop":true}\n```';
  const reply = studioReply('Here comes the track.\n' + block);
  assert.equal(reply.display, 'Here comes the track.');
  assert.equal(studioReply(block).display, 'Sent to Studio.');
  assert.deepEqual(reply.actions, [{ type: 'synth.load', path: 'cosmic-drift.json', loop: true }]);
  for (const text of [block + '\nExample', block + '\n' + block, '> ' + block, '```text\n' + block + '\n```']) {
    assert.deepEqual(studioReply(text).actions, []);
  }
});

test('studioReply allows single backticks inside JSON strings while still rejecting extra fences', async () => {
  const { studioReply } = await import('../dist/studio-bridge.js');
  const savedBlock = '```desk-studio\n{"op":"synth.play","path":"beat`1.json"}\n```';
  const saved = studioReply('Playing `beat`1` now.\n' + savedBlock);
  assert.equal(saved.display, 'Playing `beat`1` now.');
  assert.deepEqual(saved.actions, [{ type: 'synth.load', path: 'beat`1.json' }]);

  const inlineBlock = '```desk-studio\n' + JSON.stringify({
    op: 'synth.play',
    track: { name: 'beat`1', bpm: 72, ticksPerBeat: 4, patches: [{ waveform: 'sine' }], notes: [{ midi: 60 }] },
  }) + '\n```';
  const inline = studioReply('Inline beat.\n' + inlineBlock);
  assert.equal(inline.display, 'Inline beat.');
  assert.equal(inline.actions.length, 1);
  assert.equal(inline.actions[0]?.type, 'synth.play');
  if (inline.actions[0]?.type === 'synth.play') {
    assert.equal(inline.actions[0].track.name, 'beat`1');
  }

  // Paths with consecutive backticks remain representable via JSON \u0060 escapes.
  const escapedTriple = '```desk-studio\n'
    + JSON.stringify({ op: 'synth.play', path: 'beat```1.json', loop: true }).replaceAll('`', '\\u0060')
    + '\n```';
  const recovered = studioReply('Playing escaped track.\n' + escapedTriple);
  assert.equal(recovered.display, 'Playing escaped track.');
  assert.deepEqual(recovered.actions, [{ type: 'synth.load', path: 'beat```1.json', loop: true }]);

  // Triple backticks inside body, four-backtick fences, or extra control fences remain rejected.
  const embeddedFence = '```desk-studio\n{"op":"studio.enter","title":"a```b"}\n```';
  const fourTickClose = '```desk-studio\n{"op":"ambient.stop"}\n````';
  const fourTickOpen = '````desk-studio\n{"op":"ambient.stop"}\n```';
  for (const bad of [embeddedFence, fourTickClose, fourTickOpen, savedBlock + '\n' + inlineBlock]) {
    assert.deepEqual(studioReply(bad).actions, []);
    assert.equal(studioReply(bad).display, bad);
  }
});
