import { button, component, key, label, tui } from '../blocks/view.js';
import { boxSurface, stringToSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';
import type { AmbientTelemetry } from '../node-ambient.js';
import { createWorkspaceSurface } from './bijou-workspace.js';
import { drawBrailleWaveformBlock } from './braille-waveform.js';

export interface SynthStageState {
  readonly light: boolean;
  readonly elapsed: number;
  readonly ambientActive: boolean;
  readonly telemetry?: AmbientTelemetry | undefined;
}

const CHORDS = ['Dm9', 'Fmaj9', 'Gm7/9', 'Am11'] as const;

function meterBar(value: number, width: number): string {
  const clamped = Math.max(0, Math.min(1, value));
  const filled = Math.round(clamped * width);
  return '█'.repeat(filled) + '░'.repeat(Math.max(0, width - filled));
}

function fallbackWave(elapsed: number, bpm: number): number[] {
  const out: number[] = [];
  const freq = (bpm / 60) * 1.5;
  for (let i = 0; i < 32; i += 1) {
    const t = elapsed + i * 0.015;
    const sub = Math.sin(t * Math.PI * 2 * freq) * 0.55;
    const harm = Math.sin(t * Math.PI * 4 * freq + 0.7) * 0.25;
    out.push(sub + harm);
  }
  return out;
}

export const drawSynthStageBlock = component('SynthStage', 'workspace', 'Show the full synth telemetry stage.',
  (m,
    ctx: BijouContext,
    width: number,
    height: number,
    state: SynthStageState,
  ): Surface => {
    const primary = ctx.surface('primary');
    const bg = primary.bg ?? (state.light ? '#F5F2EB' : '#1E2228');
    const accent = ctx.semantic('accent').hex;
    const muted = ctx.surface('muted').hex;

    const t = state.telemetry;
    const bpm = t?.bpm ?? 64;
    const beats = state.elapsed * (bpm / 60);
    const bar = Math.floor(beats / 4) + 1;
    const beat = (Math.floor(beats) % 4) + 1;
    const chord = CHORDS[(bar - 1) % CHORDS.length] ?? 'Dm9';
    const status = state.ambientActive ? 'PLAYING' : 'PAUSED';

    const outer = createWorkspaceSurface(ctx, Math.max(1, width), Math.max(1, height));
    const innerW = Math.max(12, width - 4);
    const waveH = Math.max(4, Math.min(12, height - 10));
    const samples = state.ambientActive
      ? (t && t.samples.length > 0 ? t.samples : fallbackWave(state.elapsed, bpm))
      : new Array<number>(16).fill(0);

    const headerText = ` SYNTH STAGE  ·  ${status}  ·  ${bpm.toFixed(0)} BPM  ·  BAR ${String(bar).padStart(2, '0')}:${beat}  ·  ${chord}  ·  studio.ambient@1`;
    if (m.node) {
      m.describe({ role: 'panel' });
      label(m, [2, 1, innerW, 1.6], headerText, 'accent');
      button(m, [2, height - 2, 14, 1.6], 'Play / Pause', 'stage.play', key('space'));
      button(m, [17, height - 2, 10, 1.6], 'Back', 'stage.close', key('escape'));
    }
    const header = stringToSurface(headerText.slice(0, innerW), innerW, 1);
    outer.blit(header, 2, 1);

    const wave = drawBrailleWaveformBlock(m, Math.max(8, innerW - 2), waveH, samples, {
      fg: accent,
      axisFg: muted,
      bg,
      showAxis: true,
    }, 3, 4);
    const boxedWave = boxSurface(wave, {
      ctx,
      title: 'Braille Oscilloscope (44.1 kHz Stereo)',
      width: innerW,
    });
    outer.blit(boxedWave, 2, 3);

    const intensity = t?.intensity ?? 0.65;
    const bass = t?.bassWeight ?? 0.85;
    const space = t?.space ?? 0.80;
    const bright = t?.brightness ?? 0.35;
    const tension = t?.tension ?? 0.25;

    const metersY = 3 + waveH + 3;
    if (metersY + 2 < height) {
      if (m.node) {
        for (const [i, [label, value]] of Object.entries({ bass, space, intensity, bright, tension }).entries()) {
          m.child('StageMeter').describe({ role: 'meter', label, value, box: [2 + i * innerW / 5, metersY, innerW / 5 - 1, 2] });
        }
      }
      const barW = Math.max(6, Math.min(14, Math.floor((innerW - 40) / 5)));
      const strip = [
        `BASS ${meterBar(bass, barW)}`,
        `SPACE ${meterBar(space, barW)}`,
        `INTENSITY ${meterBar(intensity, barW)}`,
        `BRIGHT ${meterBar(bright, barW)}`,
        `TENSION ${meterBar(tension, barW)}`,
      ].join('   ');
      const stripSurface = stringToSurface(strip.slice(0, innerW), innerW, 1);
      outer.blit(stripSurface, 2, metersY);
    }

    const footerY = Math.max(metersY + 2, height - 2);
    if (footerY < height) {
      const footer = stringToSurface(
        'Space: Play/Pause · F8 / Esc: Workspace · desk-core::ambient'.slice(0, innerW),
        innerW,
        1,
      );
      outer.blit(footer, 2, footerY);
    }

    return outer;
  });
export const drawSynthStage = tui(drawSynthStageBlock);
