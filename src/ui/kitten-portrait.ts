import { clipToWidth, stringToSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';
import { component, key } from '../blocks/view.js';

const forms = [
  ['#134f53', '#15a998', '#50e3b5', '#bcffe0'],
  ['#853324', '#eb6533', '#ffac67', '#ffedb7'],
  ['#463582', '#795bdb', '#b39aff', '#f4deff'],
  ['#17497f', '#148dcc', '#5adaff', '#c9f6ff'],
] as const;

function family(id: string) {
  switch (id) {
    case 'agy': return 0;
    case 'codex': return 1;
    case 'local': return 2;
    case 'grok': return 3;
    default: return [...id].reduce((n, c) => (31 * n + c.charCodeAt(0)) % forms.length, 0);
  }
}

export function portraitColor(id: string) {
  return forms[family(id)]![2];
}

export interface Pose {
  readonly turn: number;
  readonly progress: number;
}

const dots = [[1, 2, 4, 64], [8, 16, 32, 128]] as const;

// A unit step with zero starting velocity. Clamp the final sample to
// eliminate residual displacement after the last presentation frame.
function spring(time: number) {
  if (time >= 1) return 1;
  const t = Math.max(0, time);
  return 1 - Math.exp(-6 * t) * (Math.cos(16 * t) + 0.375 * Math.sin(16 * t));
}

function radius(angle: number, form: number) {
  const x = Math.abs(Math.cos(angle));
  const y = Math.abs(Math.sin(angle));
  switch (form) {
    case 0: return 0.76 + 0.07 * Math.cos(3 * angle);
    case 1: return 0.69 / Math.hypot(x ** 3, y ** 3) ** (1 / 3);
    case 2: return 0.76 + 0.095 * Math.cos(6 * angle);
    default: return 0.9 / (x + y);
  }
}

function contours(surface: Surface, left: number, height: number, from: number, to: number, progress: number) {
  const size = height * 2;
  const masks = new Uint8Array(size * height);
  const colors = new Uint8Array(masks.length);
  const rings = height < 6 ? 2 : 3;
  for (let ring = 0; ring < rings; ring++) {
    const depth = ring / rings;
    const k = spring((progress - 0.18 * depth) / 0.82);
    const bend = Math.sin(k * Math.PI) * (0.09 + depth * 0.28);
    for (let step = 0; step < 160; step++) {
      const a = Math.PI * step / 80;
      const r = (radius(a, from) * (1 - k) + radius(a, to) * k) * (1 - depth);
      const x = Math.floor(size * (1 + r * Math.cos(a + bend) + bend * 0.5));
      const y = Math.floor(size * (1 + r * Math.sin(a + bend) - bend * 0.3));
      if (x < 0 || x >= size * 2 || y < 0 || y >= size * 2) continue;
      const index = Math.floor(y / 4) * size + Math.floor(x / 2);
      masks[index] = masks[index]! | dots[x % 2]![y % 4]!;
      colors[index] = ring + 1;
    }
  }
  const palette = forms[progress < 0.12 ? from : to]!;
  masks.forEach((mask, i) => {
    if (mask) surface.set(left + i % size, 3 + Math.floor(i / size), {
      char: String.fromCodePoint(0x2800 + mask), fg: palette[colors[i]!]!,
    }, { char: true, fg: true });
  });
}

export const kittenPortrait = component('KittenPortrait', 'section', 'Show a Kitten and its observed floor activity.',
  (m, ctx: BijouContext, surface: Surface, x: number, width: number, height: number,
    id: string, name: string, status: string, index: number, pose?: Pose) => {
    const form = (family(id) + (pose?.turn ?? 0)) % forms.length;
    const from = pose ? (form + forms.length - 1) % forms.length : form;
    const palette = forms[form]!;
    const progress = pose?.progress ?? 1;
    const y = 3;
    const size = height * 2;
    const bg = ctx.surface('primary').bg;
    contours(surface, x, height, from, form, progress);
    const command = 'portrait.' + id;
    m.bind(command, [key(String(index + 1))]);
    m.child('Form').describe({ role: 'portrait', identity: id, label: name + ' · ' + status, command,
      box: [x, y, size, height], palette: [...forms[from]!, ...palette], value: form, samples: [from, progress] });
    const left = x + size + 1;
    const cells = width - size - 1;
    for (const [index, value] of [name, status].entries()) {
      const top = y + Math.floor(height / 2) - 1 + index;
      const text = clipToWidth(value, cells);
      const color = index ? ctx.surface('secondary').hex : palette[2];
      const row = stringToSurface(text, cells, 1);
      row.fill({ char: ' ', fg: color, bg }, 0, 0, cells, 1, { fg: true, bg: true });
      surface.blit(row, left, top);
      m.child('Label').describe({ role: 'text', box: [left, top, cells, 1.1], label: text, color });
    }
  });
