import { component, tui } from '../blocks/view.js';
import { createSurface, type Surface } from '@flyingrobots/bijou';

// Braille dot bitmask indexed by [col (0..1)][row (0..3)]
const BRAILLE_DOTS: readonly [readonly number[], readonly number[]] = [
  [0x01, 0x02, 0x04, 0x40],
  [0x08, 0x10, 0x20, 0x80],
];

export interface BrailleWaveformOptions {
  readonly fg: string;
  readonly axisFg?: string;
  readonly bg?: string;
  readonly showAxis?: boolean;
}

function sampleAt(samples: readonly number[], t: number): number {
  if (samples.length === 0) return 0;
  if (samples.length === 1) return Math.max(-1, Math.min(1, samples[0] ?? 0));
  const scaled = Math.max(0, Math.min(1, t)) * (samples.length - 1);
  const idx = Math.floor(scaled);
  const frac = scaled - idx;
  const a = samples[idx] ?? 0;
  const b = samples[Math.min(samples.length - 1, idx + 1)] ?? a;
  const interp = a + (b - a) * frac;
  return Number.isFinite(interp) ? Math.max(-1, Math.min(1, interp)) : 0;
}

/**
 * Renders a continuous Braille oscilloscope waveform into a Bijou Surface.
 * Each character cell provides a 2x4 subpixel Braille grid.
 */
export const drawBrailleWaveformBlock = component('Waveform', 'data', 'Trace a bounded oscilloscope signal.',
  (m,
    width: number,
    height: number,
    samples: readonly number[],
    options: BrailleWaveformOptions, x: number = 0, y: number = 0,
  ): Surface => {
    const safeWidth = Math.max(1, width);
    const safeHeight = Math.max(1, height);
    const surface = createSurface(safeWidth, safeHeight);
    if (m.node) {
      const count = Math.max(2, Math.min(safeWidth * 4, 768));
      m.describe({ role: 'wave', color: options.fg, box: [x, y, width, height],
        samples: Array.from({ length: count }, (_, i) => sampleAt(samples, i / (count - 1))) });
    }
    const dotWidth = safeWidth * 2;
    const dotHeight = safeHeight * 4;
    const midY = (dotHeight - 1) / 2;

    const masks = new Uint8Array(safeWidth * safeHeight);
    const axisRow = Math.floor(midY / 4);
    const axisDotRow = Math.floor(midY) % 4;
    const showAxis = options.showAxis ?? true;

    let prevY = Math.round(midY - sampleAt(samples, 0) * midY);
    for (let dx = 0; dx < dotWidth; dx += 1) {
      const t = dotWidth <= 1 ? 0 : dx / (dotWidth - 1);
      const val = sampleAt(samples, t);
      const currY = Math.max(0, Math.min(dotHeight - 1, Math.round(midY - val * midY)));
      const lo = Math.min(prevY, currY);
      const hi = Math.max(prevY, currY);
      const cellX = Math.floor(dx / 2);
      const subX = dx % 2;
      const colBits = BRAILLE_DOTS[subX];
      if (colBits !== undefined) {
        for (let dy = lo; dy <= hi; dy += 1) {
          const cellY = Math.floor(dy / 4);
          const subY = dy % 4;
          const bit = colBits[subY] ?? 0;
          const cellIdx = cellY * safeWidth + cellX;
          masks[cellIdx] = (masks[cellIdx] ?? 0) | bit;
        }
      }
      prevY = currY;
    }

    const fg = options.fg;
    const axisFg = options.axisFg ?? options.fg;
    const bgOpts = options.bg !== undefined ? { bg: options.bg, bgRGB: undefined } : {};

    for (let y = 0; y < safeHeight; y += 1) {
      for (let x = 0; x < safeWidth; x += 1) {
        let mask = masks[y * safeWidth + x] ?? 0;
        const isAxisOnly = mask === 0 && showAxis && y === axisRow;
        if (isAxisOnly) {
          const leftBit = BRAILLE_DOTS[0][axisDotRow] ?? 0;
          const rightBit = BRAILLE_DOTS[1][axisDotRow] ?? 0;
          mask = x % 2 === 0 ? leftBit : rightBit;
        }
        if (mask !== 0) {
          surface.set(x, y, {
            char: String.fromCharCode(0x2800 + mask),
            fg: isAxisOnly ? axisFg : fg,
            ...bgOpts,
          });
        } else if (options.bg !== undefined) {
          surface.set(x, y, { char: ' ', ...bgOpts });
        }
      }
    }

    return surface;
  });
export const drawBrailleWaveform = tui(drawBrailleWaveformBlock);
