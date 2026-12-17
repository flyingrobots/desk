import { createSurface, type BijouContext } from '@flyingrobots/bijou';
import { createFramedApp } from '@flyingrobots/bijou-tui';
import { cursorEffects, cursorShapes, defaultCursor, type CursorAppearance } from './cursor-appearance.js';
import { DESK_CHARCOAL, DESK_PORCELAIN } from './desk-theme.js';

export type CursorSetting = { readonly type: 'cursor.rate' | 'cursor.shape' | 'cursor.effect' };

export function createSettingsView(ctx: BijouContext, applyTheme: (ctx: BijouContext) => void) {
  return createFramedApp<CursorAppearance, CursorSetting>({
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
      init: () => [defaultCursor, []],
      update: (message, cursor) => {
        switch (message.type) {
          case 'cursor.rate': return [{ ...cursor, blinkRate: ((Math.round(cursor.blinkRate * 10) + 1) % 11) / 10 }, []];
          case 'cursor.shape': return [{ ...cursor, shape: cursor.shape === 'bar' ? 'box' : cursor.shape === 'box' ? 'underscore' : 'bar' }, []];
          case 'cursor.effect': return [{ ...cursor, effect: cursor.effect === 'alpha ease-in' ? 'alpha ease-out' : 'alpha ease-in' }, []];
          default: return [cursor, []];
        }
      },
      layout: () => ({ kind: 'pane', paneId: 'workspace', render: createSurface }),
    }],
    settings: ({ pageModel: cursor }) => ({
      sections: [{
        id: 'cursor',
        title: 'Cursor Appearance',
        rows: [
          { id: 'cursor-rate', label: 'Blink rate', valueLabel: cursor.blinkRate.toFixed(1), kind: 'choice',
            description: '0 is solid. 1 is fastest.', action: { type: 'cursor.rate' } },
          { id: 'cursor-shape', label: 'Shape', valueLabel: cursor.shape, kind: 'choice',
            description: cursorShapes.join(', '), action: { type: 'cursor.shape' } },
          { id: 'cursor-effect', label: 'Effect', valueLabel: cursor.effect, kind: 'choice',
            description: cursorEffects.join(', '), action: { type: 'cursor.effect' } },
        ],
      }],
    }),
    shellThemes: [
      { id: 'dark', label: 'Desk Charcoal', theme: DESK_CHARCOAL },
      { id: 'light', label: 'Desk Porcelain', theme: DESK_PORCELAIN },
    ],
    onShellThemeChange: ({ ctx: themedContext }) => applyTheme(themedContext),
  });
}
