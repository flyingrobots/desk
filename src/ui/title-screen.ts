import { paintPrint } from './title-art.js';
import { enterDesk } from '../blocks/shortcuts.js';
import { component, tui } from '../blocks/view.js';
import { welcome } from '../blocks/shell.js';
import { mix, stringToSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';
import { layoutRasterText, rasterTextSurface } from '@flyingrobots/bijou-tui';
import { createWorkspaceSurface } from './bijou-workspace.js';
import { DESK_WORDMARK_FONT } from './desk-wordmark-font.js';
import { settingsContext } from './settings.js';

export const TITLE_FRAME_SECONDS = 1 / 15;
export const CONTOUR_LEVELS = 5;

const BRAILLE_MASKS = [1, 8, 2, 16, 4, 32, 64, 128] as const;
const SLIDE_RATE = 0.42;

export type TitlePhase = 'boot' | 'title';

export interface TitleScreenState {
  readonly phase: TitlePhase;
  readonly elapsed: number;
  readonly error?: string | undefined;
}

function ramp(ctx: BijouContext): string[] {
  return [
    ctx.semantic('success').hex,
    ctx.semantic('accent').hex,
    ctx.semantic('warning').hex,
    ctx.semantic('error').hex,
    ctx.semantic('muted').hex,
  ];
}

function wrapIndex(index: number, size: number): number {
  return ((index % size) + size) % size;
}

/** Two diagonal sine waves multiply into a tiled height field. */
export function contourValue(a: number, b: number): number {
  return Math.sin(a + b) * Math.sin(a - b);
}

function sampleField(width: number, height: number): Float32Array {
  const field = new Float32Array((width + 1) * (2 * height + 1));
  const scale = 9 / Math.max(1, Math.max(width, height * 2));
  for (let y = 0; y <= 2 * height; y++) {
    for (let x = 0; x <= width; x++) {
      field[y * (width + 1) + x] = contourValue((x - width / 2) * scale, (y - height) * scale);
    }
  }
  return field;
}

function contour(
  data: Float32Array,
  width: number,
  level: number,
  segment: (x: number, y: number, u: number, v: number) => void,
): void {
  const height = data.length / width - 1;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width - 1; x++) {
      const i = y * width + x;
      const a = (data[i] ?? 0) - level;
      const b = (data[i + 1] ?? 0) - level;
      const c = (data[i + width + 1] ?? 0) - level;
      const d = (data[i + width] ?? 0) - level;
      const top = (a >= 0) !== (b >= 0);
      const right = (b >= 0) !== (c >= 0);
      const bottom = (c >= 0) !== (d >= 0);
      const left = (d >= 0) !== (a >= 0);
      if (!top && !right && !bottom) continue;
      const u = x + a / (a - b);
      const v = y + b / (b - c);
      const p = x + d / (d - c);
      const q = y + a / (a - d);
      if (top && bottom && right) {
        if (a * c > b * d) {
          segment(u, y, x + 1, v);
          segment(p, y + 1, x, q);
        } else {
          segment(u, y, x, q);
          segment(p, y + 1, x + 1, v);
        }
      } else if (top) {
        if (right) segment(u, y, x + 1, v);
        else if (bottom) segment(u, y, p, y + 1);
        else segment(u, y, x, q);
      } else if (left) {
        if (right) segment(x, q, x + 1, v);
        else segment(x, q, p, y + 1);
      } else {
        segment(x + 1, v, p, y + 1);
      }
    }
  }
}

function paintIsolines(
  surface: Surface,
  field: Float32Array,
  colors: readonly string[],
  slide: number,
  cycle: number,
): void {
  const { width, height } = surface;
  const bits = new Uint8Array(width * height);
  const inks = new Array<string>(width * height);
  const dot = (x: number, y: number, color: string): void => {
    const px = Math.round(x);
    const py = Math.round(y);
    if (px < 0 || py < 0 || px >= width * 2 || py >= height * 4) return;
    const index = (py >> 2) * width + (px >> 1);
    bits[index] = (bits[index] ?? 0) | (BRAILLE_MASKS[(py & 3) * 2 + (px & 1)] ?? 0);
    inks[index] = color;
  };
  const line = (x: number, y: number, u: number, v: number, color: string): void => {
    const steps = Math.ceil(Math.max(Math.abs(u - x), Math.abs(v - y))) || 1;
    for (let step = 0; step <= steps; step++) {
      dot(x + (u - x) * step / steps, y + (v - y) * step / steps, color);
    }
  };
  for (let level = -CONTOUR_LEVELS; level < CONTOUR_LEVELS; level++) {
    const hue = colors[wrapIndex(level + 10 - cycle, CONTOUR_LEVELS)] ?? colors[0] ?? '#ffffff';
    contour(field, width + 1, (level + slide) / CONTOUR_LEVELS, (x, y, u, v) => {
      line(x * 2, y * 2, u * 2, v * 2, hue);
    });
  }
  for (let index = 0; index < bits.length; index++) {
    const mask = bits[index] ?? 0;
    if (mask === 0) continue;
    const x = index % width;
    const y = Math.floor(index / width);
    const cell = surface.get(x, y);
    surface.set(x, y, {
      char: String.fromCharCode(0x2800 + mask),
      fg: inks[index] ?? cell.fg,
      bg: cell.bg,
    }, { char: true, fg: true, bg: true });
  }
}

