import { graphemeWidth, mix, segmentGraphemes, stringToSurface, wrapToWidth, type BijouContext, type Surface } from '@flyingrobots/bijou';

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
  const ink = mix({ hex: primary.bg ?? primary.hex }, primary, (1 - fraction) ** 2).hex;
  const top = Math.floor((screen.height - lines.length) / 2);
  for (const [index, line] of lines.entries()) {
    const columns = segmentGraphemes(line).reduce((sum, grapheme) => sum + graphemeWidth(grapheme), 0);
    const content = stringToSurface(line, columns, 1);
    content.fill({ char: ' ', fg: ink, bg: primary.bg }, 0, 0, content.width, 1, { fg: true, bg: true });
    screen.blit(content, Math.floor((screen.width - content.width) / 2), top + index);
  }
}
