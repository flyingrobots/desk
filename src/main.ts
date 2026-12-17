import {
  boxSurface,
  clipToWidth,
  createSurface,
  graphemeWidth,
  parseAnsiToSurface,
  segmentGraphemes,
} from '@flyingrobots/bijou';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { isKeyMsg, isResizeMsg, quit, run, type App, type KeyMsg } from '@flyingrobots/bijou-tui';

interface Draft {
  before: string[];
  after: string[];
}

interface Model {
  columns: number;
  rows: number;
  draft: Draft;
}

function editDraft(draft: Draft, { key, ctrl, alt }: KeyMsg): Draft {
  if (ctrl || alt) return draft;

  const { before, after } = draft;
  const previous = before.at(-1);
  const next = after[0];
  switch (key) {
    case 'left':
      return previous === undefined ? draft : { before: before.slice(0, -1), after: [previous, ...after] };
    case 'right':
      return next === undefined ? draft : { before: [...before, next], after: after.slice(1) };
    case 'home':
      return { before: [], after: [...before, ...after] };
    case 'end':
      return { before: [...before, ...after], after: [] };
    case 'backspace':
      return { before: before.slice(0, -1), after };
    case 'delete':
      return { before, after: after.slice(1) };
    default:
      if (segmentGraphemes(key).length !== 1 || /[\p{Cc}\p{Cs}]/u.test(key)) return draft;
      return { before: segmentGraphemes(before.join('') + key), after };
  }
}

function renderDraft({ before, after }: Draft, width: number): string {
  const next = after[0] ?? ' ';
  const cursor = graphemeWidth(next) > width ? ' ' : next;
  let remaining = width - graphemeWidth(cursor);
  let start = before.length;
  for (const grapheme of before.slice().reverse()) {
    const size = graphemeWidth(grapheme);
    if (size > remaining) break;
    remaining -= size;
    start -= 1;
  }

  const prefix = before.slice(start).join('');
  const suffix = clipToWidth(after.slice(1).join(''), remaining);
  return `${prefix}\x1b[7m${cursor}\x1b[27m${suffix}`;
}

const ctx = initDefaultContext();
const app: App<Model> = {
  init: () => [{ columns: ctx.runtime.columns, rows: ctx.runtime.rows, draft: { before: [], after: [] } }, []],
  update: (msg, model) => {
    if (isResizeMsg(msg)) return [{ ...model, columns: msg.columns, rows: msg.rows }, []];
    if (!isKeyMsg(msg)) return [model, []];
    if (msg.ctrl && msg.key === 'c') return [model, [quit()]];
    return [{ ...model, draft: editDraft(model.draft, msg) }, []];
  },
  view: ({ columns, rows, draft }) => {
    const screen = createSurface(columns, rows);
    const hasBorder = columns >= 3 && rows >= 3;
    const width = hasBorder ? columns - 2 : columns;
    const line = parseAnsiToSurface(renderDraft(draft, width), width, 1);
    const entry = hasBorder ? boxSurface(line, { ctx, width: columns }) : line;
    screen.blit(entry, 0, rows - entry.height);
    return screen;
  },
};

await run(app, { ctx });
