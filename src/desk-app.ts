import type { BijouContext } from '@flyingrobots/bijou';
import {
  createInputStack, isFrameScopedMsg, isKeyMsg, isPageScopedMsg, isPulseMsg, isResizeMsg, quit,
  type App, type CommandPaletteState, type FrameModel, type FramedAppMsg, type KeyMsg,
} from '@flyingrobots/bijou-tui';
import { editDraft } from './blocks/text-entry.js';
import type { DeskEngine, DraftChanged } from './desk-engine.js';
import { createWorkspaceSurface, lowerWorkspace, splitDraft } from './ui/bijou-workspace.js';
import { drawDebugPalette, openDebugPalette, updateDebugPalette, type DeskView } from './ui/debug-palette.js';
import { drawThemePlayground, scrollThemePlayground } from './ui/theme-playground.js';
import { createSettingsView } from './ui/settings.js';
import { paintStarfield, STARFIELD_FRAME_SECONDS } from './ui/starfield.js';

type Message = DraftChanged | FramedAppMsg<never>;
type InputAction = KeyMsg | 'open-editor' | 'close-editor' | 'settings';

interface Model {
  columns: number;
  rows: number;
  text: string;
  basis?: string | undefined;
  cursor: number;
  editorLayer: number | undefined;
  settings: FrameModel<true>;
  view: DeskView;
  palette: CommandPaletteState | undefined;
  themeScroll: number;
  starTime: number;
}

export function createDeskApp(ctx: BijouContext, engine: DeskEngine): App<Model, Message> {
  const renderWorkspace = lowerWorkspace();
  let activeContext = ctx;
  let pendingStarTime = 0;
  const settings = createSettingsView(ctx, (theme) => { activeContext = theme; });
  const input = createInputStack<KeyMsg, InputAction>();
  input.push({
    handle(msg) {
      if (msg.ctrl || msg.alt || msg.shift) return undefined;
      if (msg.key === 'i') return 'open-editor';
      if (msg.key === 'f2') return 'settings';
      return undefined;
    },
  }, { name: 'workspace' });

  return {
    init: () => {
      const [settingsModel, commands] = settings.init();
      return [{
        columns: ctx.runtime.columns, rows: ctx.runtime.rows, text: '', cursor: 0,
        editorLayer: undefined, settings: settingsModel, view: 'workspace', palette: undefined, themeScroll: 0, starTime: 0,
      }, [...commands, (emit) => engine.subscribeToDraft(emit)]];
    },
    update: (msg, model) => {
      if (isPulseMsg(msg)) {
        if (model.view !== 'workspace' || model.settings.settingsOpen) return [model, []];
        pendingStarTime += Math.min(msg.dt, 0.12);
        if (pendingStarTime < STARFIELD_FRAME_SECONDS) return [model, []];
        const starTime = model.starTime + pendingStarTime;
        pendingStarTime = 0;
        return [{ ...model, starTime }, []];
      }
      if (isResizeMsg(msg)) {
        const [settingsModel, commands] = settings.update(msg, model.settings);
        const themeScroll = scrollThemePlayground(activeContext, msg.columns, msg.rows, model.themeScroll);
        return [{ ...model, columns: msg.columns, rows: msg.rows, settings: settingsModel, themeScroll }, commands];
      }
      if (isFrameScopedMsg(msg) || isPageScopedMsg(msg)) {
        const [settingsModel, commands] = settings.update(msg, model.settings);
        return [{ ...model, settings: settingsModel }, commands];
      }
      if (msg.type === 'draft.changed') {
        return [{ ...model, text: msg.text, basis: msg.basis, cursor: Math.min(model.cursor, msg.text.length) }, []];
      }
      if (!isKeyMsg(msg)) return [model, []];
      if (msg.ctrl && msg.key === 'c') return [model, [quit()]];

      if (model.settings.settingsOpen) {
        const [settingsModel, commands] = settings.update(msg, model.settings);
        return [{ ...model, settings: settingsModel }, commands];
      }

      if (model.palette !== undefined) {
        const { palette, view } = updateDebugPalette(model.palette, msg);
        if (view === undefined) return [{ ...model, palette }, []];
        if (model.editorLayer !== undefined) input.remove(model.editorLayer);
        return [{ ...model, palette, view, editorLayer: undefined, themeScroll: 0 }, []];
      }
      if (msg.ctrl && !msg.alt && msg.key === 'p') {
        return [{ ...model, palette: openDebugPalette(model.rows) }, []];
      }

      if (model.view === 'theme-playground' && msg.key !== 'f2') {
        if (msg.ctrl || msg.alt) return [model, []];
        if (msg.key === 'escape') return [{ ...model, view: 'workspace' }, []];
        const page = Math.max(1, model.rows - 3);
        const offsets: Record<string, number> = {
          up: model.themeScroll - 3,
          down: model.themeScroll + 3,
          pageup: model.themeScroll - page,
          pagedown: model.themeScroll + page,
          home: 0,
          end: Number.POSITIVE_INFINITY,
        };
        const offset = offsets[msg.key];
        if (offset === undefined) return [model, []];
        return [{
          ...model, themeScroll: scrollThemePlayground(activeContext, model.columns, model.rows, offset),
        }, []];
      }

      const action = input.dispatch(msg);
      if (action === 'settings') {
        const [settingsModel, commands] = settings.update(msg, model.settings);
        return [{ ...model, settings: settingsModel }, commands];
      }
      if (action === 'open-editor') {
        const editorLayer = input.push({
          handle: (key) => key.key === 'escape' && !key.ctrl && !key.alt ? 'close-editor' : key,
        }, { name: 'text-entry' });
        return [{ ...model, editorLayer }, []];
      }
      if (action === 'close-editor' && model.editorLayer !== undefined) {
        input.remove(model.editorLayer);
        return [{ ...model, editorLayer: undefined }, []];
      }
      if (typeof action !== 'object') return [model, []];

      const edited = editDraft(splitDraft(model.text, model.cursor), action);
      const before = edited.before.join('');
      const text = before + edited.after.join('');
      const next = { ...model, cursor: before.length };
      if (text === model.text) return [next, []];
      return [next, [() => {
        engine.dispatch({ type: 'draft.replace', text, basis: model.basis });
        return undefined;
      }]];
    },
    view: (model) => {
      if (model.settings.settingsOpen) return settings.view(model.settings);
      const { columns, rows, text, cursor, editorLayer } = model;
      const screen = model.view === 'theme-playground'
        ? drawThemePlayground(activeContext, columns, rows, model.themeScroll)
        : createWorkspaceSurface(activeContext, columns, rows);
      if (model.view === 'workspace') {
        paintStarfield(activeContext, screen, model.starTime);
        if (editorLayer !== undefined) renderWorkspace(activeContext, columns, rows, { draft: text }, cursor, screen);
      }
      return model.palette === undefined ? screen : drawDebugPalette(activeContext, screen, model.palette);
    },
  };
}
