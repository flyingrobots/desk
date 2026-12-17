import type { BijouContext } from '@flyingrobots/bijou';
import {
  createInputStack, isFrameScopedMsg, isKeyMsg, isMouseMsg, isPageScopedMsg, isPulseMsg, isResizeMsg, quit,
  type App, type Cmd, type CommandPaletteState, type FrameModel, type FramedAppMsg, type KeyMsg,
} from '@flyingrobots/bijou-tui';
import { editDraft } from './blocks/text-entry.js';
import type { HistorySnapshot, ReadHistory } from './parley-history.js';
import type { DeskEngine, DraftChanged, PromptSubmitted } from './desk-engine.js';
import { createWorkspaceSurface, lowerWorkspace, splitDraft } from './ui/bijou-workspace.js';
import { drawDebugPalette, openDebugPalette, updateDebugPalette, type DeskView } from './ui/debug-palette.js';
import { drawThemePlayground, scrollThemePlayground } from './ui/theme-playground.js';
import {
  createHistoryRenderer, historyKey, historyMouse, historyWidths, initialHistoryPanel, resizeHistory,
  slideHistory, updateHistory, type HistoryPanel,
} from './ui/history-panel.js';
import { defaultCursor, type CursorAppearance } from './ui/cursor-appearance.js';
import { drawPromptFlash, PROMPT_FLASH_SECONDS } from './ui/prompt-flash.js';
import { createSettingsView, type CursorSetting } from './ui/settings.js';
import { paintStarfield, STARFIELD_FRAME_SECONDS } from './ui/starfield.js';
import { cycleView, dismissView, focusView, initialViewFocus, type ViewFocus } from './ui/view-focus.js';

type Message = DraftChanged | PromptSubmitted | FramedAppMsg<CursorSetting> | { type: 'history.snapshot'; snapshot: HistorySnapshot };
type InputAction = KeyMsg | 'open-editor' | 'close-editor';

interface Model {
  columns: number;
  rows: number;
  text: string;
  basis?: string | undefined;
  cursor: number;
  editorLayer: number | undefined;
  settings: FrameModel<CursorAppearance>;
  view: DeskView;
  palette: CommandPaletteState | undefined;
  themeScroll: number;
  starTime: number;
  history: HistoryPanel;
  focus: ViewFocus;
  cursorTime: number;
  flash?: { text: string; age: number } | undefined;
}

