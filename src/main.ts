import { createSurface } from '@flyingrobots/bijou';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { isKeyMsg, isResizeMsg, quit, run, type App } from '@flyingrobots/bijou-tui';
import { editDraft, emptyDraft, textEntryBlock, type TextEntryDraft } from './blocks/text-entry.js';

interface Model {
  columns: number;
  rows: number;
  draft: TextEntryDraft;
}

const ctx = initDefaultContext();
const app: App<Model> = {
  init: () => [{ columns: ctx.runtime.columns, rows: ctx.runtime.rows, draft: emptyDraft() }, []],
  update: (msg, model) => {
    if (isResizeMsg(msg)) return [{ ...model, columns: msg.columns, rows: msg.rows }, []];
    if (!isKeyMsg(msg)) return [model, []];
    if (msg.ctrl && msg.key === 'c') return [model, [quit()]];
    return [{ ...model, draft: editDraft(model.draft, msg) }, []];
  },
  view: (model) => {
    const screen = createSurface(model.columns, model.rows);
    const { output: entry } = textEntryBlock.render({
      config: { ctx, columns: model.columns, rows: model.rows },
      slots: { draft: model.draft },
    });
    screen.blit(entry, 0, model.rows - entry.height);
    return screen;
  },
};

await run(app, { ctx });
