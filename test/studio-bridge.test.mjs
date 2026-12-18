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
  const track = { bpm: 60, ticksPerBeat: 1, patches: [{}], notes: [{ startTick: 400 }] };
  assert.deepEqual(parseStudioActions('```desk-studio\n' + JSON.stringify({ op: 'synth.play', track }) + '\n```'), []);
});
