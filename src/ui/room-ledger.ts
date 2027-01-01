import { clipToWidth, stringToSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';
import { component, label } from '../blocks/view.js';
import type { LedgerLine } from '../room-ledger.js';

// Leave the central 74 cells to the captions. At terminal widths the latest
// events live under the top controls, above the stage.
export const roomLedger = component('RoomLedger', 'section', 'Explain the floor and voice activity.',
  (m, ctx: BijouContext, screen: Surface, entries: readonly LedgerLine[], composing: boolean, chatTop?: number) => {
    if (!entries.length || screen.width < 30 || screen.height < 13) return;
    const side = Math.floor((screen.width - 74) / 2) - 4;
    const wide = side >= 32;
    const width = Math.min(43, wide ? side : screen.width - 4);
    const bottom = chatTop ?? screen.height - (composing ? 6 : 3);
    const room = wide ? Math.min(9, bottom - 5) : Math.min(4, Math.floor(screen.height * 0.22) - 3, bottom - 4);
    if (room < 1) return;
    const lines = entries.slice(-room);
    const x = 2;
    const y = wide ? bottom - lines.length - 1 : 2;
    m.describe({ box: [x, y, width, lines.length + 1], role: 'group' });
    const paint = (line: LedgerLine, index: number) => {
      const text = clipToWidth(line.text, width);
      const color = line.tone === 'normal' ? ctx.surface('primary').hex
        : line.tone === 'muted' ? ctx.surface('secondary').hex : ctx.semantic(line.tone).hex;
      const row = stringToSurface(text, width, 1);
      row.fill({ char: ' ', fg: color, bg: ctx.surface('primary').bg }, 0, 0, width, 1, { fg: true, bg: true });
      screen.blit(row, x, y + index);
      label(m, [0, index, width, 1], text, line.tone);
    };
    paint({ text: 'ROOM LEDGER', tone: 'muted' }, 0);
    lines.forEach((entry, index) => paint(entry, index + 1));
  });
