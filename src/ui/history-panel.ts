import { clipToWidth, stringToSurface, wrapToWidth, type BijouContext, type Surface } from '@flyingrobots/bijou';
import type { KeyMsg } from '@flyingrobots/bijou-tui';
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
  readonly snapshot: HistorySnapshot | undefined;
}

export const initialHistoryPanel: HistoryPanel = { open: false, progress: 0, offset: 0, snapshot: undefined };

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

function maxOffset(snapshot: HistorySnapshot | undefined, rows: number): number {
  return snapshot?.status === 'ready' ? Math.max(0, snapshot.records.length - pageCards(rows)) : 0;
}

export function scrollHistory(panel: HistoryPanel, rows: number, amount: number): HistoryPanel {
  const offset = Math.max(0, Math.min(maxOffset(panel.snapshot, rows), panel.offset + amount));
  return offset === panel.offset ? panel : { ...panel, offset };
}

export function historyScrollAmount(key: KeyMsg, rows: number): number | undefined {
  if (key.ctrl || key.alt) return undefined;
  switch (key.key) {
    case 'up': return -1;
    case 'down': return 1;
    case 'pageup': return -pageCards(rows);
    case 'pagedown': return pageCards(rows);
    case 'home': return Number.NEGATIVE_INFINITY;
    case 'end': return Number.POSITIVE_INFINITY;
    default: return undefined;
  }
}

export function updateHistory(panel: HistoryPanel, snapshot: HistorySnapshot, rows: number): HistoryPanel {
  const previous = panel.snapshot;
  if (previous?.status === snapshot.status) {
    if (snapshot.status !== 'ready') return panel;
    if (previous.status === 'ready' && snapshot.records.length === previous.records.length
      && snapshot.records.every(({ key, details }, index) =>
        previous.records[index]?.key === key && previous.records[index]?.details === details)) return panel;
  }

  // Follow new records at the top. Keep the current card anchored when reading older records.
  const anchor = panel.offset > 0 && previous?.status === 'ready'
    ? previous.records[panel.offset]?.key : undefined;
  const anchored = anchor !== undefined && snapshot.status === 'ready'
    ? snapshot.records.findIndex(({ key }) => key === anchor) : -1;
  return scrollHistory({ ...panel, snapshot, offset: anchored < 0 ? panel.offset : anchored }, rows, 0);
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

export function createHistoryRenderer() {
  let cachedContext: BijouContext | undefined;
  let cachedWidth = 0;
  const cards = new Map<string, { record: HistoryRecord; surface: Surface }>();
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
    paintLine(screen, 'Records', 2, 1, primary);
    if (records.length === 0) {
      const message = snapshot?.status === 'ready' ? 'No records yet'
        : snapshot?.status === 'missing' ? 'Shared history is off or absent'
          : snapshot?.status === 'unavailable' ? 'Shared history could not be read' : 'Reading shared history…';
      paintLine(screen, message, 2, HEADER_ROWS, primary);
    }

    const cardWidth = width - 3;
    for (const [index, record] of records.entries()) {
      if (cardWidth < 1 || rows <= HEADER_ROWS) break;
      const cached = cards.get(record.key);
      const card = cached?.surface ?? pool.pop() ?? createWorkspaceSurface(ctx, cardWidth, CARD_ROWS);
      if (cached?.record.details !== record.details) {
        card.fill({ char: ' ', fg: secondary.hex, bg: secondary.bg });
        paintLine(card, safeText(record.title), 1, 1, { ...secondary, hex: ctx.semantic('accent').hex });
        const previewWidth = Math.max(1, cardWidth - 2);
        const previewSource = safeText(record.details.slice(0, previewWidth * 5));
        const lines = wrapToWidth(previewSource, previewWidth);
        if ((previewSource.length < record.details.length || lines.length > 3)
          && lines[2] !== undefined && previewWidth > 1) {
          lines[2] = clipToWidth(lines[2], previewWidth - 1) + '…';
        }
        for (const [lineIndex, line] of lines.slice(0, 3).entries()) paintLine(card, line, 1, lineIndex + 2, secondary);
        cards.set(record.key, { record, surface: card });
      }
      screen.blit(card, 2, HEADER_ROWS + index * CARD_STRIDE);
    }
    return screen;
  };
}
