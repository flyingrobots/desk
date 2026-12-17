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
export function paintStarfield(ctx: BijouContext, surface: Surface, elapsed: number): void {
  const { width, height } = surface;
  const count = Math.max(12, Math.ceil((width * height) / 20));
  const dots = new Map<number, { mask: number; depth: number }>();
  const flight = elapsed / FLIGHT_SECONDS;
  for (const star of stars.slice(0, count)) {
    const phase = (star.phase + flight) % 1;
    const depth = 1 - phase * (1 - NEAR_PLANE);
    const x = Math.floor((0.5 + star.x / depth) * width * 2);
    const y = Math.floor((0.5 + star.y / depth) * height * 4);
    if (x < 0 || x >= width * 2 || y < 0 || y >= height * 4) continue;

    const bit = BRAILLE_DOTS[(y % 4) * 2 + x % 2] ?? 0;
    const index = Math.floor(y / 4) * width + Math.floor(x / 2);
    const previous = dots.get(index);
    dots.set(index, {
      mask: (previous?.mask ?? 0) | bit,
      depth: Math.min(previous?.depth ?? 1, depth),
    });
  }

  const faint = ctx.border('muted').hex;
  const near = ctx.semantic('muted').hex;
  for (const [index, { mask, depth }] of dots) {
    surface.set(index % width, Math.floor(index / width), {
      char: String.fromCharCode(0x2800 + mask),
      fg: depth > 0.65 ? faint : near,
    }, { char: true, fg: true });
  }
}
