import { button, click, key, label, terminal, type Mount } from './view.js';
import { stripAnsi, clipToWidth, defineBlock, markdown, parseAnsiToSurface, stringToSurface, wrapToWidth, type BijouContext, type Surface } from '@flyingrobots/bijou';
import type { KeyMsg, MouseMsg } from '@flyingrobots/bijou-tui';
export interface RecordCard {
  readonly key: string;
  readonly title: string;
  readonly details: string;
  readonly format?: 'text' | 'markdown';
  readonly color?: 'accent' | 'success';
}

export type RecordSnapshot = { readonly status: 'missing' | 'unavailable' }
  | { readonly status: 'ready'; readonly records: readonly RecordCard[] };
import { historyJsonLine, prettyHistoryJson, type JsonLine } from '../ui/history-json.js';
import { drawerProgress, drawerVisibleWidth } from '../ui/drawer-motion.js';
import { createWorkspaceSurface } from '../ui/bijou-workspace.js';

const HEADER_ROWS = 3;
const CARD_ROWS = 6;
const CARD_STRIDE = CARD_ROWS + 1;

interface HistoryDetail {
  readonly title: string;
  readonly markdown?: string;
  readonly lines: readonly JsonLine[];
  readonly longestLine: number;
  readonly top: number;
  readonly left: number;
}

export interface HistoryPanel {
  readonly open: boolean;
  readonly progress: number;
  readonly offset: number;
  readonly selected: number;
  readonly followHead: boolean;
  readonly pan: number;
  readonly snapshot: RecordSnapshot | undefined;
  readonly detail?: HistoryDetail | undefined;
  readonly pendingSnapshot?: RecordSnapshot | undefined;
}

export const initialHistoryPanel: HistoryPanel = { open: false, progress: 0, offset: 0, selected: 0, followHead: true, pan: 0, snapshot: undefined };

export function slideHistory(panel: HistoryPanel, dt: number): HistoryPanel {
  const progress = drawerProgress(panel.open, panel.progress, dt);
  return progress === panel.progress ? panel : { ...panel, progress };
}

export function historyWidths(columns: number, progress: number): { full: number; visible: number } {
  const full = Math.max(0, Math.min(54, Math.floor(columns / 2)));
  return { full, visible: drawerVisibleWidth(full, progress) };
}

function visibleCards(rows: number): number {
  return Math.max(1, Math.ceil((rows - HEADER_ROWS) / CARD_STRIDE));
}

function pageCards(rows: number): number {
  return Math.max(1, Math.floor((rows - HEADER_ROWS + 1) / CARD_STRIDE));
}

function selectHistory(panel: HistoryPanel, rows: number, index: number): HistoryPanel {
  const count = panel.snapshot?.status === 'ready' ? panel.snapshot.records.length : 0;
  const selected = Math.max(0, Math.min(count - 1, index));
  const page = pageCards(rows);
  const offset = Math.max(0, Math.min(count - page, selected, Math.max(panel.offset, selected - page + 1)));
  if (!panel.followHead && selected === panel.selected && offset === panel.offset) return panel;
  return { ...panel, selected, offset, followHead: false, pan: selected === panel.selected ? panel.pan : 0 };
}

function scrollHistoryViewport(panel: HistoryPanel, rows: number, offset: number): HistoryPanel {
  const count = panel.snapshot?.status === 'ready' ? panel.snapshot.records.length : 0;
  const clamped = Math.max(0, Math.min(count - pageCards(rows), offset));
  return clamped === panel.offset ? panel : { ...panel, offset: clamped };
}

function detailRows(rows: number): number {
  return Math.max(1, rows - HEADER_ROWS - 2);
}

function moveDetail(panel: HistoryPanel, detail: HistoryDetail, rows: number, top: number, left: number): HistoryPanel {
  const nextTop = Math.max(0, Math.min(detail.lines.length - detailRows(rows), top));
  const nextLeft = Math.max(0, Math.min(detail.longestLine - 1, left));
  if (nextTop === detail.top && nextLeft === detail.left) return panel;
  return { ...panel, detail: { ...detail, top: nextTop, left: nextLeft } };
}

