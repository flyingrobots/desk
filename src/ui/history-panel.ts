import { clipToWidth, stringToSurface, wrapToWidth, type BijouContext, type Surface } from '@flyingrobots/bijou';
import type { KeyMsg, MouseMsg } from '@flyingrobots/bijou-tui';
import type { HistoryRecord, HistorySnapshot } from '../parley-history.js';
import { createWorkspaceSurface } from './bijou-workspace.js';

const HEADER_ROWS = 3;
const CARD_ROWS = 6;
const CARD_STRIDE = CARD_ROWS + 1;
const SLIDE_SECONDS = 0.25;

export interface HistoryPanel {
  readonly open: boolean;
  readonly progress: number;
  readonly offset: number;
  readonly selected: number;
  readonly followHead: boolean;
  readonly pan: number;
  readonly snapshot: HistorySnapshot | undefined;
}

export const initialHistoryPanel: HistoryPanel = { open: false, progress: 0, offset: 0, selected: 0, followHead: true, pan: 0, snapshot: undefined };

export function slideHistory(panel: HistoryPanel, dt: number): HistoryPanel {
  const progress = panel.open
    ? Math.min(1, panel.progress + dt / SLIDE_SECONDS)
    : Math.max(0, panel.progress - dt / SLIDE_SECONDS);
  return progress === panel.progress ? panel : { ...panel, progress };
}

export function historyWidths(columns: number, progress: number): { full: number; visible: number } {
  const full = Math.max(0, Math.min(54, Math.floor(columns / 2)));
  const eased = progress < 0.5 ? 4 * progress ** 3 : 1 - (-2 * progress + 2) ** 3 / 2;
  return { full, visible: Math.round(full * eased) };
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

export function resizeHistory(panel: HistoryPanel, rows: number): HistoryPanel {
  return scrollHistoryViewport(panel, rows, panel.offset);
}

export function historyKey(panel: HistoryPanel, key: KeyMsg, rows: number): HistoryPanel | undefined {
  if (key.ctrl || key.alt) return undefined;
  switch (key.key) {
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
  if (record === undefined) return panel;
  let pan = Math.max(0, Math.min(record.details.length - 1, panel.pan + amount));
  // Keep the start of the preview on a Unicode code point boundary.
  const character = record.details.charCodeAt(pan);
  if (character >= 0xdc00 && character <= 0xdfff) pan -= 1;
  return pan === panel.pan ? panel : { ...panel, pan, followHead: false };
}

export function historyMouse(panel: HistoryPanel, mouse: MouseMsg, rows: number): HistoryPanel | undefined {
  if (mouse.action === 'scroll-up' || mouse.action === 'scroll-down') {
    const offset = panel.offset + (mouse.action === 'scroll-up' ? -1 : 1);
    const scrolled = scrollHistoryViewport(panel, rows, offset);
    return scrolled === panel ? panel : { ...scrolled, followHead: false };
  }
  if (mouse.action !== 'press' || mouse.button !== 'left') return undefined;
  const row = mouse.row - HEADER_ROWS;
  if (row < 0 || row % CARD_STRIDE >= CARD_ROWS) return undefined;
  const index = panel.offset + Math.floor(row / CARD_STRIDE);
  return panel.snapshot?.status === 'ready' && index < panel.snapshot.records.length
    ? selectHistory(panel, rows, index) : undefined;
}

export function updateHistory(panel: HistoryPanel, snapshot: HistorySnapshot, rows: number): HistoryPanel {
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

function drawSelection(ctx: BijouContext, screen: Surface, top: number, width: number): void {
  if (top >= screen.height) return;
  const ink = { fg: ctx.semantic('accent').hex, bg: ctx.surface('secondary').bg };
  const left = 2;
  const right = left + width - 1;
  const bottom = top + CARD_ROWS - 1;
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

export function createHistoryRenderer() {
  let cachedContext: BijouContext | undefined;
  let cachedWidth = 0;
  const cards = new Map<string, { record: HistoryRecord; surface: Surface; pan: number }>();
  const pool: Surface[] = [];

  return (ctx: BijouContext, panel: HistoryPanel, width: number, rows: number): Surface => {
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
    const records = snapshot?.status === 'ready'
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
    screen.fill({ char: '│', fg: ctx.border('primary').hex, bg: primary.bg }, 0, 0, 1, rows);
    paintLine(screen, 'Parley-vous History Stream', 2, 0, { ...primary, hex: ctx.semantic('accent').hex });
    const recordCount = snapshot?.status === 'ready' ? snapshot.records.length : 0;
    paintLine(screen, recordCount ? `Records  ${panel.selected + 1}/${recordCount}` : 'Records', 2, 1, primary);
    paintLine(screen, '↑/↓ J/K Records  ←/→ H/L Pan', 2, 2, primary);
    if (records.length === 0) {
      const message = snapshot?.status === 'ready' ? 'No records yet'
        : snapshot?.status === 'missing' ? 'No shared history found'
          : snapshot?.status === 'unavailable' ? 'Shared history could not be read' : 'Reading shared history…';
      paintLine(screen, message, 2, HEADER_ROWS, primary);
    }

    const cardWidth = width - 3;
    for (const [index, record] of records.entries()) {
      if (cardWidth < 1 || rows <= HEADER_ROWS) break;
      const selected = panel.offset + index === panel.selected;
      const pan = selected ? panel.pan : 0;
      const cached = cards.get(record.key);
      const card = cached?.surface ?? pool.pop() ?? createWorkspaceSurface(ctx, cardWidth, CARD_ROWS);
      if (cached?.record.details !== record.details || cached.pan !== pan) {
        card.fill({ char: ' ', fg: secondary.hex, bg: secondary.bg });
        paintLine(card, clipToWidth(safeText(record.title), Math.max(1, cardWidth - 2)), 1, 1, { ...secondary, hex: ctx.semantic('accent').hex });
        const previewWidth = Math.max(1, cardWidth - 2);
        const previewSource = (pan > 0 ? '…' : '') + safeText(record.details.slice(pan, pan + previewWidth * 5));
        const lines = wrapToWidth(previewSource, previewWidth);
        if ((pan + previewWidth * 5 < record.details.length || lines.length > 3)
          && lines[2] !== undefined && previewWidth > 1) {
          lines[2] = clipToWidth(lines[2], previewWidth - 1) + '…';
        }
        for (const [lineIndex, line] of lines.slice(0, 3).entries()) paintLine(card, line, 1, lineIndex + 2, secondary);
        cards.set(record.key, { record, surface: card, pan });
      }
      const top = HEADER_ROWS + index * CARD_STRIDE;
      screen.blit(card, 2, top);
      if (selected && cardWidth >= 2) drawSelection(ctx, screen, top, cardWidth);
    }
    return screen;
  };
}
