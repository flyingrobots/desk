import { boxSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';
import {
  commandPaletteKeyMap, commandPaletteSurface, cpFilter, cpFocusNext, cpFocusPrev,
  cpPageDown, cpPageUp, cpSelectedItem, createCommandPaletteState,
  type CommandPaletteState, type KeyMsg,
} from '@flyingrobots/bijou-tui';
import { editDraft } from '../blocks/text-entry.js';
import { splitDraft } from './bijou-workspace.js';

export type DeskView = 'workspace' | 'theme-playground' | 'agent-output' | 'synth-stage';

export type DeskDestination = DeskView | 'parley-history';

const commands = [
  { id: 'synth-stage', label: 'Synth Stage', description: 'Live Braille waveform and ambient synth telemetry' },
  { id: 'parley-history', label: 'Parley-vous History Stream', description: 'Browse records from shared history' },
  { id: 'theme-playground', label: 'Theme Playground', description: 'Inspect theme colors and tokens' },
  { id: 'agent-output', label: 'Agent Output', description: 'Return to the most recent run' },
  { id: 'workspace', label: 'Workspace', description: 'Return to the workspace' },
] as const;

const keys = commandPaletteKeyMap({
  focusNext: 'next', focusPrev: 'previous', pageDown: 'page-down', pageUp: 'page-up',
  select: 'select', close: 'close',
});

export function openDebugPalette(rows: number): CommandPaletteState {
  return createCommandPaletteState(commands, Math.max(1, Math.min(commands.length, rows - 3)));
}

export function updateDebugPalette(palette: CommandPaletteState, key: KeyMsg): {
  palette: CommandPaletteState | undefined;
  view?: DeskDestination;
} {
  switch (keys.handle(key)) {
    case 'next': return { palette: cpFocusNext(palette) };
    case 'previous': return { palette: cpFocusPrev(palette) };
    case 'page-down': return { palette: cpPageDown(palette) };
    case 'page-up': return { palette: cpPageUp(palette) };
    case 'select': {
      const view = commands.find(({ id }) => id === cpSelectedItem(palette)?.id)?.id;
      return view === undefined ? { palette } : { palette: undefined, view };
    }
    case 'close': return { palette: undefined };
    default: {
      const edited = editDraft(splitDraft(palette.query, palette.query.length), key);
      return { palette: cpFilter(palette, [...edited.before, ...edited.after].join('')) };
    }
  }
}

export function drawDebugPalette(ctx: BijouContext, screen: Surface, palette: CommandPaletteState): Surface {
  const width = Math.min(64, screen.width);
  const bordered = width >= 3 && screen.height >= 4;
  const height = Math.max(1, Math.min(palette.height, screen.height - (bordered ? 3 : 1)));
  const content = commandPaletteSurface({ ...palette, height }, { ctx, width: width - (bordered ? 2 : 0) });
  const overlay = ctx.surface('overlay');
  const panel = bordered ? boxSurface(content, {
    ctx,
    title: 'Debug commands',
    width,
    bgToken: overlay,
    borderToken: { ...ctx.border('primary'), bg: overlay.bg },
  }) : content;
  screen.blit(panel, Math.floor((screen.width - panel.width) / 2), Math.max(0, Math.floor((screen.height - panel.height) / 3)));
  return screen;
}
