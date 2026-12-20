import type { BijouContext } from '@flyingrobots/bijou';
import {
  commandPaletteKeyMap, commandPaletteSurface, cpFilter, cpFocusNext, cpFocusPrev,
  cpPageDown, cpPageUp, cpSelectedItem, createCommandPaletteState, modal,
  type CommandPaletteItem, type CommandPaletteState, type KeyMsg, type Overlay,
} from '@flyingrobots/bijou-tui';
import { editDraft } from '../blocks/text-entry.js';
import { splitDraft } from './bijou-workspace.js';

export type DeskCommandId = 'return-title' | 'quit';

const keys = commandPaletteKeyMap({
  focusNext: 'next', focusPrev: 'previous', pageDown: 'page-down', pageUp: 'page-up',
  select: 'select', close: 'close',
});

export function openDeskCommands(commands: readonly CommandPaletteItem[], rows: number): CommandPaletteState {
  return createCommandPaletteState(commands, Math.max(1, Math.min(commands.length, rows - 8)));
}

export function updateDeskCommands(palette: CommandPaletteState, key: KeyMsg): {
  palette: CommandPaletteState | undefined;
  command?: DeskCommandId;
} {
  if (key.ctrl && !key.alt && key.key === 'k') return { palette: undefined };
  switch (keys.handle(key)) {
    case 'next': return { palette: cpFocusNext(palette) };
    case 'previous': return { palette: cpFocusPrev(palette) };
    case 'page-down': return { palette: cpPageDown(palette) };
    case 'page-up': return { palette: cpPageUp(palette) };
    case 'select': {
      const id = cpSelectedItem(palette)?.id;
      if (id === 'return-title' || id === 'quit') return { palette: undefined, command: id };
      return { palette };
    }
    case 'close': return { palette: undefined };
    default: {
      const edited = editDraft(splitDraft(palette.query, palette.query.length), key);
      return { palette: cpFilter(palette, [...edited.before, ...edited.after].join('')) };
    }
  }
}

export function deskCommandsOverlay(
  ctx: BijouContext,
  columns: number,
  rows: number,
  palette: CommandPaletteState,
): Overlay {
  const width = Math.max(20, Math.min(80, columns - 4));
  const body = commandPaletteSurface(palette, {
    width: Math.max(16, width - 4),
    ctx,
    showScrollbar: false,
  });
  return modal({
    title: 'Commands',
    body,
    hint: 'Enter select • Esc close',
    borderToken: ctx.border('primary'),
    bgToken: ctx.surface('elevated'),
    ctx,
    width,
    screenWidth: columns,
    screenHeight: rows,
  });
}
