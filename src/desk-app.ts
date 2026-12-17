import { createSurface, segmentGraphemes, type BijouContext } from '@flyingrobots/bijou';
import { isKeyMsg, isResizeMsg, quit, type App } from '@flyingrobots/bijou-tui';
import { editDraft, textEntryBlock, type TextEntryDraft } from './blocks/text-entry.js';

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

function entryDraft({ text, cursor }: Model): TextEntryDraft {
  return {
    before: segmentGraphemes(text.slice(0, cursor)),
    after: segmentGraphemes(text.slice(cursor)),
  };
}

export function createDeskApp(ctx: BijouContext, core: DeskCore): App<Model> {
  return {
    init: () => {
      const text = core.readDraft();
      return [{ columns: ctx.runtime.columns, rows: ctx.runtime.rows, text, cursor: text.length }, []];
    },
    update: (msg, model) => {
      if (isResizeMsg(msg)) return [{ ...model, columns: msg.columns, rows: msg.rows }, []];
      if (!isKeyMsg(msg)) return [model, []];
      if (msg.ctrl && msg.key === 'c') return [model, [quit()]];

      const edited = editDraft(entryDraft(model), msg);
      const before = edited.before.join('');
      const text = before + edited.after.join('');
      if (text === model.text) return [{ ...model, cursor: before.length }, []];

      core.replaceDraft(text);
      const stored = core.readDraft();
      return [{ ...model, text: stored, cursor: Math.min(before.length, stored.length) }, []];
    },
    view: (model) => {
      const screen = createSurface(model.columns, model.rows);
      const { output: entry } = textEntryBlock.render({
        config: { ctx, columns: model.columns, rows: model.rows },
        slots: { draft: entryDraft(model) },
      });
      screen.blit(entry, 0, model.rows - entry.height);
      return screen;
    },
  };
}
