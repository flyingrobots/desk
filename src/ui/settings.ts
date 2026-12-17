import { createSurface, type BijouContext } from '@flyingrobots/bijou';
import { createFramedApp } from '@flyingrobots/bijou-tui';
import { DESK_CHARCOAL, DESK_PORCELAIN } from './desk-theme.js';

export function createSettingsView(ctx: BijouContext, applyTheme: (ctx: BijouContext) => void) {
  return createFramedApp<true, never>({
    ctx,
    title: 'Desk',
    initialColumns: ctx.runtime.columns,
    initialRows: ctx.runtime.rows,
    bodyTopRows: 0,
    bodyBottomRows: 0,
    enableCommandPalette: false,
    pages: [{
      id: 'workspace',
      title: 'Workspace',
      init: () => [true, []],
      update: (_, model) => [model, []],
      layout: () => ({ kind: 'pane', paneId: 'workspace', render: createSurface }),
    }],
    shellThemes: [
      { id: 'dark', label: 'Desk Charcoal', theme: DESK_CHARCOAL },
      { id: 'light', label: 'Desk Porcelain', theme: DESK_PORCELAIN },
    ],
    onShellThemeChange: ({ ctx: themedContext }) => applyTheme(themedContext),
  });
}
