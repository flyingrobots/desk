import { workspaceShortcuts } from '../blocks/shortcuts.js';
import { button, click, component, key, label, tui } from '../blocks/view.js';
import { dynamics, tendencies, type Dynamics, type Tendency } from '../interjection.js';
import {
  cloneContextWithTheme, preferenceListSurface, preparePreferenceSections, resolvePreferenceRowLayout,
  stringToSurface, type BijouContext, type PreferenceSection, type Surface,
} from '@flyingrobots/bijou';
import type { KeyMsg } from '@flyingrobots/bijou-tui';
import { createWorkspaceSurface } from './bijou-workspace.js';
import { cursorEffects, cursorShapes, defaultCursor, type CursorAppearance } from './cursor-appearance.js';
import { DESK_CHARCOAL, DESK_PORCELAIN } from './desk-theme.js';
import { defaultKnotAppearance, knotLightColors, knotMeshColors, type KnotAppearance } from './torus-knot.js';
import { drawerProgress, drawerVisibleWidth } from './drawer-motion.js';

import { instruments, type TypingSettings } from '../typing.js';
import { recognizers, type Recognizer } from '../dictation.js';

export interface SettingsPanel {
  readonly dynamics?: Dynamics;
  readonly tendencies?: ReadonlyMap<string, Tendency>;
  readonly recognizer?: Recognizer;
  readonly typing?: TypingSettings;
  readonly open: boolean;
  readonly progress: number;
  readonly selected: number;
  readonly light: boolean;
  readonly fpsVisible: boolean;
  readonly speechEngines?: readonly string[];
  readonly speechEngine?: string | undefined;
  readonly speechSetup?: boolean;
  readonly speechStatus?: string | undefined;
  readonly ambientMusic?: boolean | undefined;
  readonly agentNames: readonly string[];
  readonly agentModels?: ReadonlyMap<string, readonly string[]>;
  readonly modelChoices?: ReadonlyMap<string, string>;
  readonly agentConfigError?: string | undefined;
  readonly cursor: CursorAppearance;
  readonly knot: KnotAppearance;
}

export const initialSettings: SettingsPanel = {
  open: false, progress: 0, selected: 0, light: false, fpsVisible: false, agentNames: [], cursor: defaultCursor, knot: defaultKnotAppearance,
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
  const modelRows = panel.agentNames.flatMap((name) => {
    const models = panel.agentModels?.get(name);
    if (models === undefined || models.length === 0) return [];
    return [{
      id: `agent-model:${name}`,
      label: `@${name} model`,
      valueLabel: panel.modelChoices?.get(name) ?? models[0] ?? '',
      kind: 'choice' as const,
    }];
  });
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
  }, {
    id: 'torus-knot',
    title: 'Torus Knot',
    rows: [
      { id: 'knot-distance', label: 'Distance', valueLabel: panel.knot.distance.toFixed(1), kind: 'choice' },
      { id: 'knot-yaw', label: 'Yaw', valueLabel: `${panel.knot.yaw}°`, kind: 'choice' },
      { id: 'knot-pitch', label: 'Pitch', valueLabel: `${panel.knot.pitch}°`, kind: 'choice' },
      { id: 'knot-tilt', label: 'Tilt', valueLabel: `${panel.knot.tilt}°`, kind: 'choice' },
      { id: 'knot-mesh', label: 'Mesh color', valueLabel: panel.knot.meshColor, kind: 'choice' },
      { id: 'knot-light', label: 'Light color', valueLabel: panel.knot.lightColor, kind: 'choice' },
      { id: 'knot-glow', label: 'Glow color', valueLabel: panel.knot.glowColor, kind: 'choice' },
    ],
  }, {
    id: 'agents',
    title: 'Agents',
    rows: [{
      id: 'room-agents',
      label: 'Room agents',
      valueLabel: panel.agentNames.length > 0 ? panel.agentNames.join(', ') : 'None',
      kind: 'info',
      ...(panel.agentConfigError === undefined && panel.agentNames.length > 0 ? {} : {
        description: panel.agentConfigError ?? 'Add profiles to desk/agents.json in your config directory.',
      }),
    }, ...modelRows, ...(panel.dynamics ? [{
      id: 'dynamics', label: 'Conversation dynamics', kind: 'choice' as const, valueLabel: panel.dynamics,
      description: 'Live modes send speech excerpts to listening agents and may incur extra requests.',
    }, ...panel.agentNames.map(name => ({
      id: 'listener:' + name, label: '@' + name + ' interjections', kind: 'choice' as const,
      valueLabel: panel.tendencies?.get(name) ?? 'Normal',
    }))] : [])],
  }, {
    id: 'display',
    title: 'Display',
    rows: [{ id: 'fps', label: 'FPS meter', kind: 'toggle', checked: panel.fpsVisible },
      ...(panel.speechEngines === undefined ? [] : [{
        id: 'speech', label: 'Read agent replies', kind: 'choice' as const,
        valueLabel: panel.speechEngine ?? 'Off',
        ...(panel.speechStatus !== undefined ? { description: panel.speechStatus }
          : panel.speechEngines.length > 0 ? {} : { description: 'A local speech engine is needed.' }),
      }]),
      ...(panel.speechSetup ? [{
        id: 'speech-setup', label: 'Download Kokoro', valueLabel: 'Enter', kind: 'choice' as const,
      }] : []),
      ...(panel.ambientMusic === undefined ? [] : [{
        id: 'ambient', label: 'Background music', kind: 'toggle' as const, checked: panel.ambientMusic,
      }]),
      ...(panel.recognizer ? [{
        id: 'recognizer', label: 'Dictate · Ctrl+D', kind: 'choice' as const, valueLabel: panel.recognizer,
        description: 'Local mic. Pause 500 ms to send in auto mode. Ctrl+D again to review, Esc to cancel.',
      }] : []),
      ...(panel.typing ? [
        { id: 'keys', label: 'Typing volume', kind: 'choice' as const, valueLabel: panel.typing.keys ? panel.typing.keys + '%' : 'Off' },
        { id: 'instrument', label: 'Keyboard sound', kind: 'choice' as const, valueLabel: panel.typing.instrument },
        { id: 'kittens', label: 'Kitten notes', kind: 'choice' as const, valueLabel: panel.typing.kittens ? panel.typing.kittens + '%' : 'Off' },
      ] : []),
    ],
  }];
}

