import { settingsContext } from '../dist/ui/settings.js';
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { drawBrailleWaveform } from '../dist/ui/braille-waveform.js';
import { drawSynthStage } from '../dist/ui/synth-stage.js';
import { drawSynthStudioDrawer, initialSynthStudio, slideSynthStudio } from '../dist/ui/synth-studio-drawer.js';

test('drawBrailleWaveform renders continuous Braille glyphs within surface bounds', () => {
  const samples = Array.from({ length: 32 }, (_, idx) => Math.sin((idx / 31) * Math.PI * 2));
  const surface = drawBrailleWaveform(24, 6, samples, {
    fg: '#9fb6c8',
    axisFg: '#5e6b78',
    showAxis: true,
  });

  assert.equal(surface.width, 24);
  assert.equal(surface.height, 6);

  let brailleCount = 0;
  for (let y = 0; y < surface.height; y += 1) {
    for (let x = 0; x < surface.width; x += 1) {
      const ch = surface.get(x, y).char;
      const code = ch.charCodeAt(0);
      if (code >= 0x2800 && code <= 0x28ff) brailleCount += 1;
    }
  }
  assert.ok(brailleCount > 12, `expected Braille cells across waveform, got ${brailleCount}`);
});

test('drawSynthStage renders transport header, Braille oscilloscope, and mood strip', () => {
  const ctx = initDefaultContext();
  const surface = drawSynthStage(ctx, 84, 24, {
    light: false,
    elapsed: 3.75,
    ambientActive: true,
    telemetry: {
      bpm: 64,
      intensity: 0.65,
      bassWeight: 0.85,
      space: 0.8,
      brightness: 0.35,
      tension: 0.25,
      samples: [0, 0.4, 0.8, 0.3, -0.5, -0.9, -0.2, 0.1],
      sliceIndex: 4,
      playing: true,
    },
  });

  assert.equal(surface.width, 84);
  assert.equal(surface.height, 24);

  const lines = [];
  for (let y = 0; y < surface.height; y += 1) {
    let row = '';
    for (let x = 0; x < surface.width; x += 1) row += surface.get(x, y).char;
    lines.push(row);
  }
  const text = lines.join('\n');
  assert.match(text, /SYNTH STAGE/u);
  assert.match(text, /64 BPM/u);
  assert.match(text, /Braille Oscilloscope/u);
  assert.match(text, /[\u2800-\u28ff]/u);
});

test('drawSynthStudioDrawer slides top-down and respects StudioPanelSpec toggles', () => {
  const ctx = initDefaultContext();
  const opened = slideSynthStudio({
    ...initialSynthStudio,
    spec: { ...initialSynthStudio.spec, visible: true, title: 'AGENT STUDIO', activeTrackName: 'Sub Dub' },
  }, 0.5);
  assert.equal(opened.progress, 1);

  const surface = drawSynthStudioDrawer(ctx, 84, 30, {
    ...opened,
    ambientActive: true,
  });
  assert.ok(surface !== undefined);
  assert.equal(surface.width, 84);
  assert.equal(surface.height, 14);

  const lines = [];
  for (let y = 0; y < surface.height; y += 1) {
    let row = '';
    for (let x = 0; x < surface.width; x += 1) row += surface.get(x, y).char;
    lines.push(row);
  }
  const text = lines.join('\n');
  assert.match(text, /AGENT STUDIO/u);
  assert.match(text, /Sub Dub/u);
  assert.match(text, /SubReese/u);
  assert.match(text, /[\u2800-\u28ff]/u);
});

for (const light of [false, true]) {
  test('Studio uses the full themed panel background, light=' + light, () => {
    const ctx = settingsContext(initDefaultContext(), light);
    const surface = drawSynthStudioDrawer(ctx, 130, 30, { ...initialSynthStudio, progress: 1, ambientActive: true, light });
    for (let y = 0; y < surface.height; y++) {
      for (const cell of surface.getRow(y)) assert.equal(cell.bg, ctx.surface('secondary').bg);
    }
    assert.equal(surface.get(3, 1).fg, ctx.semantic('accent').hex);
    assert.equal(surface.get(3, 9).fg, ctx.surface('secondary').hex);
  });
}
