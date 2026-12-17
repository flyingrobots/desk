import {
  boxSurface,
  clipToWidth,
  defineBlock,
  graphemeWidth,
  parseAnsiToSurface,
  segmentGraphemes,
  type BijouContext,
  type Surface,
} from '@flyingrobots/bijou';
import type { KeyMsg } from '@flyingrobots/bijou-tui';

export interface TextEntryDraft {
  before: readonly string[];
  after: readonly string[];
}

export function editDraft(draft: TextEntryDraft, { key, ctrl, alt, shift }: KeyMsg): TextEntryDraft {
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
    default: {
      const character = key === 'space' ? ' ' : key;
      if (segmentGraphemes(character).length !== 1 || /[\p{Cc}\p{Cs}]/u.test(character)) return draft;
      const text = shift && /^[a-z]$/.test(character) ? character.toUpperCase() : character;
      return { before: segmentGraphemes(before.join('') + text), after };
    }
  }
}

function renderDraft({ before, after }: TextEntryDraft, width: number): string {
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

function isDraft(value: unknown): value is TextEntryDraft {
  return typeof value === 'object' && value !== null
    && 'before' in value && Array.isArray(value.before)
    && value.before.every((segment: unknown) => typeof segment === 'string')
    && 'after' in value && Array.isArray(value.after)
    && value.after.every((segment: unknown) => typeof segment === 'string');
}

interface TextEntryConfig {
  readonly ctx: BijouContext;
  readonly columns: number;
  readonly rows: number;
}

export const textEntryBlock = defineBlock<TextEntryConfig, Surface>({
  metadata: {
    packageName: 'desk',
    blockName: 'TextEntry',
    family: 'text-entry',
    scale: 'control',
    modes: ['interactive'],
    docs: { summary: 'Renders a focused single-line draft editor.' },
    slots: [{ id: 'draft', required: true, description: 'Text on either side of the cursor.' }],
    composedComponents: ['boxSurface()'],
  },
  render: ({ config, slots }) => {
    if (config === undefined) throw new Error('TextEntry requires editor state and terminal bounds.');
    const draft = slots?.['draft'];
    if (!isDraft(draft)) throw new Error('TextEntry requires a valid draft slot.');
    const { ctx, columns, rows } = config;
    const hasBorder = columns >= 3 && rows >= 3;
    const width = hasBorder ? columns - 2 : columns;
    const line = parseAnsiToSurface(renderDraft(draft, width), width, 1);
    const field = ctx.surface('secondary');
    line.fill({ char: ' ', fg: field.hex, bg: field.bg }, 0, 0, width, 1, { fg: true, bg: true });
    const border = ctx.border('primary');
    return {
      output: hasBorder ? boxSurface(line, {
        ctx,
        width: columns,
        bgToken: field,
        borderToken: { ...border, bg: field.bg },
      }) : line,
    };
  },
});