export function resizeHistory(panel: HistoryPanel, rows: number): HistoryPanel {
  const resized = scrollHistoryViewport(panel, rows, panel.offset);
  const detail = resized.detail;
  return detail === undefined || detail.markdown !== undefined ? resized : moveDetail(resized, detail, rows, detail.top, detail.left);
}

function openHistoryDetail(panel: HistoryPanel): HistoryPanel {
  const record = panel.snapshot?.status === 'ready' ? panel.snapshot.records[panel.selected] : undefined;
  if (record === undefined) return panel;
  const lines = record.format === 'text' || record.format === 'markdown'
    ? record.details.split('\n').map((text) => ({ depth: 0, text }))
    : prettyHistoryJson(record.details);
  const longestLine = lines.reduce((longest, line) => Math.max(longest, line.depth * 2 + line.text.length), 0);
  return { ...panel, followHead: false, detail: {
    title: record.title, lines, longestLine, top: 0, left: 0,
    ...(record.format === 'markdown' ? { markdown: record.details } : {}),
  } };
}

function closeHistoryDetail(panel: HistoryPanel, rows: number): HistoryPanel {
  const { detail: _detail, pendingSnapshot, ...list } = panel;
  return pendingSnapshot === undefined ? list : updateHistory(list, pendingSnapshot, rows);
}

function detailKey(panel: HistoryPanel, detail: HistoryDetail, key: KeyMsg, rows: number): HistoryPanel {
  switch (key.key) {
    case 'escape':
    case 'enter': return closeHistoryDetail(panel, rows);
    case 'j':
    case 'down': return moveDetail(panel, detail, rows, detail.top + 1, detail.left);
    case 'k':
    case 'up': return moveDetail(panel, detail, rows, detail.top - 1, detail.left);
    case 'pageup': return moveDetail(panel, detail, rows, detail.top - detailRows(rows), detail.left);
    case 'pagedown': return moveDetail(panel, detail, rows, detail.top + detailRows(rows), detail.left);
    case 'home': return moveDetail(panel, detail, rows, 0, 0);
    case 'end': return moveDetail(panel, detail, rows, Number.POSITIVE_INFINITY, detail.left);
    case 'h':
    case 'left': return moveDetail(panel, detail, rows, detail.top, detail.left - 8);
    case 'l':
    case 'right': return moveDetail(panel, detail, rows, detail.top, detail.left + 8);
    default: return panel;
  }
}

interface DetailViewport {
  readonly ctx: BijouContext;
  readonly width: number;
}

const markdownDetailCache = new WeakMap<BijouContext, { source: string; width: number; lines: JsonLine[] }>();

function markdownLines(source: string, ctx: BijouContext, width: number): string[] {
  const sanitized = source.split('\n').map(safeText).join('\n');
  return markdown(sanitized, { ctx, width }).split('\n');
}

function layoutMarkdownDetail(detail: HistoryDetail, viewport: DetailViewport | undefined): HistoryDetail {
  if (detail.markdown === undefined || viewport === undefined) return detail;
  const { ctx } = viewport;
  const width = Math.max(1, viewport.width - 5);
  const source = detail.markdown;
  let cached = markdownDetailCache.get(ctx);
  if (cached?.source !== source || cached.width !== width) {
    cached = { source, width, lines: markdownLines(source, ctx, width).map((text) => ({ depth: 0, text })) };
    markdownDetailCache.set(ctx, cached);
  }
  return { ...detail, lines: cached.lines, longestLine: 1, left: 0 };
}