export const paintContourFieldBlock = component('ContourField', 'section', 'Animate the contour backdrop.',
  (m, ctx: BijouContext, surface: Surface, elapsed: number): void => {
    const colors = ramp(ctx);
    const ground = ctx.surface('primary').bg ?? ctx.surface('primary').hex;
    const { width, height } = surface;
    if (width <= 0 || height <= 0) return;
    const field = sampleField(width, height);
    const slide = ((elapsed * SLIDE_RATE) % 1 + 1) % 1;
    const cycle = wrapIndex(Math.floor(elapsed * SLIDE_RATE), CONTOUR_LEVELS);
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const z = (field[(2 * y + 1) * (width + 1) + x] ?? 0) * CONTOUR_LEVELS - slide;
        const band = Math.floor(z);
        const hue = colors[wrapIndex(band + 10 - cycle, CONTOUR_LEVELS)] ?? colors[0] ?? ground;
        const amount = 0.12 + 0.55 * Math.abs(band + 0.5 + slide) / 5.5;
        const bg = mix({ hex: ground }, { hex: hue }, amount).hex ?? ground;
        surface.set(x, y, { char: ' ', fg: hue, bg }, { char: true, fg: true, bg: true });
      }
    }
    paintIsolines(surface, field, colors, slide, cycle);
    m.describe({ role: 'contours', value: cycle + slide, color: ground, palette: colors });
  });
export const paintContourField = tui(paintContourFieldBlock);

const wordmark = component('Wordmark', 'item', 'Scale the pinned Space Grotesk title to the viewport.',
  (m, screen: Surface, accent: string, plate: string): number => {
    const { width, height } = screen;
    if (width < 28 || height < 12) {
      const row = Math.max(0, Math.floor(height / 2) - 1);
      m.describe({ role: 'text', box: [Math.max(0, width / 2 - 2), row, 4, 1], label: 'DESK', color: accent });
      paintCentered(screen, row, 'DESK', accent, plate);
      return row + 1;
    }
    const markRows = Math.min(7, Math.max(5, Math.floor(height / 4)));
    const layout = layoutRasterText('DESK', DESK_WORDMARK_FONT);
    const scale = (markRows * 4) / DESK_WORDMARK_FONT.lineHeight;
    const markCols = Math.min(width - 4, Math.max(16, Math.ceil(layout.width * scale / 2) + 2));
    const mark = rasterTextSurface('DESK', DESK_WORDMARK_FONT, {
      columns: markCols,
      rows: markRows,
      renderer: { kind: 'braille' },
      fg: accent,
      bg: plate,
      fit: 'contain',
    });
    const left = Math.max(0, Math.floor((width - markCols) / 2));
    const top = Math.max(1, Math.floor(height / 2) - markRows);
    m.describe({ role: 'brand', label: 'DESK', box: [left, top, markCols, markRows], color: accent, palette: [plate] });
    screen.blit(mark, left, top);
    return top + markRows;
  });

function paintCentered(surface: Surface, row: number, text: string, fg: string, bg: string): void {
  if (row < 0 || row >= surface.height || surface.width <= 0) return;
  const clipped = text.slice(0, surface.width);
  const left = Math.max(0, Math.floor((surface.width - clipped.length) / 2));
  const plate = stringToSurface(clipped, clipped.length, 1);
  plate.fill({ char: ' ', fg, bg }, 0, 0, clipped.length, 1, { fg: true, bg: true });
  for (let index = 0; index < clipped.length; index++) {
    const char = clipped[index] ?? ' ';
    plate.set(index, 0, { char, fg, bg }, { char: true, fg: true, bg: true });
  }
  surface.blit(plate, left, row);
}

export const drawTitleScreenBlock = component('TitleScreen', 'workspace', 'Compose the boot and title views.',
  (m, ctx: BijouContext, columns: number, rows: number, state: TitleScreenState): Surface => {
    const themed = settingsContext(ctx, false);
    const screen = createWorkspaceSurface(themed, columns, rows);
    const seconds = 12;
    const scene = state.phase === 'boot' ? 0 : Math.floor(state.elapsed / seconds) % 5;
    if (scene === 0) paintContourFieldBlock(m, themed, screen, state.elapsed);
    else paintPrint(m, screen, scene, state.elapsed % seconds);
    const ink = themed.surface('primary').hex;
    const plate = themed.surface('elevated').bg ?? themed.surface('primary').bg ?? ink;
    const muted = themed.semantic('muted').hex;
    const accent = themed.semantic('accent').hex;
    const nameRow = wordmark(m, screen, accent, plate);
    const cueRow = Math.min(rows - 2, nameRow + 1);
    welcome(m, columns, cueRow, state.error ?? (state.phase === 'boot' ? 'Booting' : undefined));
    if (state.error !== undefined) {
      paintCentered(screen, cueRow, state.error.slice(0, Math.max(8, columns - 4)), themed.semantic('error').hex, plate);
    } else if (state.phase === 'boot') {
      paintCentered(screen, cueRow, 'Booting', muted, plate);
    } else {
      paintCentered(screen, cueRow, 'Press ' + enterDesk.hint, ink, plate);
    }
    return screen;
  });
export const drawTitleScreen = tui(drawTitleScreenBlock);
