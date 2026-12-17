import { BIJOU_DARK, BIJOU_LIGHT, createSurface, type BijouContext } from '@flyingrobots/bijou';
import { createFramedApp } from '@flyingrobots/bijou-tui';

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
      { id: 'dark', label: 'Bijou Dark', theme: BIJOU_DARK },
      { id: 'light', label: 'Bijou Light', theme: BIJOU_LIGHT },
    ],
    onShellThemeChange: ({ ctx: themedContext }) => applyTheme(themedContext),
  });
}
