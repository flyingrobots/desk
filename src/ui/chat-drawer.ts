import { workspaceShortcuts } from '../blocks/shortcuts.js';
import { component, button, key, label as text, tui } from '../blocks/view.js';
import { clipToWidth, stringToSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';
import { drawerVisibleWidth } from './drawer-motion.js';

export function chatDrawerSize(rows: number, progress: number) {
  const height = rows >= 9 ? Math.min(rows - 2, Math.max(8, Math.floor(rows * 0.58))) : 0;
  const visible = drawerVisibleWidth(height, progress);
  const composer = Math.min(5, Math.max(0, height - 3));
  return { height, visible, composer, list: height - composer, top: rows - 1 - visible };
}

export const paintChatControlBlock = component('ChatControl', 'control', 'Open chat, tools, studio or files and show speaker activity.',
  (m,
    ctx: BijouContext,
    screen: Surface,
    open: boolean,
    current: string | undefined,
    activity?: string,
    busy: boolean = false,
  ): void => {
    if (screen.width === 0 || screen.height === 0) return;
    const speaker = current === undefined ? '' : `  ${current}`;
    const stop = busy || current !== undefined ? '  Ctrl+X Stop' : '';
    const label = `${open ? '▾' : '▴'} Chat  F6 Tools  ${workspaceShortcuts.studio.hint} ${workspaceShortcuts.studio.label}  ${workspaceShortcuts.files.hint} Files${speaker}${stop}${activity ? '  ' + activity : ''}`;
    if (m.node) {
      m.describe({ role: 'card', box: [0, screen.height - 1.8, screen.width, 1.8] });
      button(m, [0, 0, 9, 1.8], open ? 'Hide chat' : 'Chat', 'chat.toggle', key('l', true), open);
      button(m, [9.3, 0, 9, 1.8], 'Tools', 'tools.open', key('f6'));
      button(m, [18.6, 0, 9, 1.8], workspaceShortcuts.studio.label, 'studio.open', key(workspaceShortcuts.studio.key));
      button(m, [27.9, 0, 9, 1.8], 'Files', 'files.open', key(workspaceShortcuts.files.key));
      if (stop) button(m, [37.2, 0, 8, 1.8], 'Stop', 'chat.stop', key('x', true));
      const x = stop ? 46 : 38;
      text(m, [x, 0, screen.width - x, 1.8], [current, activity].filter(Boolean).join(' · '), 'accent');
    }
    const token = ctx.surface('secondary');
    const row = stringToSurface(clipToWidth(label, screen.width), screen.width, 1);
    row.fill({ char: ' ', fg: token.hex, bg: token.bg }, 0, 0, screen.width, 1, { fg: true, bg: true });
    screen.blit(row, 0, screen.height - 1);
  });
export const paintChatControl = tui(paintChatControlBlock);
