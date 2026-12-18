import { graphemeWidth, sanitizePlainTerminalText, stringToSurface, wrapToWidth, type BijouContext } from '@flyingrobots/bijou';
import type { AgentRun } from '../agents.js';
import { agentFace } from './agent-faces.js';
import { createWorkspaceSurface } from './bijou-workspace.js';

function outputLines(run: AgentRun | undefined, columns: number): string[] {
  const content = sanitizePlainTerminalText(run?.output ?? '', { preserveNewlines: true });
  return content.split('\n').flatMap((line) => wrapToWidth(line, Math.max(1, columns)));
}

export function scrollAgentOutput(run: AgentRun | undefined, columns: number, rows: number, offset: number): number {
  return Math.max(0, Math.min(Math.max(0, outputLines(run, columns).length - Math.max(0, rows - 2)), offset));
}

export function drawAgentOutput(ctx: BijouContext, columns: number, rows: number, run: AgentRun | undefined, offset: number, notice?: string, turn = 0, reactionAge?: number) {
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
    const face = agentFace(moment, turn, run.id, reactionAge);
    const decorated = `${label}  ${face}`;
    if (face && graphemeWidth(decorated) <= columns) label = decorated;
  }
  const title = stringToSurface(label, columns, 1);
  title.fill({ char: ' ', fg: ctx.semantic('accent').hex, bg: token.bg }, 0, 0, columns, 1, { fg: true, bg: true });
  screen.blit(title, 0, 0);
  if (rows > 1) {
    const hint = stringToSurface(sanitizePlainTerminalText(notice ?? 'I New prompt · PgUp/PgDn Scroll · Esc Back'), columns, 1);
    hint.fill({ char: ' ', fg: ctx.semantic(notice === undefined ? 'muted' : 'warning').hex, bg: token.bg },
      0, 0, columns, 1, { fg: true, bg: true });
    screen.blit(hint, 0, 1);
  }
  const body = stringToSurface(visible.join('\n'), columns, bodyRows);
  body.fill({ char: ' ', fg: token.hex, bg: token.bg }, 0, 0, columns, bodyRows, { fg: true, bg: true });
  screen.blit(body, 0, 2);
  return screen;
}
