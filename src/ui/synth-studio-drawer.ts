import { button, click, component, label, tui } from '../blocks/view.js';
import { clipToWidth, sanitizePlainTerminalText, boxSurface, createSurface, stringToSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';
import type { AmbientSettings, AmbientTelemetry } from '../node-ambient.js';
import { drawBrailleWaveformBlock } from './braille-waveform.js';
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
  readonly focused?: boolean;
  readonly mixer?: number;
  readonly mix?: Partial<AmbientSettings>;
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

export interface StudioBodyLayout {
  readonly visibleRows: number;
  readonly innerH: number;
  readonly waveformHeight: number;
  readonly trackRowStart: number;
  readonly trackRowLimit: number;
  readonly metersRow: number | undefined;
  readonly mixerRow: number | undefined;
}

export function studioBodyLayout(width: number, maxRows: number, state: SynthStudioState): StudioBodyLayout | undefined {
  const visibleRows = studioVisibleHeight(maxRows, state);
  if (visibleRows <= 1 || width < 16) return undefined;
  const innerH = Math.max(1, visibleRows - 2);
  let rowCursor = 1;
  let waveformHeight = 0;
  if (state.spec.showWaveform && innerH >= 5) {
    const reserveForTracks = state.spec.showTracks && innerH >= 9 ? 3 : 0;
    const reserveForMeters = state.spec.showMeters && innerH >= 7 ? 1 : 0;
    waveformHeight = Math.max(3, innerH - 1 - reserveForTracks - reserveForMeters);
    rowCursor += waveformHeight;
  }
  const trackRowStart = rowCursor;
  const trackRowLimit = innerH - (state.spec.showMeters ? 1 : 0);
  if (state.spec.showTracks && rowCursor + 2 <= innerH) {
    const trackCount = state.customTrackPlaying && state.patches?.length
      ? Math.min(3, state.patches.length) : 3;
    const drawnTracks = Math.max(0, Math.min(trackCount, trackRowLimit - rowCursor));
    rowCursor += drawnTracks;
  }
  const metersRow = state.spec.showMeters && rowCursor < innerH ? innerH - 1 : undefined;
  const mixerRow = metersRow !== undefined && !state.customTrackPlaying && width >= 28
    ? metersRow + 1
    : undefined;
  return { visibleRows, innerH, waveformHeight, trackRowStart, trackRowLimit, metersRow, mixerRow };
}

export const controls = [
  { field: 'bassWeight', label: 'BASS', initial: 0.85 },
  { field: 'space', label: 'SPACE', initial: 0.80 },
  { field: 'brightness', label: 'BRIGHT', initial: 0.35 },
  { field: 'tension', label: 'TENSION', initial: 0.25 },
] as const;

export function mixerLayout(width: number) {
  const span = Math.floor((width - 4) / controls.length);
  return controls.map(({ label }, index) => {
    const left = 2 + span * index;
    const caption = span >= 13 ? label : label.slice(0, 1);
    const start = left + caption.length + 2;
    const size = Math.max(1, span - caption.length - 3);
    return { left, caption, start, size };
  });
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
  return '━'.repeat(filled) + '─'.repeat(Math.max(0, width - filled));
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
export const drawSynthStudioDrawerBlock = component('SynthStudio', 'panel', 'Expose transport, track telemetry, waveform and mixer controls.',
  (m,
    ctx: BijouContext,
    width: number,
    maxRows: number,
    state: SynthStudioState, inset: number = 0,
  ): Surface | undefined => {
    const layout = studioBodyLayout(width, maxRows, state);
    if (layout === undefined) return undefined;

    const primary = ctx.surface('secondary');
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
    const innerH = layout.innerH;
    const body = createSurface(innerW, innerH);
    body.fill({ char: ' ', fg: primary.hex, bg });
    function paint(x: number, y: number, text: string, color = primary.hex, limit = innerW - x) {
      if (limit <= 0 || x >= innerW || y >= innerH) return;
      const row = stringToSurface(clipToWidth(sanitizePlainTerminalText(text), limit), limit, 1);
      row.fill({ char: ' ', fg: color, bg }, 0, 0, limit, 1, { fg: true, bg: true });
      body.blit(row, x, y);
    }
    const transport = state.customTrackPlaying ? '[Stop]' : state.ambientActive ? '[Pause]' : '[Play]';
    paint(1, 0, transport, accent);
    const info = `${orb} ${state.spec.activeTrackName}  ·  ${status}  ·  ${bpm.toFixed(0)} BPM`
      + (state.customTrackPlaying ? '' : `  ·  BAR ${bar}:${beat}  ·  ${chord}`);
    paint(10, 0, info, primary.hex, innerW - 15);
    if (m.node) {
      m.describe({ role: 'panel', box: [0, 0, width, layout.visibleRows], active: state.focused === true });
      const bar = m.child('Transport');
      button(bar, [1, 0.2, 9, 1.6], transport.slice(1, -1), 'studio.transport', click(inset + 3, 1), true);
      label(bar, [11, 0.2, width - 21, 1.6], state.spec.title + '    ' + info, 'accent');
      button(bar, [width - 9, 0.2, 8, 1.6], 'Close', 'studio.close', click(inset + width - 3, 1));
    }
    paint(innerW - 4, 0, '[×]', muted);

    const activeAudio = state.ambientActive || Boolean(state.customTrackPlaying);
    if (layout.waveformHeight > 0) {
      const samples = activeAudio
        ? (t && t.samples.length > 0 ? t.samples : fallbackWave(state.elapsed, bpm))
        : new Array<number>(16).fill(0);
      const wave = drawBrailleWaveformBlock(m, innerW, layout.waveformHeight, samples, {
        fg: accent,
        axisFg: muted,
        bg,
        showAxis: true,
      }, 1, 2);
      body.blit(wave, 0, 1);
    }

    let rowCursor = layout.trackRowStart;
    if (state.spec.showTracks && rowCursor + 2 <= innerH) {
      const waveNames = ['Sine', 'Triangle', 'WarmSaw', 'Pulse', 'FmBell', 'SubReese', 'Kick', 'Snare', 'Hat', 'Rim'];
      const seqW = 16;
      const spacing = ' '.repeat(Math.max(0, Math.min(5, Math.floor((innerW - 50) / seqW))));
      const pattern = (index: number) => stepPatternBar(stepTick, index, seqW).split('').join(spacing);
      const tracks = state.customTrackPlaying && state.patches?.length ? state.patches.slice(0, 3) : [
        { waveform: 5, cutoffHz: 280 }, { waveform: 1, cutoffHz: 1100 }, { waveform: 4, cutoffHz: 2800 },
      ];
      const levels = [t?.bassWeight ?? 0.85, t?.space ?? 0.80, t?.intensity ?? 0.65];
      for (const [index, patch] of tracks.entries()) {
        if (rowCursor >= layout.trackRowLimit) break;
        const name = waveNames[patch.waveform] ?? 'Synth';
        const cutoff = String(Math.round(patch.cutoffHz)).padStart(5);
        if (m.node) {
          const lane = m.child('Track');
          lane.describe({ box: [2, 0.75 + rowCursor, width - 4, 1] });
          label(lane, [0, 0, 25, 1], 'CH ' + index + '   ' + name + '   ' + cutoff + ' Hz');
          if (!state.customTrackPlaying) {
            lane.child('Level').describe({ role: 'meter', value: levels[index] ?? 0, box: [25, 0.25, 6, 0.5] });
            label(lane, [33, 0, width - 37, 1], pattern(index), 'accent');
          }
        }
        paint(1, rowCursor, `CH ${index} · ${name.padEnd(8)} ${cutoff}Hz`, primary.hex);
        if (!state.customTrackPlaying) {
          paint(26, rowCursor, meterBar(levels[index] ?? 0, 6), muted, 6);
          paint(34, rowCursor, pattern(index), accent);
        }
        rowCursor += 1;
      }
    }

    if (layout.metersRow !== undefined) {
      if (state.customTrackPlaying) {
        paint(1, layout.metersRow, state.looping ? 'Loop active  ·  Space to stop' : 'Space to stop', accent);
      } else if (layout.mixerRow !== undefined) {
        const mixer = mixerLayout(width);
        controls.forEach(({ field, initial }, index) => {
          const item = mixer[index];
          if (!item) return;
          const { left, caption, start, size } = item;
          const selected = state.focused !== false && index === (state.mixer ?? 0);
          const level = state.mix?.[field] ?? t?.[field] ?? initial;
          if (m.node && layout.mixerRow !== undefined) {
            const slider = m.child('MixerChannel');
            slider.describe({ role: 'meter', box: [left, layout.mixerRow - 0.25, start + size - left, 1.8],
              label: caption + '   ' + Math.round(level * 100) + '%', active: selected, value: level });
            for (const [name, amount, x] of [['less', -0.05, 0], ['more', 0.05, start + size - left - 3]] as const) {
              const position = Math.round(Math.max(0, Math.min(1, level + amount)) * (size - 1));
              button(slider, [x, 0, 3, 1.6], name === 'more' ? '+' : '−', 'mix.' + field + '.' + name,
                click(inset + start + position, layout.mixerRow));
            }
          }
          const filled = Math.round(level * size);
          paint(left - 1, layout.metersRow!, (selected ? '›' : ' ') + caption, selected ? accent : primary.hex, caption.length + 1);
          paint(start - 1, layout.metersRow!, '━'.repeat(filled), selected ? accent : ctx.semantic('success').hex, filled);
          paint(start - 1 + filled, layout.metersRow!, '─'.repeat(size - filled), muted, size - filled);
        });
      }
    }

    const panel = boxSurface(body, {
      ctx,
      title: state.focused === false ? `${state.spec.title} · F8: Focus` : `${state.spec.title} · Space: ${state.customTrackPlaying ? 'Stop track' : 'Play/Pause'} · F8: Close${!state.customTrackPlaying && width >= 84 ? ' · ← → Select · ↑ ↓ Adjust' : ''}`,
      width,
    });
    panel.fill({ char: ' ', bg }, 0, 0, width, panel.height, { bg: true });
    return panel;
  });
export const drawSynthStudioDrawer = tui(drawSynthStudioDrawerBlock);
