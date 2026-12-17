import { boxSurface, createSurface, graphemeWidth, mix, segmentGraphemes, stringToSurface, wrapToWidth, type BijouContext, type Surface } from '@flyingrobots/bijou';

export const PROMPT_FLASH_SECONDS = 2.4;
const HOLD_SECONDS = 1.25;

export function drawPromptFlash(ctx: BijouContext, screen: Surface, text: string, age: number): void {
  const width = Math.min(72, screen.width - 2);
  if (width <= 0 || screen.height === 0) return;
  const preview = text.slice(0, width * screen.height * 4)
    .replace(/[^\S\n\t ]/gu, ' ').replace(/[\p{Cc}\p{Bidi_Control}]/gu, (char) => char === '\n' ? char : ' ');
  const lines = preview.split('\n').flatMap((line) => wrapToWidth(line, width))
    .slice(0, Math.max(1, Math.floor(screen.height / 3)));
  const primary = ctx.surface('primary');
  const fraction = Math.max(0, (age - HOLD_SECONDS) / (PROMPT_FLASH_SECONDS - HOLD_SECONDS));
  const background = { hex: primary.bg ?? primary.hex };
  const opacity = (1 - fraction) ** 2;
  const ink = mix(background, primary, opacity).hex;
  const lineWidths = lines.map((line) =>
    segmentGraphemes(line).reduce((sum, grapheme) => sum + graphemeWidth(grapheme), 0));
  const content = createSurface(Math.max(1, ...lineWidths), lines.length);
  content.fill({ char: ' ', fg: ink, bg: primary.bg });
  for (const [index, line] of lines.entries()) {
    const columns = lineWidths[index] ?? 0;
    const text = stringToSurface(line, columns, 1);
    text.fill({ char: ' ', fg: ink, bg: primary.bg }, 0, 0, columns, 1, { fg: true, bg: true });
    content.blit(text, Math.floor((content.width - columns) / 2), index);
  }
  const panel = screen.height >= content.height + 2 ? boxSurface(content, {
    ctx,
    bgToken: primary,
    borderToken: { ...mix(background, ctx.border('primary'), opacity), bg: primary.bg },
  }) : content;
  screen.blit(panel, Math.floor((screen.width - panel.width) / 2), Math.floor((screen.height - panel.height) / 2));
}