export function historyKey(panel: HistoryPanel, key: KeyMsg, rows: number, viewport?: DetailViewport): HistoryPanel | undefined {
  if (key.ctrl || key.alt) return undefined;
  if (panel.detail !== undefined) {
    const detail = layoutMarkdownDetail(panel.detail, viewport);
    return detailKey(panel, detail, key, rows);
  }
  switch (key.key) {
    case 'enter': return openHistoryDetail(panel);
    case 'k':
    case 'up': return selectHistory(panel, rows, panel.selected - 1);
    case 'j':
    case 'down': return selectHistory(panel, rows, panel.selected + 1);
    case 'pageup': return selectHistory(panel, rows, panel.selected - pageCards(rows));
    case 'pagedown': return selectHistory(panel, rows, panel.selected + pageCards(rows));
    case 'home': return selectHistory(panel, rows, 0);
    case 'end': return selectHistory(panel, rows, Number.POSITIVE_INFINITY);
    case 'h':
    case 'left': return panHistory(panel, -8);
    case 'l':
    case 'right': return panHistory(panel, 8);
    default: return undefined;
  }
}

function panHistory(panel: HistoryPanel, amount: number): HistoryPanel {
  const record = panel.snapshot?.status === 'ready' ? panel.snapshot.records[panel.selected] : undefined;
  if (record === undefined || record.format === 'markdown') return panel;
  let pan = Math.max(0, Math.min(record.details.length - 1, panel.pan + amount));
  // Keep the start of the preview on a Unicode code point boundary.
  const character = record.details.charCodeAt(pan);
  if (character >= 0xdc00 && character <= 0xdfff) pan -= 1;
  return pan === panel.pan ? panel : { ...panel, pan, followHead: false };
}

export function historyMouse(panel: HistoryPanel, mouse: MouseMsg, rows: number, viewport?: DetailViewport): HistoryPanel | undefined {
  if (mouse.action === 'scroll-up' || mouse.action === 'scroll-down') {
    const delta = mouse.action === 'scroll-up' ? -1 : 1;
    const detail = panel.detail;
    if (detail !== undefined) return moveDetail(panel, layoutMarkdownDetail(detail, viewport), rows, detail.top + delta, detail.left);
    const scrolled = scrollHistoryViewport(panel, rows, panel.offset + delta);
    return scrolled === panel ? panel : { ...scrolled, followHead: false };
  }
  if (panel.detail !== undefined || mouse.action !== 'press' || mouse.button !== 'left') return undefined;
  const row = mouse.row - HEADER_ROWS;
  if (row < 0 || row % CARD_STRIDE >= CARD_ROWS) return undefined;
  const index = panel.offset + Math.floor(row / CARD_STRIDE);
  return panel.snapshot?.status === 'ready' && index < panel.snapshot.records.length
    ? selectHistory(panel, rows, index) : undefined;
}

export function updateHistory(panel: HistoryPanel, snapshot: RecordSnapshot, rows: number): HistoryPanel {
  if (panel.detail !== undefined) return { ...panel, pendingSnapshot: snapshot };
  const previous = panel.snapshot;
  if (previous?.status === snapshot.status) {
    if (snapshot.status !== 'ready') return panel;
    if (previous.status === 'ready' && snapshot.records.length === previous.records.length
      && snapshot.records.every(({ key, details }, index) =>
        previous.records[index]?.key === key && previous.records[index]?.details === details)) return panel;
  }

  if (snapshot.status !== 'ready' || snapshot.records.length === 0) {
    return { ...panel, snapshot, selected: 0, offset: 0, followHead: true, pan: 0 };
  }
  if (previous?.status !== 'ready' || panel.followHead) {
    return { ...panel, snapshot };
  }

  // Keep the selected record and top visible card anchored independently.
  const selectedKey = previous.records[panel.selected]?.key;
  const topKey = previous.records[panel.offset]?.key;
  const selectedIndex = snapshot.records.findIndex(({ key }) => key === selectedKey);
  const topIndex = snapshot.records.findIndex(({ key }) => key === topKey);
  return resizeHistory({
    ...panel,
    snapshot,
    selected: selectedIndex >= 0 ? selectedIndex : Math.min(panel.selected, snapshot.records.length - 1),
    offset: topIndex >= 0 ? topIndex : panel.offset,
    pan: selectedIndex >= 0 ? panel.pan : 0,
  }, rows);
}

