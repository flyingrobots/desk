import { component, tui } from '../blocks/view.js';
import type { BijouContext, Surface } from '@flyingrobots/bijou';

export const STARFIELD_FRAME_SECONDS = 1 / 15;

const FLIGHT_SECONDS = 18;
const NEAR_PLANE = 0.18;
const BRAILLE_DOTS = [1, 8, 2, 16, 4, 32, 64, 128];

interface Star {
  readonly x: number;
  readonly y: number;
  readonly phase: number;
}

function seedStars(): Star[] {
  let seed = 0x4465736b;
  function sample(): number {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 0x100000000;
  }
  return Array.from({ length: 320 }, () => ({
    x: sample() - 0.5,
    y: sample() - 0.5,
    phase: sample(),
  }));
}

const stars = seedStars();

/** Paints a slow perspective flight, inspired by Bijou's Star Field demo. */
export const paintStarfieldBlock = component('Starfield', 'item', 'Star field based on the current display time and seed.',
  (m, ctx: BijouContext, surface: Surface, elapsed: number, seed: number = 0): void => {
    const points: [number, number, number, number, number][] = [];
    const { width, height } = surface;
    const count = Math.max(12, Math.ceil((width * height) / 20));
    const dots = new Map<number, { mask: number; depth: number; twinkle: boolean }>();
    const flight = elapsed / FLIGHT_SECONDS;
    for (const star of stars.slice(0, count)) {
      const phase = (star.phase + flight) % 1;
      const depth = 1 - phase * (1 - NEAR_PLANE);
      const x = Math.floor((0.5 + star.x / depth) * width * 2);
      const y = Math.floor((0.5 + star.y / depth) * height * 4);
      if (x < 0 || x >= width * 2 || y < 0 || y >= height * 4) continue;

      if (m.node) {
        const sparkling = star.phase < 0.07 && Math.sin(elapsed * 2.8 + star.phase * 100) > 0.84;
        points.push([0.5 + star.x / depth, 0.5 + star.y / depth, depth, Number(sparkling), 0]);
      }
      const bit = BRAILLE_DOTS[(y % 4) * 2 + x % 2] ?? 0;
      const index = Math.floor(y / 4) * width + Math.floor(x / 2);
      const previous = dots.get(index);
      dots.set(index, {
        mask: (previous?.mask ?? 0) | bit,
        depth: Math.min(previous?.depth ?? 1, depth),
        twinkle: (previous?.twinkle ?? false) || (star.phase < 0.07 && Math.sin(elapsed * 2.8 + star.phase * 100) > 0.84),
      });
    }

    const faint = ctx.border('muted').hex;
    const near = ctx.semantic('muted').hex;
    const bright = ctx.surface('primary').hex;
    for (const [index, { mask, depth, twinkle }] of dots) {
      surface.set(index % width, Math.floor(index / width), {
        char: String.fromCharCode(0x2800 + mask),
        fg: twinkle ? bright : depth > 0.65 ? faint : near,
      }, { char: true, fg: true });
    }

    if (m.node) m.describe({ role: 'stars', palette: [faint, near, bright], points });
    const interval = 23;
    const streak = Math.floor(elapsed / interval);
    const phase = (elapsed % interval - 6) / 0.75;
    if (phase < 0 || phase > 1 || width < 12 || height < 6) return;
    const offset = (Math.imul(seed ^ streak, 0x85ebca6b) >>> 0) / 0x100000000;
    const direction = (streak + seed) % 2 === 0 ? 1 : -1;
    const headX = Math.round(width * (0.1 + 0.4 * offset + phase * 0.28));
    const headY = height * (0.05 + offset * 0.08 + phase * 0.11);
    for (let tail = 5; tail >= 0; tail -= 1) {
      const position = headX - tail;
      const x = direction > 0 ? position : width - position - 1;
      const y = Math.round(headY - tail * 0.38);
      if (x < 0 || x >= width || y < 0 || y >= height) continue;
      if (m.node) points.push([x / width, y / height, tail / 5, Number(tail === 0), 1]);
      surface.set(x, y, {
        char: tail === 0 ? '✦' : tail < 3 ? '⠒' : '⠂',
        fg: tail === 0 ? bright : tail < 3 ? near : faint,
      }, { char: true, fg: true });
    }
  });
export const paintStarfield = tui(paintStarfieldBlock);
