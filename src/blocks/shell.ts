import { compositeSurface, renderShellQuitOverlay, type CommandPaletteState, type Overlay } from '@flyingrobots/bijou-tui';
import type { BijouContext, Surface } from '@flyingrobots/bijou';
import { deskCommandsOverlay } from '../ui/desk-commands.js';
import { drawDebugPalette } from '../ui/debug-palette.js';
import { renderDeskReturnOverlay } from '../ui/desk-return-confirm.js';
import { enterDesk, workspaceShortcuts } from './shortcuts.js';
import { button, component, input, key, label, moveBy, type Mount, type Rect } from './view.js';

const launchActions = Object.values(workspaceShortcuts);

export const welcome = component('DeskWelcome', 'section', 'Enter the workspace after boot.',
  (m, columns: number, row: number, status?: string) => {
    if (!m.node) return;
    const width = status ? Math.min(columns, status.length + 4) : 15;
    const box: Rect = [(columns - width) / 2, row - 0.25, width, 1.8];
    if (status !== undefined) {
      m.describe({ role: 'card', box });
      label(m, [1, 0, width - 2, 1.8], status, 'accent');
    } else button(m, box, enterDesk.label, enterDesk.command, key(enterDesk.key), true);
  });

export const launchpad = component('DeskLaunchpad', 'section', 'Workspace shortcuts bound to the compiled Wesley actions.',
  (m, width: number) => {
    if (!m.node || width < 30) return;
    const size = Math.min(13, (width - 2) / launchActions.length);
    m.describe({ box: [1, 0.6, width - 2, 2] });
    for (const [i, action] of launchActions.entries()) {
      button(m, [size * i, 0, size - 0.5, 1.7], action.label, action.command, key(action.key), i === 0);
    }
  });

function modal(m: Mount, w: number, h: number, width: number, height: number, title: string) {
  m.shield();
  m.describe({ role: 'shade' });
  const panel = m.child('Dialog');
  panel.describe({ role: 'panel', box: [(w - width) / 2, (h - height) / 2, width, height] });
  label(panel, [2, 0.6, width - 4, 1.8], title, 'accent', true);
  return panel;
}

const commandList = component('CommandList', 'panel', 'Filter commands and select one from the current viewport.',
  (m, palette: CommandPaletteState, w: number, h: number, debug: boolean) => {
    if (!m.node) return;
    const width = Math.min(62, w - 4);
    const count = Math.max(1, Math.min(palette.height, Math.floor((h - 7) / 2.5)));
    const id = debug ? 'debug' : 'commands';
    const panel = modal(m, w, h, width, 6 + 2.5 * count, debug ? 'Debug commands' : 'Commands');
    input(panel, [2, 2.6, width - 4, 1.8], palette.query + '▏', true);
    button(panel, [width - 11, 0.7, 9, 1.5], 'Close', id + '.close', key('escape'));
    const start = Math.max(palette.scrollY, palette.focusIndex - count + 1);
    const options = palette.filteredItems.slice(start, start + count);
    if (!options.length) label(panel, [2, 5, width - 4, 2], 'No matches', 'muted');
    for (const [i, item] of options.entries()) {
      const delta = start + i - palette.focusIndex;
      button(panel, [2, 5 + 2.5 * i, width - 4, 2], item.label + (item.description ? '   ·   ' + item.description : ''),
        id + '.' + item.id, [...moveBy(delta), key('enter')], delta === 0);
    }
  });

export const debugPalette = component('DebugPalette', 'overlay', 'Choose a developer view.',
  (m, ctx: BijouContext, surface: Surface, palette: CommandPaletteState) => {
    commandList(m, palette, surface.width, surface.height, true);
    return drawDebugPalette(ctx, surface, palette);
  });

const commands = component('DeskCommands', 'overlay', 'Open the commands for the current screen.',
  (m, ctx: BijouContext, w: number, h: number, state: CommandPaletteState) => {
    commandList(m, state, w, h, false);
    return deskCommandsOverlay(ctx, w, h, state);
  });

function confirm(name: string, quit: boolean) {
  return component(name, 'overlay', quit ? 'Confirm leaving Desk.' : 'Confirm returning to the title.',
    (m, ctx: BijouContext, w: number, h: number) => {
      if (m.node) {
        const panel = modal(m, w, h, 44, 9, quit ? 'Quit Desk?' : 'Return to title screen?');
        label(panel, [2, 3, 40, 2], quit ? 'Leave the current session?' : 'Leave cosmos and show the title screen?');
        button(panel, [2, 6, 19, 2], quit ? 'Quit' : 'Return', name + '.accept', key('y'));
        button(panel, [23, 6, 19, 2], 'Stay', name + '.cancel', key('n'), true);
      }
      return quit ? renderShellQuitOverlay(w, h, undefined, ctx) : renderDeskReturnOverlay(w, h, ctx);
    });
}

const quitDialog = confirm('QuitConfirm', true);
const returnDialog = confirm('ReturnConfirm', false);

export const overlays = component('ShellOverlays', 'overlay', 'Stack modal views above the active screen.',
  (m, ctx: BijouContext, screen: Surface, state: {
    commands?: CommandPaletteState | undefined; quitConfirm?: boolean | undefined; returnTitleConfirm?: boolean | undefined;
  }) => {
    const { width: w, height: h } = screen;
    const stack: Overlay[] = [];
    if (state.commands) stack.push(commands(m, ctx, w, h, state.commands));
    if (state.quitConfirm) stack.push(quitDialog(m, ctx, w, h));
    if (state.returnTitleConfirm) stack.push(returnDialog(m, ctx, w, h));
    return stack.length ? compositeSurface(screen, stack, { dim: true }) : screen;
  });