function safeText(text: string): string {
  return text.replace(/[\p{Cc}\p{Bidi_Control}]/gu, '�');
}

function paintLine(
  surface: Surface, text: string, x: number, y: number, token: { hex: string; bg?: string | undefined },
): void {
  const width = surface.width - x;
  if (width <= 0 || y >= surface.height) return;
  const line = stringToSurface(clipToWidth(text, width), width, 1);
  line.fill({ char: ' ', fg: token.hex, bg: token.bg }, 0, 0, width, 1, { fg: true, bg: true });
  surface.blit(line, x, y);
}

function paintMarkdownLine(surface: Surface, text: string, x: number, y: number, width: number, token: { hex: string; bg?: string | undefined }): void {
  const line = parseAnsiToSurface(text, width, 1);
  for (let col = 0; col < width; col += 1) {
    const cell = line.get(col, 0);
    line.set(col, 0, { ...cell, fg: cell.fg ?? token.hex, bg: cell.bg ?? token.bg });
  }
  surface.blit(line, x, y);
}

function drawSelection(ctx: BijouContext, screen: Surface, top: number, width: number, focused: boolean, height = CARD_ROWS): void {
  if (top >= screen.height) return;
  const ink = { fg: ctx.semantic(focused ? 'accent' : 'muted').hex, bg: ctx.surface('secondary').bg };
  const left = 2;
  const right = left + width - 1;
  const bottom = top + height - 1;
  screen.fill({ ...ink, char: '─' }, left, top, width, 1);
  screen.set(left, top, { ...ink, char: '┌' });
  screen.set(right, top, { ...ink, char: '┐' });
  const sideRows = Math.min(bottom, screen.height) - top - 1;
  if (sideRows > 0) {
    screen.fill({ ...ink, char: '│' }, left, top + 1, 1, sideRows);
    screen.fill({ ...ink, char: '│' }, right, top + 1, 1, sideRows);
  }
  if (bottom < screen.height) {
    screen.fill({ ...ink, char: '─' }, left, bottom, width, 1);
    screen.set(left, bottom, { ...ink, char: '└' });
    screen.set(right, bottom, { ...ink, char: '┘' });
  }
}

