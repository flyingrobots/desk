import { component, label as line, button, key, tui } from '../blocks/view.js';
import {
  boxSurface, createSurface, parseAnsiToSurface, rgbToHex, stringToSurface, wrapToWidth,
  type BijouContext, type Surface, type Theme,
} from '@flyingrobots/bijou';
import { viewportSurface } from '@flyingrobots/bijou-tui';
import { createWorkspaceSurface } from './bijou-workspace.js';

interface Swatch {
  readonly hex: string;
  readonly tokens: readonly string[];
}

export function themeSwatches(theme: Theme): Swatch[] {
  const colors = new Map<string, string[]>();
  function add(hex: string, path: string): void {
    const key = hex.toLowerCase();
    const paths = colors.get(key);
    if (paths === undefined) colors.set(key, [path]);
    else paths.push(path);
  }

  for (const group of ['surface', 'semantic', 'status', 'border', 'ui'] as const) {
    for (const [name, token] of Object.entries(theme[group])) {
      add(token.hex, `${group}.${name}.fg`);
      if (token.bg !== undefined) add(token.bg, `${group}.${name}.bg`);
    }
  }
  for (const [name, stops] of Object.entries(theme.gradient)) {
    for (const [index, stop] of stops.entries()) add(rgbToHex(stop.color), `gradient.${name}[${index}]`);
  }
  return Array.from(colors, ([hex, tokens]) => ({ hex, tokens }));
}

function swatchLayout(theme: Theme, columns: number) {
  const swatchWidth = columns >= 20 ? Math.min(12, Math.floor(columns / 4)) : 0;
  const labelX = swatchWidth === 0 ? 0 : swatchWidth + 2;
  const labelWidth = Math.max(1, columns - labelX - 1);
  const swatches = themeSwatches(theme).map(({ hex, tokens }) => {
    const lines = [hex, ...tokens.flatMap((name) => wrapToWidth(name, labelWidth))];
    return { hex, lines, height: Math.max(swatchWidth > 0 ? 5 : 0, lines.length) + 1 };
  });
  return { swatchWidth, labelX, labelWidth, swatches, height: swatches.reduce((sum, swatch) => sum + swatch.height, 0) };
}

export function scrollThemePlayground(ctx: BijouContext, columns: number, rows: number, offset: number): number {
  const { height } = swatchLayout(ctx.theme.theme, columns);
  return Math.max(0, Math.min(offset, height - Math.max(1, rows - 3)));
}

export const drawThemePlaygroundBlock = component('ThemePlayground', 'workspace', 'Browse the active theme by token and color.',
  (m, ctx: BijouContext, columns: number, rows: number, offset: number): Surface => {
    const screen = createWorkspaceSurface(ctx, columns, rows);
    const { swatchWidth, labelX, labelWidth, swatches, height } = swatchLayout(ctx.theme.theme, columns);
    const content = createWorkspaceSurface(ctx, columns, Math.max(1, height));
    if (m.node) {
      m.describe({ role: 'panel' });
      line(m, [1, 0.2, columns - 14, 1.6], 'Theme Playground · ' + ctx.theme.theme.name, 'accent', true);
      button(m, [columns - 11, 0.2, 10, 1.5], 'Back', 'theme.back', key('escape'));
      button(m, [1, rows - 1.5, 11, 1.5], 'Previous', 'theme.previous', key('pageup'));
      button(m, [13, rows - 1.5, 10, 1.5], 'Next', 'theme.next', key('pagedown'));
    }
    const body = m.child('Swatches');
    body.describe({ box: [0, 2, columns, Math.max(0, rows - 3.5)] });
    let row = 0;
    for (const { hex, lines, height: itemHeight } of swatches) {
      if (m.node && row + itemHeight > offset && row < offset + rows - 3) {
        const swatch = body.child('ThemeSwatch');
        swatch.describe({ box: [0, row - offset, columns, itemHeight] });
        swatch.child('Chip').describe({ role: 'swatch', color: hex, box: [1, 0, swatchWidth - 1, 4.5] });
        lines.forEach((value, i) => line(swatch, [labelX, i, labelWidth, 1], value, i === 0 ? 'accent' : 'normal'));
      }
      if (swatchWidth > 0) {
        const chip = createSurface(swatchWidth - 2, 3);
        chip.fill({ char: ' ', bg: ctx.theme.noColor ? undefined : hex });
        content.blit(boxSurface(chip, {
          ctx, borderToken: { ...ctx.semantic('muted'), bg: ctx.surface('primary').bg },
        }), 0, row);
      }
      const label = stringToSurface(lines.join('\n'), labelWidth, lines.length);
      const ink = ctx.surface('primary');
      label.fill({ char: ' ', fg: ink.hex, bg: ink.bg }, 0, 0, label.width, label.height, { fg: true, bg: true });
      content.blit(label, labelX, row);
      row += itemHeight;
    }
    const header = ctx.style.styled(ctx.semantic('accent'), `Theme Playground  ·  ${ctx.theme.theme.name}`);
    const background = ctx.surface('primary').bg;
    screen.blit(viewportSurface({
      content, width: columns, height: Math.max(1, rows - 3), scrollY: offset,
      scrollbarTrackCell: { char: '│', fg: ctx.ui('scrollTrack').hex, bg: background },
      scrollbarThumbCell: { char: '┃', fg: ctx.ui('scrollThumb').hex, bg: background },
    }), 0, 2);
    const footer = '↑/↓ Scroll  PgUp/PgDn Page  F5 Commands  Esc Workspace';
    screen.blit(parseAnsiToSurface(ctx.style.styled(ctx.surface('primary'), footer), columns, 1), 0, rows - 1);
    screen.blit(viewportSurface({ content: header, width: columns, height: 1, showScrollbar: false }), 0, 0);
    return screen;
  });
export const drawThemePlayground = tui(drawThemePlaygroundBlock);
