import { clipToWidth, stringToSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';
import { component, key } from '../blocks/view.js';

const forms = [
  ['#440154', '#31688e', '#35b779', '#fde725'],
  ['#2d0b59', '#932667', '#ed6925', '#fcffa4'],
  ['#3b0f70', '#982d80', '#ed6872', '#fcfdbf'],
  ['#0d0887', '#9c179e', '#ed7953', '#f0f921'],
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

// The presentation graph stores the turn. Derive the same targets again
// after a face change without sampling randomness in either painter.
function target(id: string, turn: number) {
  const seed = family(id);
  const phase = seed * 1.61 + turn * 2.4;
  const reach = turn === 0 ? 0 : 23 + 2 * Math.sin(turn * 7 + seed);
  const shift = Math.max(0, turn - 1);
  return {
    form: (seed + shift) % 4, palette: (seed + shift * 3) % 4,
    x: reach * Math.cos(phase), y: reach * Math.sin(phase),
  };
}

function ease(t: number) {
  const v = Math.min(1, Math.max(0, t));
  return v < 0.5 ? 4 * v ** 3 : 1 - 4 * (1 - v) ** 3;
}

function elastic(t: number) {
  if (t <= 0) return 0;
  if (t >= 1) return 1;
  const envelope = (2 ** (-10 * t) - 1 / 1024) / (1 - 1 / 1024);
  return 1 - envelope * Math.cos(t * Math.PI * 2 / 0.3);
}

// Packed sRGB fits exactly in one shader f32. Interpolate channels separately.
function blend(a: number, b: number, t: number) {
  let rgb = 0;
  for (const shift of [16, 8, 0]) {
    rgb |= Math.round(((a >> shift) & 255) * (1 - t) + ((b >> shift) & 255) * t) << shift;
  }
  return rgb;
}

function shade(palette: number, i: number) {
  const ramp = forms[palette]!;
  const j = Math.min(2, Math.floor(i / 3));
  return blend(parseInt(ramp[j]!.slice(1), 16), parseInt(ramp[j + 1]!.slice(1), 16), i / 3 - j);
}

export function portraitLayers(id: string, turn: number, ms: number) {
  const a = target(id, Math.max(0, turn - 1));
  const b = target(id, turn);
  return Array.from({ length: 10 }, (_, i) => {
    const k = elastic((ms - i * 20) / 1000);
    const tint = ease((ms - i * 25) / 500);
    return {
      radius: 150 - 15 * i,
      x: i === 0 ? 0 : i * (a.x * (1 - k) + b.x * k),
      y: i === 0 ? 0 : i * (a.y * (1 - k) + b.y * k),
      color: blend(shade(a.palette, i), shade(b.palette, i), tint),
      morph: ease((ms - 500 - i * 25) / 500),
    };
  });
}

// Keep the anchor fixed and zoom out only when a spring overshoot would
// cross the edge. Both faces use the same orthographic view.
function extent(layers: ReturnType<typeof portraitLayers>) {
  return Math.max(236, ...layers.map(l => Math.max(Math.abs(l.x), Math.abs(l.y)) + l.radius + 5));
}

function hex(color: number) {
  return '#' + color.toString(16).padStart(6, '0');
}

function radius(angle: number, form: number) {
  const x = Math.abs(Math.cos(angle));
  const y = Math.abs(Math.sin(angle));
  switch (form) {
    case 0: return Math.min(1 / Math.max(x, y), 0.33 / Math.min(x, y));
    case 1: return 1;
    case 2: return 1 / (x + y);
    default: return 1 / Math.max(x, y);
  }
}

function contours(surface: Surface, left: number, height: number, from: number, to: number,
  layers: ReturnType<typeof portraitLayers>) {
  const size = height * 2;
  const half = extent(layers);
  const masks = new Uint8Array(size * height);
  const colors = new Uint32Array(masks.length);
  // Decimate outlines on the cell grid so there is space between contours.
  for (const i of height >= 12 ? [0, 2, 4, 6, 8] : [0, 3, 6]) {
    const layer = layers[i]!;
    for (let step = 0; step < 240; step++) {
      const a = Math.PI * step / 120;
      const r = (radius(a, from) * (1 - layer.morph) + radius(a, to) * layer.morph) * layer.radius;
      const x = Math.floor(size * (1 + (layer.x + r * Math.cos(a)) / half));
      const y = Math.floor(size * (1 + (layer.y + r * Math.sin(a)) / half));
      if (x < 0 || x >= size * 2 || y < 0 || y >= size * 2) continue;
      const index = Math.floor(y / 4) * size + Math.floor(x / 2);
      masks[index] = masks[index]! | dots[x % 2]![y % 4]!;
      // Dots cover only a fraction of each cell. Lift the darkest inks.
      colors[index] = blend(layer.color, 0xffffff, 0.36 * (1 - i / 10));
    }
  }
  masks.forEach((mask, i) => {
    if (mask) surface.set(left + i % size, 3 + Math.floor(i / size), {
      char: String.fromCodePoint(0x2800 + mask), fg: hex(colors[i]!),
    }, { char: true, fg: true });
  });
}

export const kittenPortrait = component('KittenPortrait', 'section', 'Show a Kitten and its observed floor activity.',
  (m, ctx: BijouContext, surface: Surface, x: number, width: number, height: number,
    id: string, name: string, status: string, index: number, pose?: Pose) => {
    const turn = pose?.turn ?? 0;
    const form = target(id, turn).form;
    const from = target(id, Math.max(0, turn - 1)).form;
    const progress = pose?.progress ?? 1;
    const layers = portraitLayers(id, turn, progress * 1225);
    const final = portraitLayers(id, turn, 1225);
    const left = x + Math.floor(width / 2) - height;
    contours(surface, left, height, from, form, layers);
    const command = 'portrait.' + id;
    m.bind(command, [key(String(index + 1))]);
    m.child('Form').describe({ role: 'portrait', identity: id, label: name + ' · ' + status, command,
      box: [left, 3, 2 * height, height], value: form, samples: [from, progress, final[1]!.x, final[1]!.y, extent(layers)],
      points: layers.map(({ x, y, morph, color }, i) => [x, y, morph, color, final[i]!.color]),
      palette: [hex(layers[6]!.color)] });
    const caption = clipToWidth(name + ' · ' + status, width - 1);
    const col = x + Math.floor((width - caption.length) / 2);
    const color = hex(layers[7]!.color);
    const top = height + 3;
    const row = stringToSurface(caption, caption.length, 1);
    row.fill({ char: ' ', fg: color, bg: ctx.surface('primary').bg }, 0, 0, caption.length, 1, { fg: true, bg: true });
    surface.blit(row, col, top);
    m.child('Label').describe({ role: 'text', box: [col, top, caption.length, 1.1], label: caption, color });
  });