export function createRecordListBlock(labels: {
  readonly title: string;
  readonly list: string;
  readonly empty: string;
  readonly missing: string;
  readonly unavailable: string;
  readonly loading: string;
}) {
  let cachedContext: BijouContext | undefined;
  let cachedWidth = 0;
  const cards = new Map<string, { record: RecordCard; surface: Surface; pan: number }>();
  const pool: Surface[] = [];

  const block = defineBlock<{
    ctx: BijouContext; panel: HistoryPanel; width: number; rows: number; focused: boolean;
    mount: Mount; x: number; y: number; originX: number; originY: number;
  }, Surface>({
    metadata: {
      packageName: 'desk', blockName: 'RecordList', family: 'record-list', scale: 'panel', modes: ['interactive'],
      docs: { summary: 'Renders a scrollable list of selectable record cards.' },
      slots: [{ id: 'title', required: true, description: 'Heading for the record list.' }],
    },
    render: ({ config, slots }) => {
      if (config === undefined) throw new Error('RecordList requires a viewport and list state.');
      const { ctx, panel, width, rows, focused } = config;
      const title = slots?.['title'];
      if (typeof title !== 'string') throw new Error('RecordList requires a heading.');
      return { output: render(ctx, panel, width, rows, focused, title, config.mount.child('RecordList'), config.x, config.y, config.originX, config.originY) };
    },
  });
  return (ctx: BijouContext, panel: HistoryPanel, width: number, rows: number, focused = true,
    mount: Mount = terminal, x = 0, y = 0, originX = 0, originY = 0) =>
    block.render({ config: { ctx, panel, width, rows, focused, mount, x, y, originX, originY }, slots: { title: labels.title } }).output;

  function render(ctx: BijouContext, panel: HistoryPanel, width: number, rows: number, focused: boolean, title: string, m: Mount, x: number, y: number, originX: number, originY: number): Surface {
    const screen = createWorkspaceSurface(ctx, width, rows);
    const primary = ctx.surface('primary');
    const secondary = ctx.surface('secondary');
    if (width !== cachedWidth || ctx !== cachedContext) {
      cards.clear();
      pool.length = 0;
      cachedWidth = width;
      cachedContext = ctx;
    }
    const snapshot = panel.snapshot;
    const records = panel.detail === undefined && snapshot?.status === 'ready'
      ? snapshot.records.slice(panel.offset, panel.offset + visibleCards(rows))
      : [];
    const needed = new Set(records.map(({ key }) => key));
    for (const [key, { surface }] of cards) {
      if (needed.has(key)) continue;
      cards.delete(key);
      pool.push(surface);
    }
    // Retain only enough idle slots to fill this viewport after a resize.
    pool.length = Math.min(pool.length, Math.max(0, visibleCards(rows) - cards.size));

    if (width === 0 || rows === 0) return screen;
    if (m.node) {
      m.describe({ role: 'panel', active: focused, box: [x, y, width, rows] });
      label(m, [1, 0.15, width - 11, 1.4], title, 'accent', true);
      if (focused) button(m, [width - 10, 0.1, 9, 1.5], panel.detail ? 'Back' : 'Close', title + '.close', key('escape'));
    }
    screen.fill({ char: '│', fg: ctx.semantic(focused ? 'accent' : 'muted').hex, bg: primary.bg }, 0, 0, 1, rows);
    paintLine(screen, title, 2, 0, focused
      ? { ...primary, hex: ctx.semantic('accent').hex } : primary);
    if (panel.detail !== undefined) {
      const detail = layoutMarkdownDetail(panel.detail, { ctx, width });
      const detailView = m.child('RecordDetail');
      if (m.node) label(detailView, [1, 1.6, width - 2, 1.4], safeText(detail.title));
      paintLine(screen, safeText(detail.title), 2, 1, primary);
      paintLine(screen, detail.markdown === undefined ? '↑/↓ Scroll  ←/→ Pan  Esc Back' : '↑/↓ Scroll  Esc Back', 2, 2, primary);
      const contentWidth = width - 5;
      const boxHeight = rows - HEADER_ROWS;
      if (contentWidth > 0 && boxHeight >= 3) {
        screen.fill({ char: ' ', fg: secondary.hex, bg: secondary.bg }, 2, HEADER_ROWS, width - 3, boxHeight);
        const visible = detailRows(rows);
        const top = Math.max(0, Math.min(detail.top, detail.lines.length - visible));
        for (const [index, line] of detail.lines.slice(top, top + visible).entries()) {
          if (m.node) label(detailView, [1, HEADER_ROWS + index, width - 2, 1],
            detail.markdown === undefined ? historyJsonLine(line, detail.left, contentWidth) : stripAnsi(line.text));
          if (detail.markdown !== undefined) {
            paintMarkdownLine(screen, line.text, 3, HEADER_ROWS + 1 + index, contentWidth, secondary);
          } else {
            const text = historyJsonLine(line, detail.left, contentWidth);
            paintLine(screen, clipToWidth(safeText(text), contentWidth), 3, HEADER_ROWS + 1 + index, secondary);
          }
        }
        drawSelection(ctx, screen, HEADER_ROWS, width - 3, focused, boxHeight);
      }
      return screen;
    }
    const recordCount = snapshot?.status === 'ready' ? snapshot.records.length : 0;
    if (m.node) label(m, [1, 1.6, width - 2, 1.2],
      labels.list + (recordCount ? '   ' + (panel.selected + 1) + '/' + recordCount : ''), 'muted');
    paintLine(screen, recordCount ? `${labels.list}  ${panel.selected + 1}/${recordCount}` : labels.list, 2, 1, primary);
    paintLine(screen, `↑/↓ J/K ${labels.list}  ←/→ H/L Pan`, 2, 2, primary);
    if (records.length === 0) {
      const message = snapshot?.status === 'ready' ? labels.empty
        : snapshot?.status === 'missing' ? labels.missing
          : snapshot?.status === 'unavailable' ? labels.unavailable : labels.loading;
      if (m.node) label(m, [1, HEADER_ROWS, width - 2, 1.4], message);
      paintLine(screen, message, 2, HEADER_ROWS, primary);
    }

    const cardWidth = width - 3;
    for (const [index, record] of records.entries()) {
      if (cardWidth < 1 || rows <= HEADER_ROWS) break;
      const selected = panel.offset + index === panel.selected;
      const pan = selected && record.format !== 'markdown' ? panel.pan : 0;
      if (m.node) {
        const top = HEADER_ROWS + index * CARD_STRIDE;
        const item = m.child('RecordCard');
        item.describe({ role: 'card', box: [1, top, width - 2, CARD_ROWS], active: focused && selected, identity: record.key });
        const choose = click(originX + x + 2, originY + y + top);
        button(item, [0.5, 0.15, cardWidth, 1.6], safeText(record.title), title + '.open.' + index,
          [choose, key('enter')], focused && selected);
        const size = Math.max(1, cardWidth - 2);
        const lines = record.format === 'markdown' ? markdownLines(record.details, ctx, size).map(line => stripAnsi(line))
          : ((pan ? '…' : '') + record.details.slice(pan, pan + size * 5)).split('\n').flatMap(l => wrapToWidth(safeText(l), size));
        lines.slice(0, 3).forEach((line, i) => label(item, [1, 2 + i, size, 1], line));
      }
      const cached = cards.get(record.key);
      const card = cached?.surface ?? pool.pop() ?? createWorkspaceSurface(ctx, cardWidth, CARD_ROWS);
      if (cached?.record.details !== record.details || cached.pan !== pan) {
        card.fill({ char: ' ', fg: secondary.hex, bg: secondary.bg });
        paintLine(card, clipToWidth(safeText(record.title), Math.max(1, cardWidth - 2)), 1, 1, { ...secondary, hex: ctx.semantic(record.color ?? 'accent').hex });
        const previewWidth = Math.max(1, cardWidth - 2);
        if (record.format === 'markdown') {
          const lines = markdownLines(record.details, ctx, previewWidth);
          for (const [lineIndex, line] of lines.slice(0, 3).entries()) {
            paintMarkdownLine(card, line, 1, lineIndex + 2, previewWidth, secondary);
          }
        } else {
          const previewSource = (pan > 0 ? '…' : '') + record.details.slice(pan, pan + previewWidth * 5);
          const lines = previewSource.split('\n').flatMap((line) => wrapToWidth(safeText(line), previewWidth));
          if ((pan + previewWidth * 5 < record.details.length || lines.length > 3)
            && lines[2] !== undefined && previewWidth > 1) {
            lines[2] = clipToWidth(lines[2], previewWidth - 1) + '…';
          }
          for (const [lineIndex, line] of lines.slice(0, 3).entries()) paintLine(card, line, 1, lineIndex + 2, secondary);
        }
        cards.set(record.key, { record, surface: card, pan });
      }
      const top = HEADER_ROWS + index * CARD_STRIDE;
      screen.blit(card, 2, top);
      if (selected && cardWidth >= 2) drawSelection(ctx, screen, top, cardWidth, focused);
    }
    return screen;
  }
}
