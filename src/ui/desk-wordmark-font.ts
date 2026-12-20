import { RasterFont, RasterFontGlyph } from '@flyingrobots/bijou-tui';
import {
  SPACE_GROTESK_DESK_GLYPHS,
  SPACE_GROTESK_LINE_HEIGHT,
  SPACE_GROTESK_SHA256,
} from './space-grotesk-desk.js';

const EXPECTED_SHA256 = 'acad6de1fc93436f5c0f1f4137751ef04f1aea3063e7036535970ffcfbd79f72';

function decodeMask(mask: string): Uint8Array {
  return Uint8Array.from(Buffer.from(mask, 'base64'));
}

function wordmarkFont(): RasterFont {
  if (SPACE_GROTESK_SHA256 !== EXPECTED_SHA256) {
    throw new Error('Desk wordmark font digest mismatch.');
  }
  const glyphs = new Map<string, RasterFontGlyph>();
  for (const glyph of SPACE_GROTESK_DESK_GLYPHS) {
    glyphs.set(glyph.character, new RasterFontGlyph({
      advance: glyph.advance,
      left: glyph.left,
      top: glyph.top,
      width: glyph.width,
      height: glyph.height,
      columns: glyph.columns,
      rows: glyph.rows,
    }, decodeMask(glyph.mask)));
  }
  for (const character of ['D', 'E', 'S', 'K']) {
    if (!glyphs.has(character)) throw new Error('Desk wordmark font is missing a glyph.');
  }
  return new RasterFont({
    family: 'Space Grotesk',
    lineHeight: SPACE_GROTESK_LINE_HEIGHT,
    glyphs,
  });
}

export const DESK_WORDMARK_FONT = wordmarkFont();
