import { boxSurface, createSurface, stringToSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';
import type { AmbientTelemetry } from '../node-ambient.js';
import { drawBrailleWaveform } from './braille-waveform.js';
import { drawerProgress, drawerVisibleWidth } from './drawer-motion.js';

export interface StudioPanelSpec {
  readonly visible: boolean;
  readonly heightRows: number;
  readonly mode: number;
  readonly showWaveform: boolean;
  readonly showTracks: boolean;
  readonly showMeters: boolean;
  readonly title: string;
  readonly activeTrackName: string;
}

export interface StudioPatchSummary {
  readonly waveform: number;
  readonly cutoffHz: number;
}

export interface SynthStudioState {
  readonly spec: StudioPanelSpec;
  readonly progress: number;
  readonly light: boolean;
  readonly elapsed: number;
  readonly ambientActive: boolean;
  readonly composing?: boolean | undefined;
  readonly looping?: boolean;
  readonly customTrackPlaying?: boolean | undefined;
  readonly patches?: readonly StudioPatchSummary[] | undefined;
  readonly telemetry?: AmbientTelemetry | undefined;
}

export const defaultStudioSpec: StudioPanelSpec = {
  visible: false,
  heightRows: 14,
  mode: 2,
  showWaveform: true,
  showTracks: true,
  showMeters: true,
  title: 'SYNTH STUDIO',
  activeTrackName: 'D Dorian · Ambient',
};

export const initialSynthStudio: SynthStudioState = {
  spec: defaultStudioSpec,
  progress: 0,
  light: false,
  elapsed: 0,
  ambientActive: false,
};

export function slideSynthStudio(state: SynthStudioState, dt: number): SynthStudioState {
  const progress = drawerProgress(state.spec.visible, state.progress, dt);
  return progress === state.progress ? state : { ...state, progress };
}

export function studioVisibleHeight(rows: number, state: SynthStudioState): number {
  const target = Math.max(6, Math.min(rows - 2, state.spec.heightRows));
  return drawerVisibleWidth(target, state.progress);
}

const CHORDS = ['Dm9', 'Fmaj9', 'Gm7/9', 'Am11'] as const;
const ORBITAL_PHASES = ['◐', '◓', '◑', '◒'] as const;

function stepPatternBar(beatIndex: number, channel: number, width: number): string {
  let out = '';
  for (let i = 0; i < width; i += 1) {
    const active = ((i + channel * 3) % 4 === 0) || (channel === 2 && i % 6 === 2);
    if (i === beatIndex % width) out += '◉';
    else out += active ? '●' : '·';
  }
  return out;
}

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
    out.push(Math.sin(t * Math.PI * 2 * freq) * 0.55 + Math.sin(t * Math.PI * 4 * freq + 0.7) * 0.25);
  }
  return out;
}

/**
 * Draws the top-down sliding Synth Studio drawer controlled by `desk.studio@1` or F8.
 */
