import type { BijouContext } from '@flyingrobots/bijou';
import { createInputStack, isKeyMsg, isResizeMsg, quit, type App, type KeyMsg } from '@flyingrobots/bijou-tui';
import { editDraft } from './blocks/text-entry.js';
import type { DeskEngine, DraftChanged } from './desk-engine.js';
import { lowerWorkspace, splitDraft } from './ui/bijou-workspace.js';

interface Model {
  columns: number;
  rows: number;
  text: string;
  cursor: number;
}

export function createDeskApp(ctx: BijouContext, engine: DeskEngine): App<Model, DraftChanged> {
  const renderWorkspace = lowerWorkspace();
  const input = createInputStack<KeyMsg, KeyMsg | 'quit'>();
  input.push({
    handle: (msg) => msg.ctrl && msg.key === 'c' ? 'quit' : undefined,
  }, { name: 'workspace' });
  input.push({
    handle: (msg) => msg.ctrl || msg.alt ? undefined : msg,
  }, { name: 'text-entry', passthrough: true });

  return {
    init: () => [
      { columns: ctx.runtime.columns, rows: ctx.runtime.rows, text: '', cursor: 0 },
      [(emit) => engine.subscribeToDraft(emit)],
    ],
    update: (msg, model) => {
      if (msg.type === 'draft.changed') {
        return [{ ...model, text: msg.text, cursor: Math.min(model.cursor, msg.text.length) }, []];
      }
      if (isResizeMsg(msg)) return [{ ...model, columns: msg.columns, rows: msg.rows }, []];
      if (!isKeyMsg(msg)) return [model, []];

      const key = input.dispatch(msg);
      if (key === 'quit') return [model, [quit()]];
      if (key === undefined) return [model, []];

      const edited = editDraft(splitDraft(model.text, model.cursor), key);
      const before = edited.before.join('');
      const text = before + edited.after.join('');
      const next = { ...model, cursor: before.length };
      if (text === model.text) return [next, []];

      return [next, [() => {        engine.dispatch({ type: 'draft.replace', text });        return undefined;      }]];
    },
    view: ({ columns, rows, text, cursor }) => renderWorkspace(ctx, columns, rows, { draft: text }, cursor),
  };
}
