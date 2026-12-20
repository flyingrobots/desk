import { mix, stringToSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';
import { createWorkspaceSurface } from './bijou-workspace.js';
import { settingsContext } from './settings.js';

export const TITLE_FRAME_SECONDS = 1 / 15;
export const CONTOUR_BANDS = 8;

export type TitlePhase = 'boot' | 'title';

export interface TitleScreenState {
  readonly phase: TitlePhase;
  readonly elapsed: number;
  readonly error?: string | undefined;
}

const WORDMARK = [
  ' ____  _____ ____  _  __',
  '|  _ \\| ____/ ___|| |/ /',
  '| | | |  _| \\___ \\| \' / ',
  '| |_| | |___ ___) | . \\ ',
  '|____/|_____|____/|_|\\_\\',
] as const;

function bandColors(ctx: BijouContext): string[] {
  const cool = { hex: ctx.semantic('success').hex };
  const warm = { hex: ctx.semantic('accent').hex };
  const ground = { hex: ctx.surface('primary').bg ?? ctx.surface('primary').hex };
  return Array.from({ length: CONTOUR_BANDS }, (_, index) => {
    const t = index / (CONTOUR_BANDS - 1);
    const peak = t < 0.5 ? mix(cool, ground, t * 2) : mix(ground, warm, (t - 0.5) * 2);
    return peak.hex ?? ctx.surface('primary').hex;
  });
}

/** Scalar field whose isolines form the moving peaks and valleys of the D3 animated-contours sketch. */
export function contourValue(u: number, v: number, elapsed: number): number {
  const x = u * Math.PI * 6;
  const y = v * Math.PI * 4;
  return Math.sin(x + elapsed * 0.7) * Math.cos(y - elapsed * 0.45)
    + 0.45 * Math.sin((x + y) * 0.85 + elapsed * 0.9);
}

export function contourBand(value: number): number {
  const unit = (value + 1.45) / 2.9;
  const clamped = Math.max(0, Math.min(0.999, unit));
  return Math.floor(clamped * CONTOUR_BANDS);
}

export function paintContourField(ctx: BijouContext, surface: Surface, elapsed: number): void {
  const colors = bandColors(ctx);
  const { width, height } = surface;
  const sample = (x: number, y: number): string => {
    const u = width <= 1 ? 0 : x / (width - 1);
    const v = height <= 1 ? 0 : y / Math.max(1, height * 2 - 1);
    return colors[contourBand(contourValue(u, v, elapsed))] ?? colors[0] ?? ctx.surface('primary').hex;
  };
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const top = sample(x, y * 2);
      const bottom = sample(x, y * 2 + 1);
      if (top === bottom) {
        surface.set(x, y, { char: ' ', fg: top, bg: top }, { char: true, fg: true, bg: true });
      } else {
        surface.set(x, y, { char: '▀', fg: top, bg: bottom }, { char: true, fg: true, bg: true });
      }
    }
  }
}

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

export function drawTitleScreen(ctx: BijouContext, columns: number, rows: number, state: TitleScreenState): Surface {
  const themed = settingsContext(ctx, false);
  const screen = createWorkspaceSurface(themed, columns, rows);
  paintContourField(themed, screen, state.elapsed);
  const ink = themed.surface('primary').hex;
  const plate = themed.surface('elevated').bg ?? themed.surface('primary').bg ?? ink;
  const muted = themed.semantic('muted').hex;
  const accent = themed.semantic('accent').hex;
  const markTop = Math.max(1, Math.floor(rows / 2) - 5);
  if (columns >= 28 && rows >= 12) {
    for (const [index, line] of WORDMARK.entries()) {
      paintCentered(screen, markTop + index, line, accent, plate);
    }
  } else {
    paintCentered(screen, Math.max(0, Math.floor(rows / 2) - 1), 'DESK', accent, plate);
  }
  const nameRow = Math.min(rows - 3, markTop + (columns >= 28 && rows >= 12 ? WORDMARK.length + 1 : 1));
  paintCentered(screen, nameRow, 'DESK', ink, plate);
  const cueRow = Math.min(rows - 2, nameRow + 1);
  if (state.error !== undefined) {
    paintCentered(screen, cueRow, state.error.slice(0, Math.max(8, columns - 4)), themed.semantic('error').hex, plate);
  } else if (state.phase === 'boot') {
    paintCentered(screen, cueRow, 'Booting', muted, plate);
  } else {
    paintCentered(screen, cueRow, 'Press Enter', ink, plate);
  }
  return screen;
}
