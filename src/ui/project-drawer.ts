import { clipToWidth, sanitizePlainTerminalText, stringToSurface, wrapToWidth, type BijouContext, type Surface } from '@flyingrobots/bijou';
import type { ProjectState } from '../project.js';
import { agentColor } from './agent-colors.js';
import { createWorkspaceSurface } from './bijou-workspace.js';
import { knotPairInset } from './torus-knot.js';

export interface ProjectPanel {
  open: boolean;
  progress: number;
  agent: string;
  tab: 'live' | 'files' | 'source';
  selection?: number;
  offset: number;
  state?: ProjectState;
  notice?: string | undefined;
  streams: ReadonlyMap<string, string>;
  saving?: boolean;
  compose?: { selection: number; line?: number; action: 'fork' | 'comment' | 'edit' } | undefined;
}
export const initialProject: ProjectPanel = {
  open: false, progress: 0, agent: 'codex', tab: 'live', offset: 0, streams: new Map(),
};

export function avatarButtons(columns: number, rows: number, agents: readonly string[] = ['codex', 'agy']) {
  if (!agents.length) return [];
  const count = agents.length;
  const gap = columns >= 24 ? 2 : 0;
  const width = Math.min(56, Math.floor((columns - gap * (count - 1)) / count));
  const top = knotPairInset(rows) - 2;
  if (top < 1 || width < 8) return [];
  return agents.map((agent, index) => {
    const label = width >= agent.length + 14 ? '[ ' + agent + ' · Project ]' : '[ Logs ]';
    const left = Math.floor((columns - count * width - gap * (count - 1)) / 2) + index * (width + gap) + Math.floor((width - label.length) / 2);
    return { agent, label, left, top };
  });
}

export function paintButtons(ctx: BijouContext, surface: Surface, panel: ProjectPanel, agents?: readonly string[]) {
  for (const { agent, label, left, top } of avatarButtons(surface.width, surface.height, agents)) {
    const button = stringToSurface(label, label.length, 1);
    const accent = ctx.semantic(agentColor(agent) ?? 'accent').hex;
    const bg = ctx.surface('secondary').bg;
    const selected = panel.open && panel.agent === agent;
    button.fill({ char: ' ', fg: selected ? bg : accent, bg: selected ? accent : bg }, 0, 0, label.length, 1, { fg: true, bg: true });
    surface.blit(button, left, top);
  }
}

interface Row { text: string; selection?: number; line?: number }
export function projectRows(panel: ProjectPanel, width: number, height: number) {
  const { state, tab, agent } = panel;
  const file = panel.selection === undefined ? undefined : state?.history[panel.selection];
  const body: Row[] = [];
  function add(text: string, line?: number) {
    const clean = sanitizePlainTerminalText(text, { preserveNewlines: true });
    for (const part of clean.split('\n')) {
      for (const chunk of wrapToWidth(part || ' ', Math.max(1, width - 2))) {
        body.push({ text: chunk, ...(line ? { line } : {}) });
      }
    }
  }
  if (tab === 'live') {
    for (const item of state?.activity ?? []) if (item.actor === agent) add(item.text);
    const stream = panel.streams.get(agent);
    if (stream) add(stream);
    if (!body.length) add('Waiting for ' + agent + '…');
  } else if (tab === 'files') {
    for (const [selection, f] of [...(state?.history ?? []).entries()].reverse()) {
      body.push({ text: f.path + '  r' + f.revision + '  ' + f.author + '  · ' + f.comments.length, selection });
    }
    if (!body.length) add('No project files yet.');
  } else if (file) {
    add(file.path + '  r' + file.revision + '  · ' + file.author + '  #' + file.tick);
    if (file.parent && file.revision === 1) add('Fork of ' + file.parent.name + ' r' + file.parent.revision);
    file.source.split('\n').forEach((text, index) => {
      const line = index + 1;
      add(String(line).padStart(3) + '  ' + text, line);
      for (const c of file.comments) if (c.line === line) add('   ↳ ' + c.author + ' · ' + c.text);
    });
  }
  const size = Math.max(0, height - 5);
  const max = Math.max(0, body.length - size);
  const offset = Math.min(max, panel.offset);
  const start = tab === 'live' ? max - offset : offset;
  return { rows: body.slice(start, start + size), max, file };
}

export function drawProject(ctx: BijouContext, panel: ProjectPanel, width: number, height: number) {
  const screen = createWorkspaceSurface(ctx, width, height);
  const token = ctx.surface('secondary');
  const accent = ctx.semantic(agentColor(panel.agent) ?? 'accent').hex;
  screen.fill({ char: ' ', bg: token.bg });
  const { rows, file } = projectRows(panel, width, height);
  function paint(row: number, text: string, color = token.hex) {
    if (width < 3 || row >= height || row < 0) return;
    const line = stringToSurface(clipToWidth(sanitizePlainTerminalText(text), width - 2), width - 2, 1);
    line.fill({ char: ' ', fg: color, bg: token.bg }, 0, 0, width - 2, 1, { fg: true, bg: true });
    screen.blit(line, 1, row);
  }
  paint(1, 'Project · ' + (panel.state?.name ?? 'desk') + '   [AI] ' + panel.agent, accent);
  const source = panel.tab === 'source';
  paint(2, '[Live] [Files] ' + (source ? '[Fork] ' + (file?.owner === 'human:local' ? '[Edit]' : '') : '') + ' [×]', accent);
  rows.forEach((r, i) => paint(i + 4, r.text, r.selection !== undefined || r.text.startsWith('   ↳') ? accent : token.hex));
  paint(height - 1, panel.notice ?? (source ? 'Click a line to comment' : panel.tab === 'files' ? 'Choose a revision' : 'Live output · Scroll for history'), accent);
  return screen;
}
