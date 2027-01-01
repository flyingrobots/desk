import { component, tui } from '../blocks/view.js';
import { createSurface, graphemeWidth, markdown, mix, parseAnsiToSurface, segmentGraphemes, stringToSurface, stripAnsi, wrapToWidth, type BijouContext, type Surface } from '@flyingrobots/bijou';

export const PROMPT_FLASH_SECONDS = 2.4;
const HOLD_SECONDS = 1.25;

export function readingSeconds(text: string): number {
  return Math.max(PROMPT_FLASH_SECONDS, text.trim().split(/\s+/u).length / 3.4 + 1);
}

export const drawPromptFlashBlock = component('PromptFlash', 'overlay', 'Present the current subtitle page or prompt.',
  (m, ctx: BijouContext, screen: Surface, text: string, age: number, firstRow: number = 0, endRow: number = screen.height, progress?: number, duration: number = PROMPT_FLASH_SECONDS, color?: 'accent' | 'success', styled: boolean = color !== undefined): void => {
    const width = Math.min(72, screen.width - 2);
    const availableRows = endRow - firstRow;
    if (width <= 0 || availableRows <= 0) return;
    const preview = (progress === undefined ? text.slice(0, width * screen.height * 4) : text)
      .replace(/[^\S\n\t ]/gu, ' ').replace(/[\p{Cc}\p{Bidi_Control}]/gu, (char) => char === '\n' ? char : ' ');
    const maxLines = Math.max(1, firstRow === 0 ? Math.floor(availableRows / 3) : availableRows - 2);
    // Keep the same tight lines in the terminal and native subtitle pages.
    const wrapped = styled
      ? markdown(preview, { ctx, width }).split('\n').filter(line => stripAnsi(line).trim())
      : preview.split('\n').flatMap(line => wrapToWidth(line, width));
    const page = progress === undefined ? 0 : Math.min(Math.max(0, Math.ceil(wrapped.length / maxLines) - 1),
      Math.floor(Math.max(0, progress) * Math.ceil(wrapped.length / maxLines)));
    const lines = wrapped.slice(page * maxLines, (page + 1) * maxLines);
    const primary = ctx.surface('primary');
    const fade = PROMPT_FLASH_SECONDS - HOLD_SECONDS;
    const fraction = Math.max(0, Math.min(1, 1 - (duration - age) / fade));
    const background = { hex: primary.bg ?? primary.hex };
    const opacity = (1 - fraction) ** 2;
    const ink = mix(background, color === undefined ? primary : ctx.semantic(color), opacity).hex;
    const lineWidths = lines.map((line) =>
      segmentGraphemes(styled ? stripAnsi(line) : line)
        .reduce((sum, grapheme) => sum + graphemeWidth(grapheme), 0));
    const padding = availableRows >= lines.length + 2 ? 1 : 0;
    const panel = createSurface(Math.max(1, ...lineWidths) + 2 * padding, lines.length + 2 * padding);
    panel.fill({ char: ' ', fg: ink, bg: primary.bg });
    for (const [index, line] of lines.entries()) {
      const columns = lineWidths[index] ?? 0;
      const text = styled ? parseAnsiToSurface(line, columns, 1) : stringToSurface(line, columns, 1);
      text.fill({ char: ' ', fg: ink, bg: primary.bg }, 0, 0, columns, 1, { fg: true, bg: true });
      panel.blit(text, Math.floor((panel.width - columns) / 2), padding + index);
    }
    if (m.node) {
      const left = Math.floor((screen.width - panel.width) / 2);
      const top = firstRow + Math.floor((availableRows - panel.height) / 2);
      m.describe({ role: 'group', box: [left, top, panel.width, panel.height] });
      lines.forEach((line, i) => {
        const content = styled ? stripAnsi(line) : line;
        const speaker = content.trimStart().startsWith('[AI] ');
        m.child('SubtitleLine').describe({
          role: 'subtitle', box: [0, i + padding, panel.width, 1], value: opacity,
          label: content.trim(), tone: speaker ? color ?? 'accent' : 'normal', active: speaker,
        });
      });
    }
    screen.blit(panel, Math.floor((screen.width - panel.width) / 2), firstRow + Math.floor((availableRows - panel.height) / 2));
  });
export const drawPromptFlash = tui(drawPromptFlashBlock);
