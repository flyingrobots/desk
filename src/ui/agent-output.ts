import { workspaceShortcuts } from '../blocks/shortcuts.js';
import { component, label as line, button, key, tui } from '../blocks/view.js';
import { graphemeWidth, sanitizePlainTerminalText, stringToSurface, wrapToWidth, type BijouContext } from '@flyingrobots/bijou';
import type { AgentRun } from '../agents.js';
import { agentFaceBlock } from './agent-faces.js';
import { createWorkspaceSurface } from './bijou-workspace.js';

function outputLines(run: AgentRun | undefined, columns: number): string[] {
  const content = sanitizePlainTerminalText(run?.output ?? '', { preserveNewlines: true });
  return content.split('\n').flatMap((line) => wrapToWidth(line, Math.max(1, columns)));
}

export function scrollAgentOutput(run: AgentRun | undefined, columns: number, rows: number, offset: number): number {
  return Math.max(0, Math.min(Math.max(0, outputLines(run, columns).length - Math.max(0, rows - 2)), offset));
}

export const drawAgentOutputBlock = component('AgentOutput', 'workspace', 'Show the visible run, reaction, notice and scrollable output.',
  (m, ctx: BijouContext, columns: number, rows: number, run: AgentRun | undefined, offset: number, notice?: string, turn: number = 0, reactionAge?: number) => {
    const screen = createWorkspaceSurface(ctx, columns, rows);
    if (columns === 0 || rows === 0) return screen;
    const status = run === undefined ? 'No agent run' : run.running ? 'Running · Ctrl+X Stop' : run.error ?? 'Finished';
    const header = run === undefined ? status : `${run.tool === 'shelf' ? '' : '[AI] '}${run.id} · ${status}`;
    const lines = outputLines(run, columns);
    const bodyRows = Math.max(0, rows - 2);
    const end = Math.max(bodyRows, lines.length - offset);
    const visible = lines.slice(Math.max(0, end - bodyRows), end);
    const token = ctx.surface('primary');
    let label = sanitizePlainTerminalText(header);
    if (run !== undefined && !run.running && run.tool !== 'shelf') {
      const moment = run.error === 'Stopped' ? 'stopped' : run.error !== undefined ? 'failed' : 'finished';
      const face = agentFaceBlock(m, moment, turn, run.id, reactionAge);
      const decorated = `${label}  ${face}`;
      if (face && graphemeWidth(decorated) <= columns) label = decorated;
    }
    if (m.node) {
      m.describe({ role: 'panel' });
      line(m, [1, 0, columns - 21, 1.3], label, 'accent', true);
      line(m, [1, 1.2, columns - 2, 1], notice ?? `${workspaceShortcuts.compose.hint}  New prompt      PgUp/PgDn  Scroll`, notice ? 'warning' : 'muted');
      visible.forEach((value, i) => line(m, [1, 2.3 + i, columns - 1, 1], value));
      if (run?.running) button(m, [columns - 20, 0, 9, 1.5], 'Stop', 'run.stop', key('x', true));
      button(m, [columns - 10, 0, 9, 1.5], 'Back', 'run.back', key('escape'));
    }
    const title = stringToSurface(label, columns, 1);
    title.fill({ char: ' ', fg: ctx.semantic('accent').hex, bg: token.bg }, 0, 0, columns, 1, { fg: true, bg: true });
    screen.blit(title, 0, 0);
    if (rows > 1) {
      const hint = stringToSurface(sanitizePlainTerminalText(notice ?? `${workspaceShortcuts.compose.hint} New prompt · PgUp/PgDn Scroll · Esc Back`), columns, 1);
      hint.fill({ char: ' ', fg: ctx.semantic(notice === undefined ? 'muted' : 'warning').hex, bg: token.bg },
        0, 0, columns, 1, { fg: true, bg: true });
      screen.blit(hint, 0, 1);
    }
    const body = stringToSurface(visible.join('\n'), columns, bodyRows);
    body.fill({ char: ' ', fg: token.hex, bg: token.bg }, 0, 0, columns, bodyRows, { fg: true, bg: true });
    screen.blit(body, 0, 2);
    return screen;
  });
export const drawAgentOutput = tui(drawAgentOutputBlock);