export function moveSettings(panel: SettingsPanel, offset: number): SettingsPanel {
  const count = settingsSections(panel).reduce((sum, section) => sum + section.rows.length, 0);
  const selected = Math.max(0, Math.min(count - 1, panel.selected + offset));
  return selected === panel.selected ? panel : { ...panel, selected };
}

function cycleChoice<T>(choices: readonly T[], current: T, direction: number): T {
  return choices[(choices.indexOf(current) + direction + choices.length) % choices.length] ?? current;
}

function turnAngle(angle: number, direction: number): number {
  return ((angle + 15 * direction + 180 + 360) % 360) - 180;
}

export function selectedSetting(panel: SettingsPanel): string | undefined {
  return settingsSections(panel).flatMap((section) => section.rows)[panel.selected]?.id;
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
    case 'space':
    case 'left':
    case 'right': break;
    default: return panel;
  }
  const direction = key.key === 'left' ? -1 : 1;
  const { cursor, knot } = panel;
  const id = selectedSetting(panel);
  if (id !== undefined && id.startsWith('agent-model:')) {
    const agent = id.slice('agent-model:'.length);
    const models = panel.agentModels?.get(agent);
    const first = models?.[0];
    if (models === undefined || first === undefined) return panel;
    const choice = cycleChoice(models, panel.modelChoices?.get(agent) ?? first, direction);
    return { ...panel, modelChoices: new Map(panel.modelChoices).set(agent, choice) };
  }
  if (id?.startsWith('listener:')) {
    const agent = id.slice('listener:'.length);
    const value = cycleChoice(tendencies, panel.tendencies?.get(agent) ?? 'Normal', direction);
    return { ...panel, tendencies: new Map(panel.tendencies).set(agent, value) };
  }
  switch (id) {
    case 'dynamics': return { ...panel, dynamics: cycleChoice(dynamics, panel.dynamics ?? 'Polite', direction) };
    case 'recognizer': return panel.recognizer ? {
      ...panel, recognizer: cycleChoice(recognizers, panel.recognizer, direction),
    } : panel;
    case 'keys':
    case 'kittens': {
      if (!panel.typing) return panel;
      const level = cycleChoice([0, 10, 20, 40, 60, 80, 100], panel.typing[id], direction);
      return { ...panel, typing: { ...panel.typing, [id]: level } };
    }
    case 'instrument': return panel.typing ? {
      ...panel, typing: { ...panel.typing, instrument: cycleChoice(instruments, panel.typing.instrument, direction) },
    } : panel;
    case 'speech': return {
      ...panel, speechEngine: cycleChoice([undefined, ...(panel.speechEngines ?? [])], panel.speechEngine, direction),
    };
    case 'ambient': return panel.ambientMusic === undefined ? panel : {
      ...panel, ambientMusic: !panel.ambientMusic,
    };
    case 'fps': return { ...panel, fpsVisible: !panel.fpsVisible };
    case 'theme': return { ...panel, light: !panel.light };
    case 'cursor-rate': return {
      ...panel, cursor: { ...cursor, blinkRate: ((Math.round(cursor.blinkRate * 10) + direction + 11) % 11) / 10 },
    };
    case 'cursor-shape': return { ...panel, cursor: { ...cursor, shape: cycleChoice(cursorShapes, cursor.shape, direction) } };
    case 'cursor-effect': return { ...panel, cursor: { ...cursor, effect: cycleChoice(cursorEffects, cursor.effect, direction) } };
    case 'knot-distance': {
      const distance = Math.max(4.5, Math.min(18, Math.round((knot.distance + direction * 0.5) * 10) / 10));
      return { ...panel, knot: { ...knot, distance } };
    }
    case 'knot-yaw': return { ...panel, knot: { ...knot, yaw: turnAngle(knot.yaw, direction) } };
    case 'knot-pitch': return { ...panel, knot: { ...knot, pitch: turnAngle(knot.pitch, direction) } };
    case 'knot-tilt': return { ...panel, knot: { ...knot, tilt: turnAngle(knot.tilt, direction) } };
    case 'knot-mesh': return { ...panel, knot: { ...knot, meshColor: cycleChoice(knotMeshColors, knot.meshColor, direction) } };
    case 'knot-light': return { ...panel, knot: { ...knot, lightColor: cycleChoice(knotLightColors, knot.lightColor, direction) } };
    case 'knot-glow': return { ...panel, knot: { ...knot, glowColor: cycleChoice(knotMeshColors, knot.glowColor, direction) } };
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

export const drawSettingsBlock = component('Settings', 'panel', 'Browse and edit the current Desk preferences.',
  (m, ctx: BijouContext, panel: SettingsPanel, width: number, rows: number, focused: boolean, visible: number = width): Surface => {
    const surface = createWorkspaceSurface(ctx, width, rows);
    if (width <= 0 || rows <= 0) return surface;
    const overlay = ctx.surface('overlay');
    const accent = ctx.semantic(focused ? 'accent' : 'muted');
    surface.fill({ char: ' ', fg: overlay.hex, bg: overlay.bg });
    const contentWidth = Math.max(1, width - 3);
    const header = stringToSurface('Settings  ←/→ Adjust', contentWidth, 1);
    header.fill({ char: ' ', fg: accent.hex, bg: overlay.bg }, 0, 0, contentWidth, 1, { fg: true, bg: true });
    surface.blit(header, 1, 0);
    const height = Math.max(1, rows - 2);
    const { sections, rows: positions, selected, offset } = settingsLayout(panel, contentWidth, height);
    if (m.node) {
      m.describe({ role: 'panel', active: focused, box: [visible - width, 0, width, rows] });
      label(m, [1, 0.3, width - 12, 1.6], 'Settings', 'accent', true);
      button(m, [width - 10, 0.4, 9, 1.5], focused ? 'Close' : 'Focus', 'settings.focus', key(workspaceShortcuts.settings.key));
      const list = m.child('PreferenceList');
      list.describe({ box: [0, 2, width, height] });
      let index = 0;
      for (const section of sections) {
        const top = (positions[index]?.from ?? 0) - offset - 2;
        if (top >= 0 && top < height) label(list, [1, top, contentWidth, 1.5], section.title, 'accent');
        for (const item of section.rows) {
          const position = positions[index++];
          if (!position || position.to <= offset || position.from - offset >= height) continue;
          const y = position.from - offset;
          const row = list.child('Preference');
          row.describe({ box: [1, y, width - 2, position.to - position.from + 0.9], identity: item.id });
          const value = item.valueLabel ?? (item.checked === undefined ? '' : item.checked ? 'On' : 'Off');
          const text = item.label + (value ? '   ·   ' + value : '');
          const selectedRow = focused && selected?.id === item.id;
          const action = 'preference.' + item.id;
          const select = click(1, Math.max(2, y + 2));
          const adjustable = item.kind !== 'info' && item.enabled !== false;
          button(row, [0, 0, width - 2, 1.55], text, action,
            adjustable && selectedRow ? key('enter') : select, selectedRow);
          if (item.description) label(row, [0.5, 1.6, width - 3, position.to - position.from - 0.8], item.description, 'muted');
        }
      }
    }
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
  });
export const drawSettings = tui(drawSettingsBlock);
