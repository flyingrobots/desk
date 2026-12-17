import type { BijouContext } from '@flyingrobots/bijou';
import { isKeyMsg, isResizeMsg, quit, type App } from '@flyingrobots/bijou-tui';
import { editDraft } from './blocks/text-entry.js';
import { lowerWorkspace, splitDraft } from './ui/bijou-workspace.js';

export interface DeskCore {
  readDraft(): string;
  replaceDraft(text: string): void;
}

interface Model {
  columns: number;
  rows: number;
  text: string;
  cursor: number;
}

export function createDeskApp(ctx: BijouContext, core: DeskCore): App<Model> {
  const renderWorkspace = lowerWorkspace();
  return {
    init: () => {
      const text = core.readDraft();
      return [{ columns: ctx.runtime.columns, rows: ctx.runtime.rows, text, cursor: text.length }, []];
    },
    update: (msg, model) => {
      if (isResizeMsg(msg)) return [{ ...model, columns: msg.columns, rows: msg.rows }, []];
      if (!isKeyMsg(msg)) return [model, []];
      if (msg.ctrl && msg.key === 'c') return [model, [quit()]];

      const edited = editDraft(splitDraft(model.text, model.cursor), msg);
      const before = edited.before.join('');
      const text = before + edited.after.join('');
      if (text === model.text) return [{ ...model, cursor: before.length }, []];

      core.replaceDraft(text);
      const stored = core.readDraft();
      return [{ ...model, text: stored, cursor: Math.min(before.length, stored.length) }, []];
    },
    view: ({ columns, rows, text, cursor }) => renderWorkspace(ctx, columns, rows, { draft: text }, cursor),
  };
}