export function createDeskApp(
  ctx: BijouContext, engine: DeskEngine, readHistory: ReadHistory = async () => ({ status: 'missing' }),
): App<Model, Message> {
  const renderWorkspace = lowerWorkspace();
  let activeContext = ctx;
  let pendingStarTime = 0;
  const renderHistory = createHistoryRenderer();
  let historyPollTime = 0;
  let historyReadPending = false;
  function refreshHistory(commands: Cmd<Message>[]): void {
    if (historyReadPending) return;
    historyReadPending = true;
    historyPollTime = 0;
    commands.push(async () => {
      try {
        return { type: 'history.snapshot', snapshot: await readHistory() };
      } catch {
        return { type: 'history.snapshot', snapshot: { status: 'unavailable' } };
      }
    });
  }
  const settings = createSettingsView(ctx, (theme) => { activeContext = theme; });
  const input = createInputStack<KeyMsg, InputAction>();
  input.push({
    handle(msg) {
      if (msg.ctrl || msg.alt || msg.shift) return undefined;
      if (msg.key === 'i') return 'open-editor';
      return undefined;
    },
  }, { name: 'workspace' });

  return {
    init: () => {
      const [settingsModel, commands] = settings.init();
      return [{
        columns: ctx.runtime.columns, rows: ctx.runtime.rows, text: '', cursor: 0,
        editorLayer: undefined, settings: settingsModel, view: 'workspace', palette: undefined, themeScroll: 0, starTime: 0,
        history: initialHistoryPanel, focus: initialViewFocus, cursorTime: 0,
      }, [...commands, (emit) => engine.subscribeToDraft(emit)]];
    },
    update: (msg, model) => {
      if (isPulseMsg(msg)) {
        const commands: Cmd<Message>[] = [];
        const history = slideHistory(model.history, msg.dt);
        if (history.open) {
          historyPollTime += msg.dt;
          if (historyPollTime >= 0.75) refreshHistory(commands);
        }
        let next = history === model.history ? model : { ...model, history };
        if (model.flash !== undefined) {
          const age = model.flash.age + msg.dt;
          next = { ...next, flash: age >= PROMPT_FLASH_SECONDS ? undefined : { ...model.flash, age } };
        }
        const appearance = model.settings.pageModels['workspace'] ?? defaultCursor;
        if (model.focus.active === 'main' && model.editorLayer !== undefined && appearance.blinkRate > 0) {
          next = { ...next, cursorTime: model.cursorTime + msg.dt };
        }
        if (next.view !== 'workspace' || next.focus.active === 'settings') return [next, commands];
        pendingStarTime += Math.min(msg.dt, 0.12);
        if (pendingStarTime < STARFIELD_FRAME_SECONDS) return [next, commands];
        const starTime = model.starTime + pendingStarTime;
        pendingStarTime = 0;
        return [{ ...next, starTime }, commands];
      }
      if (isResizeMsg(msg)) {
        const [settingsModel, commands] = settings.update(msg, model.settings);
        const { visible } = historyWidths(msg.columns, model.history.progress);
        const themeScroll = scrollThemePlayground(activeContext, msg.columns - visible, msg.rows, model.themeScroll);
        return [{ ...model, columns: msg.columns, rows: msg.rows, settings: settingsModel, themeScroll, history: resizeHistory(model.history, msg.rows) }, commands];
      }
      if (isFrameScopedMsg(msg) || isPageScopedMsg(msg)) {
        const [settingsModel, commands] = settings.update(msg, model.settings);
        const focus = settingsModel.settingsOpen ? model.focus : dismissView(model.focus, 'settings');
        return [{ ...model, settings: settingsModel, focus }, commands];
      }
      if (msg.type === 'draft.changed') {
        return [{ ...model, text: msg.text, basis: msg.basis, cursor: Math.min(model.cursor, msg.text.length) }, []];
      }
      if (msg.type === 'prompt.submitted') {
        return [{ ...model, flash: { text: msg.text, age: 0 } }, []];
      }
      if (msg.type === 'history.snapshot') {
        historyReadPending = false;
        const history = updateHistory(model.history, msg.snapshot, model.rows);
        return [history === model.history ? model : { ...model, history }, []];
      }
      const active = model.focus.active;
      if (isMouseMsg(msg) && active !== 'palette' && active !== 'settings') {
        const { visible } = historyWidths(model.columns, model.history.progress);
        const inHistory = model.history.open && visible > 0 && msg.col >= model.columns - visible;
        const wheel = msg.action === 'scroll-up' || msg.action === 'scroll-down';
        if (inHistory || (wheel && active === 'history')) {
          const history = historyMouse(model.history, msg, model.rows) ?? model.history;
          const focus = msg.action === 'press' && msg.button === 'left'
            ? focusView(model.focus, 'history') : model.focus;
          return [history === model.history && focus === model.focus ? model : { ...model, history, focus }, []];
        } else if (msg.action === 'press' && msg.button === 'left') {
          const focus = focusView(model.focus, 'main');
          return [focus === model.focus ? model : { ...model, focus }, []];
        }
      }
      if (!isKeyMsg(msg)) return [model, []];
      if (msg.ctrl && msg.key === 'c') return [model, [quit()]];
      if (!msg.ctrl && !msg.alt && msg.key === 'tab') {
        const focus = cycleView(model.focus, msg.shift);
        return [focus === model.focus ? model : { ...model, focus, cursorTime: 0 }, []];
      }

      if (!msg.ctrl && !msg.alt && !msg.shift && msg.key === 'f2') {
        if (model.settings.settingsOpen && active !== 'settings') {
          return [{ ...model, focus: focusView(model.focus, 'settings') }, []];
        }
        const [settingsModel, commands] = settings.update(msg, model.settings);
        const focus = settingsModel.settingsOpen
          ? focusView(model.focus, 'settings') : dismissView(model.focus, 'settings');
        return [{ ...model, settings: settingsModel, focus }, commands];
      }
      if (!msg.ctrl && !msg.alt && !msg.shift && msg.key === 'f5') {
        return [{
          ...model,
          palette: model.palette ?? openDebugPalette(model.rows),
          focus: focusView(model.focus, 'palette'),
        }, []];
      }
      if (msg.ctrl && !msg.alt && msg.key === 'p') {
        const open = !model.history.open;
        const commands: Cmd<Message>[] = [];
        if (open) refreshHistory(commands);
        const focus = open ? focusView(model.focus, 'history') : dismissView(model.focus, 'history');
        return [{ ...model, focus, history: { ...model.history, open } }, commands];
      }

      if (active === 'settings') {
        const [settingsModel, commands] = settings.update(msg, model.settings);
        const focus = settingsModel.settingsOpen ? model.focus : dismissView(model.focus, 'settings');
        return [{ ...model, settings: settingsModel, focus }, commands];
      }

      if (active === 'palette' && model.palette !== undefined) {
        const { palette, view } = updateDebugPalette(model.palette, msg);
        const underlying = palette === undefined ? dismissView(model.focus, 'palette') : model.focus;
        if (view === undefined) return [{ ...model, palette, focus: underlying }, []];
        if (view === 'parley-history') {
          const commands: Cmd<Message>[] = [];
          refreshHistory(commands);
          return [{
            ...model, palette, focus: focusView(underlying, 'history'),
            history: { ...model.history, open: true },
          }, commands];
        }
        return [{ ...model, palette, view, focus: focusView(underlying, 'main'), themeScroll: 0 }, []];
      }

      if (active === 'history') {
        const history = historyKey(model.history, msg, model.rows);
        if (history !== undefined) return [history === model.history ? model : { ...model, history }, []];
        if (msg.key === 'escape' && !msg.ctrl && !msg.alt) {
          return [{
            ...model, history: { ...model.history, open: false }, focus: dismissView(model.focus, 'history'),
          }, []];
        }
        return [model, []];
      }

      if (model.view === 'theme-playground') {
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
          ...model, themeScroll: scrollThemePlayground(
            activeContext, model.columns - historyWidths(model.columns, model.history.progress).visible, model.rows, offset,
          ),
        }, []];
      }

      const action = input.dispatch(msg);
      if (action === 'open-editor') {
        const editorLayer = input.push({
          handle: (key) => key.key === 'escape' && !key.ctrl && !key.alt ? 'close-editor' : key,
        }, { name: 'text-entry' });
        return [{ ...model, editorLayer, cursorTime: 0 }, []];
      }
      if (action === 'close-editor' && model.editorLayer !== undefined) {
        input.remove(model.editorLayer);
        return [{ ...model, editorLayer: undefined }, []];
      }
      if (typeof action !== 'object') return [model, []];

      if (action.key === 'enter' && !action.ctrl && !action.alt && !action.shift) {
        return [model, [() => {
          const submitted = engine.dispatch({ type: 'prompt.submit', text: model.text });
          if (submitted !== undefined) engine.dispatch({ type: 'draft.replace', text: '', basis: model.basis });
          return submitted;
        }]];
      }

      const editingKey = action.ctrl && !action.alt && action.key === 'o'
        ? { ...action, key: 'enter', ctrl: false, shift: true } : action;
      const edited = editDraft(splitDraft(model.text, model.cursor), editingKey);
      const before = edited.before.join('');
      const text = before + edited.after.join('');
      const next = { ...model, cursor: before.length, cursorTime: 0 };
      if (text === model.text) return [next, []];
      return [next, [() => {
        engine.dispatch({ type: 'draft.replace', text, basis: model.basis });
        return undefined;
      }]];
    },
    view: (model) => {
      if (model.focus.active === 'settings') return settings.view(model.settings);
      const { columns, rows, text, cursor, editorLayer } = model;
      const { full, visible } = historyWidths(columns, model.history.progress);
      const workspaceWidth = columns - visible;
      const workspace = model.view === 'theme-playground'
        ? drawThemePlayground(activeContext, workspaceWidth, rows, model.themeScroll)
        : createWorkspaceSurface(activeContext, workspaceWidth, rows);
      if (model.view === 'workspace') {
        paintStarfield(activeContext, workspace, model.starTime);
        if (model.flash !== undefined) drawPromptFlash(activeContext, workspace, model.flash.text, model.flash.age);
        if (editorLayer !== undefined) {
          renderWorkspace(activeContext, workspaceWidth, rows, { draft: text }, cursor, workspace,
            model.settings.pageModels['workspace'] ?? defaultCursor, model.cursorTime, model.focus.active === 'main');
        }
      }
      let screen = workspace;
      if (visible > 0) {
        screen = createWorkspaceSurface(activeContext, columns, rows);
        screen.blit(workspace, 0, 0);
        screen.blit(renderHistory(activeContext, model.history, full, rows, model.focus.active === 'history'), workspaceWidth, 0, 0, 0, visible, rows);
      } else {
        renderHistory(activeContext, initialHistoryPanel, 0, 0);
      }
      return model.focus.active === 'palette' && model.palette !== undefined
        ? drawDebugPalette(activeContext, screen, model.palette) : screen;
    },
  };
}
