import { workspaceShortcuts } from './shortcuts.js';
import { button, key, type Mount } from './view.js';
import {
  createSurface,
  mix,
  defineBlock,
  graphemeWidth,
  stringToSurface,
  segmentGraphemes,
  type BijouContext,
  type Surface,
} from '@flyingrobots/bijou';
import { cursorAlpha, type CursorAppearance } from '../ui/cursor-appearance.js';
import type { KeyMsg } from '@flyingrobots/bijou-tui';

export interface TextEntryDraft {
  before: readonly string[];
  after: readonly string[];
}

export function editDraft(draft: TextEntryDraft, { key, ctrl, alt, shift }: KeyMsg): TextEntryDraft {
  if (ctrl || alt) return draft;

  if (key === 'enter' && shift) {
    return { before: [...draft.before, '\n'], after: draft.after };
  }

  const { before, after } = draft;
  const previous = before.at(-1);
  const index = before.lastIndexOf('\n') + 1;
  const end = after.indexOf('\n');
  const next = after[0];
  switch (key) {
    case 'left':
      return previous === undefined ? draft : { before: before.slice(0, -1), after: [previous, ...after] };
    case 'right':
      return next === undefined ? draft : { before: [...before, next], after: after.slice(1) };
    case 'home':
      return { before: before.slice(0, index), after: [...before.slice(index), ...after] };
    case 'end':
      return end === -1 ? { before: [...before, ...after], after: [] }
        : { before: [...before, ...after.slice(0, end)], after: after.slice(end) };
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

const MAX_COMPOSER_ROWS = 6;

function* draftUnits(draft: TextEntryDraft): Generator<string | null> {
  yield* draft.before;
  yield null;
  yield* draft.after;
}

function layoutDraft(draft: TextEntryDraft, width: number, maxRows: number, reserveBar: boolean) {
  const lines: string[][] = [[]];
  let cursor: { row: number; column: number; index: number; reserved: boolean } | undefined;
  let column = 0;
  function nextLine(): boolean {
    if (cursor !== undefined && lines.length === maxRows) return false;
    lines.push([]);
    if (lines.length > maxRows) lines.shift();
    column = 0;
    return true;
  }

  function size(unit: string | null): number {
    return unit === null ? 0 : Math.min(graphemeWidth(unit), width);
  }

  function append(unit: string | null, insertBar = false): boolean {
    const cells = unit === null ? Number(insertBar) : size(unit);
    if ((column + cells > width || (unit === null && column === width)) && !nextLine()) return false;
    if (unit === null) cursor = { row: lines.length - 1, column, index: lines.at(-1)?.length ?? 0, reserved: insertBar };
    if (unit !== null || insertBar) {
      lines.at(-1)?.push(unit === null ? ' ' : graphemeWidth(unit) > width ? '�' : unit);
    }
    column += cells;
    return true;
  }

  const word: (string | null)[] = [];
  let wordWidth = 0;
  function appendWord(): boolean {
    if (wordWidth > 0 && wordWidth <= width && column + wordWidth > width && !nextLine()) return false;
    // Reserve space for the bar only when it won't split a word that fits.
    const insertBar = reserveBar && (column + wordWidth < width || word.at(-1) === null || wordWidth > width);
    for (const unit of word) {
      if (!append(unit, insertBar)) return false;
    }
    word.length = 0;
    wordWidth = 0;
    return true;
  }

  function finish() {
    return { lines, cursor: cursor ?? { row: lines.length - 1, column: 0, index: 0, reserved: false } };
  }

  for (const unit of draftUnits(draft)) {
    if (unit === null || !/^\s+$/u.test(unit)) {
      word.push(unit);
      wordWidth += size(unit);
      continue;
    }
    if (!appendWord()) return finish();
    if (/^[\r\n]+$/u.test(unit)) {
      if (!nextLine()) return finish();
    } else if (column + size(unit) <= width && !append(unit)) {
      return finish();
    }
  }
  appendWord();
  return finish();
}

function isDraft(value: unknown): value is TextEntryDraft {
  return typeof value === 'object' && value !== null
    && 'before' in value && Array.isArray(value.before)
    && value.before.every((segment: unknown) => typeof segment === 'string')
    && 'after' in value && Array.isArray(value.after)
    && value.after.every((segment: unknown) => typeof segment === 'string');
}

interface TextEntryConfig {
  readonly mount?: Mount;
  readonly ctx: BijouContext;
  readonly columns: number;
  readonly rows: number;
  readonly cursor: CursorAppearance;
  readonly cursorTime: number;
  readonly focused?: boolean;
}

export const textEntryBlock = defineBlock<TextEntryConfig, Surface>({
  metadata: {
    packageName: 'desk',
    blockName: 'TextEntry',
    family: 'text-entry',
    scale: 'control',
    modes: ['interactive'],
    docs: { summary: 'Renders a focused prompt with a bounded multiline viewport.' },
    slots: [{ id: 'draft', required: true, description: 'Text on either side of the cursor.' }],
  },
  render: ({ config, slots }) => {
    if (config === undefined) throw new Error('TextEntry requires editor state and terminal bounds.');
    const draft = slots?.['draft'];
    if (!isDraft(draft)) throw new Error('TextEntry requires a valid draft slot.');
    const { ctx, columns, rows } = config;
    if (columns === 0 || rows === 0) return { output: createSurface(0, 0) };
    const padding = rows >= 3 ? 1 : 0;
    const prefix = ':: '.slice(0, Math.max(0, columns - 1));
    const width = Math.max(1, columns - prefix.length);
    const { lines, cursor } = layoutDraft(
      draft, width, Math.max(1, Math.min(MAX_COMPOSER_ROWS, rows - 2 * padding)), config.focused !== false && config.cursor.shape === 'bar',
    );
    if (config.mount?.node) {
      const m = config.mount.child('TextEntry');
      const focused = config.focused !== false;
      m.describe({ role: 'input', active: focused, box: [0, 0, columns, lines.length + 2 * padding] });
      lines.forEach((line, i) => {
        const value = i !== cursor.row || !focused ? line.join('')
          : line.slice(0, cursor.index).join('') + '▏' + line.slice(cursor.index + Number(cursor.reserved)).join('');
        m.child('DraftLine').describe({ role: 'text', box: [1, padding + i, columns - 2, 1], label: value });
      });
      if (columns >= 20 && !focused && !draft.before.length && !draft.after.length) button(m, [1, 0.4, 12, 1.7], workspaceShortcuts.compose.label, 'entry.open', key(workspaceShortcuts.compose.key));
    }
    const field = ctx.surface('secondary');
    const accent = ctx.semantic('accent');
    const text = lines.map((line, index) =>
      (index === 0 ? prefix : ' '.repeat(prefix.length)) + line.join('')).join('\n');
    const blank = '\n'.repeat(padding);
    const output = stringToSurface(blank + text + blank, columns, lines.length + 2 * padding);
    output.fill({ char: ' ', fg: field.hex, bg: field.bg, empty: false, opacity: 1 },
      0, 0, output.width, output.height, { fg: true, bg: true, alpha: true });
    output.fill({ char: ' ', fg: accent.hex }, 0, padding, Math.min(2, prefix.length), 1, { fg: true });

    const x = cursor.column + prefix.length;
    const y = cursor.row + padding;
    const cell = { ...output.get(x, y), fgRGB: undefined, bgRGB: undefined };
    const opacity = config.focused === false ? 0 : cursorAlpha(config.cursor, config.cursorTime);
    if (opacity > 0) {
      const ink = mix({ hex: field.bg ?? field.hex }, accent, opacity).hex;
      if (config.cursor.shape === 'box') {
        const textInk = mix(field, { hex: field.bg ?? field.hex }, opacity).hex;
        output.set(x, y, { ...cell, bg: ink, fg: textInk });
      } else if (config.cursor.shape === 'underscore') {
        const underlineInk = cell.char === ' ' ? ink : mix(field, accent, opacity).hex;
        output.set(x, y, {
          ...cell, char: cell.char === ' ' ? '▁' : cell.char, fg: underlineInk, modifiers: ['underline'],
        });
      } else {
        output.set(x, y, { ...cell, char: cell.char === ' ' ? '▏' : cell.char, fg: ink });
      }
    }
    return { output };
  },
});
