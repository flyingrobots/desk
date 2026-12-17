import {
  cloneContextWithTheme, preferenceListSurface, preparePreferenceSections, resolvePreferenceRowLayout,
  stringToSurface, type BijouContext, type PreferenceSection, type Surface,
} from '@flyingrobots/bijou';
import type { KeyMsg } from '@flyingrobots/bijou-tui';
import { createWorkspaceSurface } from './bijou-workspace.js';
import { cursorEffects, cursorShapes, defaultCursor, type CursorAppearance } from './cursor-appearance.js';
import { DESK_CHARCOAL, DESK_PORCELAIN } from './desk-theme.js';
import { drawerProgress, drawerVisibleWidth } from './drawer-motion.js';

export interface SettingsPanel {
  readonly open: boolean;
  readonly progress: number;
  readonly selected: number;
  readonly light: boolean;
  readonly cursor: CursorAppearance;
}

export const initialSettings: SettingsPanel = {
  open: false, progress: 0, selected: 0, light: false, cursor: defaultCursor,
};

export function settingsContext(ctx: BijouContext, light: boolean): BijouContext {
  return cloneContextWithTheme(ctx, light ? DESK_PORCELAIN : DESK_CHARCOAL);
}

export function slideSettings(panel: SettingsPanel, dt: number): SettingsPanel {
  const progress = drawerProgress(panel.open, panel.progress, dt);
  return progress === panel.progress ? panel : { ...panel, progress };
}

export function settingsWidths(columns: number, progress: number): { full: number; visible: number } {
  const full = Math.max(0, Math.min(42, Math.floor(columns * 0.36)));
  return { full, visible: drawerVisibleWidth(full, progress) };
}

function settingsSections(panel: SettingsPanel): PreferenceSection[] {
  return [{
    id: 'shell',
    title: 'Shell',
    rows: [{
      id: 'theme', label: 'Shell theme', kind: 'choice',
      valueLabel: panel.light ? 'Desk Porcelain' : 'Desk Charcoal',
    }],
  }, {
    id: 'cursor',
    title: 'Cursor Appearance',
    rows: [
      { id: 'cursor-rate', label: 'Blink rate', valueLabel: panel.cursor.blinkRate.toFixed(1), kind: 'choice',
        description: '0 is solid. 1 is fastest.' },
      { id: 'cursor-shape', label: 'Shape', valueLabel: panel.cursor.shape, kind: 'choice',
        description: cursorShapes.join(', ') },
      { id: 'cursor-effect', label: 'Effect', valueLabel: panel.cursor.effect, kind: 'choice',
        description: cursorEffects.join(', ') },
    ],
  }];
}

export function moveSettings(panel: SettingsPanel, offset: number): SettingsPanel {
  const count = settingsSections(panel).reduce((sum, section) => sum + section.rows.length, 0);
  const selected = Math.max(0, Math.min(count - 1, panel.selected + offset));
  return selected === panel.selected ? panel : { ...panel, selected };
}

export function settingsKey(panel: SettingsPanel, key: KeyMsg): SettingsPanel {
  if (key.ctrl || key.alt) return panel;
  switch (key.key) {
    case 'escape': return { ...panel, open: false };
    case 'up': return moveSettings(panel, -1);
    case 'down': return moveSettings(panel, 1);
    case 'pageup':
    case 'home': return moveSettings(panel, Number.NEGATIVE_INFINITY);
    case 'pagedown':
    case 'end': return moveSettings(panel, Number.POSITIVE_INFINITY);
    case 'enter':
    case 'space': break;
    default: return panel;
  }
  const { cursor } = panel;
  switch (panel.selected) {
    case 0: return { ...panel, light: !panel.light };
    case 1: return { ...panel, cursor: { ...cursor, blinkRate: ((Math.round(cursor.blinkRate * 10) + 1) % 11) / 10 } };
    case 2: {
      const shape = cursorShapes[(cursorShapes.indexOf(cursor.shape) + 1) % cursorShapes.length] ?? defaultCursor.shape;
      return { ...panel, cursor: { ...cursor, shape } };
    }
    case 3: return { ...panel, cursor: { ...cursor, effect: cursor.effect === 'alpha ease-in' ? 'alpha ease-out' : 'alpha ease-in' } };
    default: return panel;
  }
}

function settingsLayout(panel: SettingsPanel, width: number, height: number) {
  const sections = settingsSections(panel);
  let line = 0;
  const rows = preparePreferenceSections(sections).flatMap((section, sectionIndex) => {
    line += sectionIndex === 0 ? 2 : 3;
    return section.rows.map((row, index) => {
      const { height: rowHeight } = resolvePreferenceRowLayout(row, width);
      const position = { id: row.row.id, from: line, to: line + rowHeight };
      line += rowHeight + (index + 1 < section.rows.length ? 1 : 0);
      return position;
    });
  });
  const selected = rows[panel.selected];
  const offset = Math.max(0, (selected?.to ?? 0) - height);
  return { sections, rows, selected, offset };
}

export function selectSettingsRow(panel: SettingsPanel, width: number, rows: number, y: number): SettingsPanel {
  const { rows: layout, offset } = settingsLayout(panel, Math.max(1, width - 3), Math.max(1, rows - 2));
  const line = y - 2 + offset;
  const index = layout.findIndex(({ from, to }) => line >= from && line < to);
  return y < 2 || index === -1 ? panel : { ...panel, selected: index };
}

export function drawSettings(ctx: BijouContext, panel: SettingsPanel, width: number, rows: number, focused: boolean): Surface {
  const surface = createWorkspaceSurface(ctx, width, rows);
  if (width <= 0 || rows <= 0) return surface;
  const overlay = ctx.surface('overlay');
  const accent = ctx.semantic(focused ? 'accent' : 'muted');
  surface.fill({ char: ' ', fg: overlay.hex, bg: overlay.bg });
  const contentWidth = Math.max(1, width - 3);
  const header = stringToSurface('Settings', contentWidth, 1);
  header.fill({ char: ' ', fg: accent.hex, bg: overlay.bg }, 0, 0, contentWidth, 1, { fg: true, bg: true });
  surface.blit(header, 1, 0);
  const height = Math.max(1, rows - 2);
  const { sections, selected, offset } = settingsLayout(panel, contentWidth, height);
  const body = preferenceListSurface(sections, {
    width: contentWidth,
    ctx,
    theme: {
      sectionTitleToken: ctx.ui('sectionHeader'),
      descriptionToken: ctx.semantic('muted'),
      choiceToken: ctx.semantic('accent'),
      selectedRowBgToken: ctx.surface('muted'),
    },
    ...(focused && selected !== undefined ? { selectedRowId: selected.id } : {}),
  });
  // Bijou leaves some glyph colors unset. Resolve those cells against the
  // drawer surface so the terminal's default colors don't show through.
  for (let y = offset; y < Math.min(offset + height, body.height); y += 1) {
    for (let x = 0; x < body.width; x += 1) {
      const cell = body.get(x, y);
      if (cell.empty) continue;
      const fg = cell.fg === undefined && cell.fgRGB === undefined;
      const bg = cell.bg === undefined && cell.bgRGB === undefined;
      if (fg || bg) body.set(x, y, { char: cell.char, fg: overlay.hex, bg: overlay.bg }, { fg, bg });
    }
  }
  surface.blit(body, 1, 2, 0, offset, contentWidth, height);
  surface.fill({ char: '│', fg: accent.hex, bg: overlay.bg }, width - 1, 0, 1, rows);
  return surface;
}
