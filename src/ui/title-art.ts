import type { Surface } from '@flyingrobots/bijou';
import { component } from '../blocks/view.js';

const dyes = ['#d55041', '#ea934a', '#d5b148', '#8caa74', '#40958c', '#46729b', '#835884', '#be526f'];
const fract = (x: number): number => x - Math.floor(x);

function interference(x: number, y: number, t: number): string {
  const focus = 0.29 + 0.05 * Math.sin(t * 0.6);
  const wave = (dx: number): number => Math.floor(Math.hypot(dx, y) * 15 - t * 1.2);
  return (wave(x + focus) + wave(x - focus)) % 2 ? '#ede3cc' : '#202535';
}

function atlas(x: number, y: number, t: number): string {
  const turn = Math.atan2(y, x) / (2 * Math.PI);
  const depth = Math.log2(Math.max(0.001, Math.hypot(x, y))) - t * 0.09;
  const u = depth - 2 * turn;
  const v = turn + 0.12 * depth;
  if (Math.abs(fract(u + 0.09 * Math.sin(v * 6 * Math.PI)) - 0.5) < 0.07) return '#369591';
  if (fract(v * 8) < 0.08 || fract(u) < 0.06) return '#edbc79';
  return fract(u * 5) < 0.22 || fract(v * 40) < 0.22 ? '#547173' : '#132f39';
}

function discs(x: number, y: number, t: number): string {
  const column = Math.round(x * 6);
  const dx = x * 6 - column;
  const dy = (Math.abs(y) - 0.25) * 6;
  const shadow = Math.hypot(dx, dy) < 0.47;
  for (const i of [column, column + Math.sign(dx)]) {
    const angle = i * 0.58 + t * 0.48;
    if (Math.hypot(x * 6 - i - 0.22 * Math.cos(angle), dy - 0.22 * Math.sin(angle)) < 0.46) {
      return dyes[(i % 8 + 8) % 8] ?? '#d55041';
    }
  }
  if (y < 0) return shadow ? '#978e83' : '#f3ebd8';
  return shadow ? '#504d51' : '#1c1c24';
}

function turbulence(x: number, y: number, t: number): string {
  const i = Math.round(x * 4);
  const j = Math.round(y * 4);
  const grain = fract(Math.sin(x * 731 + y * 413) * 43758);
  const radius = Math.hypot(x * 4 - i, y * 4 - j) + 0.13 * (grain - 0.5);
  if (radius > 0.46) return '#d63851';
  if (radius > 0.4) return '#fba964';
  const phase = Math.sin(i * 17 + j * 7 + t * 0.8);
  if (radius < 0.23 + phase * 0.13) return '#ffe8ac';
  return phase > 0 ? '#442044' : '#374e8c';
}

export const paintPrint = component('TitlePrint', 'section', 'Rotate through animated prints.',
  (m, surface: Surface, scene: number, time: number): void => {
    const { width, height } = surface;
    const scale = Math.max(1, Math.min(width, height * 2));
    const sample = scene === 1 ? interference : scene === 2 ? atlas : scene === 3 ? discs : turbulence;
    m.describe({ role: 'title-art', samples: [scene], value: time, palette: dyes });
    for (let row = 0; row < height; row++) {
      const y = (row * 2 + 0.5 - height) / scale;
      for (let col = 0; col < width; col++) {
        const x = (col + 0.5 - width / 2) / scale;
        surface.set(col, row, {
          char: '▀', fg: sample(x, y, time), bg: sample(x, y + 1 / scale, time),
        }, { char: true, fg: true, bg: true });
      }
    }
  });