export function drawSynthStudioDrawer(
  ctx: BijouContext,
  width: number,
  maxRows: number,
  state: SynthStudioState,
): Surface | undefined {
  const visibleRows = studioVisibleHeight(maxRows, state);
  if (visibleRows <= 1 || width < 16) return undefined;

  const primary = ctx.surface('primary');
  const bg = primary.bg ?? (state.light ? '#F5F2EB' : '#1E2228');
  const accent = ctx.semantic('accent').hex;
  const muted = ctx.surface('muted').hex;

  const t = state.telemetry;
  const bpm = t?.bpm ?? 64;
  const beats = state.elapsed * (bpm / 60);
  const bar = Math.floor(beats / 4) + 1;
  const beat = (Math.floor(beats) % 4) + 1;
  const stepTick = Math.floor(beats * 4);
  const orb = ORBITAL_PHASES[Math.floor(beats) % ORBITAL_PHASES.length] ?? '◐';
  const chord = CHORDS[(bar - 1) % CHORDS.length] ?? 'Dm9';
  const status = state.customTrackPlaying
    ? (state.looping ? 'LOOPING' : 'TRACK PLAYING')
    : state.composing
      ? 'COMPOSING'
      : state.ambientActive
        ? 'BGM PLAYING'
        : 'PAUSED';

  const innerW = Math.max(12, width - 2);
  const innerH = Math.max(2, visibleRows - 2);
  const body = createSurface(innerW, innerH);
  body.fill({ char: ' ', bg });

  const header = ` ${orb} ${state.spec.activeTrackName}  ·  ${status}  ·  ${bpm.toFixed(0)} BPM  ·  BAR ${String(bar).padStart(2, '0')}:${beat}  ·  ${chord}`;
  body.blit(stringToSurface(header.slice(0, innerW), innerW, 1), 0, 0);

  const activeAudio = state.ambientActive || Boolean(state.customTrackPlaying);
  let rowCursor = 1;
  if (state.spec.showWaveform && innerH >= 5) {
    const reserveForTracks = state.spec.showTracks && innerH >= 9 ? 3 : 0;
    const reserveForMeters = state.spec.showMeters && innerH >= 7 ? 1 : 0;
    const waveH = Math.max(3, innerH - 1 - reserveForTracks - reserveForMeters);
    const samples = activeAudio
      ? (t && t.samples.length > 0 ? t.samples : fallbackWave(state.elapsed, bpm))
      : new Array<number>(16).fill(0);
    const wave = drawBrailleWaveform(innerW, waveH, samples, {
      fg: accent,
      axisFg: muted,
      bg,
      showAxis: true,
    });
    body.blit(wave, 0, rowCursor);
    rowCursor += waveH;
  }

  if (state.spec.showTracks && rowCursor + 2 <= innerH) {
    const waveNames = ['Sine', 'Triangle', 'WarmSaw', 'Pulse', 'FmBell', 'SubReese', 'Kick', 'Snare', 'Hat', 'Rim'];
    const seqW = Math.max(8, Math.min(16, innerW - 42));
    const tracks = state.patches && state.patches.length > 0
      ? state.patches.slice(0, 3).map((p, idx) => {
        const name = waveNames[p.waveform] ?? 'Synth';
        const level = idx === 0 ? (t?.bassWeight ?? 0.85) : idx === 1 ? (t?.space ?? 0.8) : (t?.intensity ?? 0.65);
        return `CH ${idx} · ${name.padEnd(8)} ${String(Math.round(p.cutoffHz)).padStart(4)}Hz  ${meterBar(level, 6)}  ${stepPatternBar(stepTick, idx, seqW)}`;
      })
      : [
        `CH 0 · SubReese  280Hz  ${meterBar(t?.bassWeight ?? 0.85, 6)}  ${stepPatternBar(stepTick, 0, seqW)}`,
        `CH 1 · Triangle 1100Hz  ${meterBar(t?.space ?? 0.80, 6)}  ${stepPatternBar(stepTick, 1, seqW)}`,
        `CH 2 · FmBell   2800Hz  ${meterBar(t?.intensity ?? 0.65, 6)}  ${stepPatternBar(stepTick, 2, seqW)}`,
      ];
    for (const line of tracks) {
      if (rowCursor >= innerH - (state.spec.showMeters ? 1 : 0)) break;
      body.blit(stringToSurface(line.slice(0, innerW), innerW, 1), 1, rowCursor);
      rowCursor += 1;
    }
  }

  if (state.spec.showMeters && rowCursor < innerH) {
    const barW = Math.max(4, Math.min(10, Math.floor((innerW - 44) / 4)));
    const meters = [
      `BASS ${meterBar(t?.bassWeight ?? 0.85, barW)}`,
      `SPACE ${meterBar(t?.space ?? 0.80, barW)}`,
      `BRIGHT ${meterBar(t?.brightness ?? 0.35, barW)}`,
      `TENSION ${meterBar(t?.tension ?? 0.25, barW)}`,
    ].join('  ');
    body.blit(stringToSurface(meters.slice(0, innerW), innerW, 1), 1, innerH - 1);
  }

  return boxSurface(body, {
    ctx,
    title: `${state.spec.title} · Space: ${state.customTrackPlaying ? 'Stop track' : 'Play/Pause'} · F8: Close`,
    width,
  });
}
