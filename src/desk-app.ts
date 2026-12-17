import type { BijouContext } from '@flyingrobots/bijou';
import {
  createInputStack, isFrameScopedMsg, isKeyMsg, isPageScopedMsg, isResizeMsg, quit,
  type App, type FrameModel, type FramedAppMsg, type KeyMsg,
} from '@flyingrobots/bijou-tui';
import { editDraft } from './blocks/text-entry.js';
import type { DeskEngine, DraftChanged } from './desk-engine.js';
import { createWorkspaceSurface, lowerWorkspace, splitDraft } from './ui/bijou-workspace.js';
import { createSettingsView } from './ui/settings.js';

type Message = DraftChanged | FramedAppMsg<never>;
type InputAction = KeyMsg | 'open-editor' | 'close-editor' | 'settings';

interface Model {
  columns: number;
  rows: number;
  text: string;
  cursor: number;
  editorLayer: number | undefined;
  settings: FrameModel<true>;
}

export function createDeskApp(ctx: BijouContext, engine: DeskEngine): App<Model, Message> {
  const renderWorkspace = lowerWorkspace();
  let activeContext = ctx;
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
        editorLayer: undefined, settings: settingsModel,
      }, [...commands, (emit) => engine.subscribeToDraft(emit)]];
    },
    update: (msg, model) => {
      if (isResizeMsg(msg)) {
        const [settingsModel, commands] = settings.update(msg, model.settings);
        return [{ ...model, columns: msg.columns, rows: msg.rows, settings: settingsModel }, commands];
      }
      if (isFrameScopedMsg(msg) || isPageScopedMsg(msg)) {
        const [settingsModel, commands] = settings.update(msg, model.settings);
        return [{ ...model, settings: settingsModel }, commands];
      }
      if (msg.type === 'draft.changed') {
        return [{ ...model, text: msg.text, cursor: Math.min(model.cursor, msg.text.length) }, []];
      }
      if (!isKeyMsg(msg)) return [model, []];
      if (msg.ctrl && msg.key === 'c') return [model, [quit()]];

      if (model.settings.settingsOpen) {
        const [settingsModel, commands] = settings.update(msg, model.settings);
        return [{ ...model, settings: settingsModel }, commands];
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
        engine.dispatch({ type: 'draft.replace', text });
        return undefined;
      }]];
    },
    view: (model) => {
      if (model.settings.settingsOpen) return settings.view(model.settings);
      const { columns, rows, text, cursor, editorLayer } = model;
      if (editorLayer === undefined) return createWorkspaceSurface(activeContext, columns, rows);
      return renderWorkspace(activeContext, columns, rows, { draft: text }, cursor);
    },
  };
}
