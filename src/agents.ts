import type { StudioAction } from './studio-bridge.js';
import type { ProjectPort } from './project.js';
export interface AgentProfile {
  readonly id: string;
  readonly command: string;
  readonly args: readonly string[];
  readonly models?: readonly string[];
  readonly model?: string | undefined;
  readonly input: 'stdin' | 'argument';
  readonly transport?: 'cli' | 'openai' | undefined;
  readonly baseUrl?: string | undefined;
  readonly voice?: string | undefined;
  readonly color?: 'accent' | 'success' | undefined;
  readonly shape?: 'trefoil' | 'cinquefoil' | 'figure8' | undefined;
  readonly mesh?: string | undefined;
}

export type AgentEvent =
  | { readonly type: 'agent.output'; readonly text: string; readonly live?: string; readonly replace?: true; readonly toolProgress?: true }
  | { readonly type: 'agent.ended'; readonly studioActions?: readonly StudioAction[]; readonly studioError?: string | undefined; readonly response?: string; readonly spoken?: string; readonly result?: true; readonly declined?: true; readonly error?: string | undefined };

export type FloorMode = 'bid' | 'parallel' | 'call' | 'rotation';

export const FLOOR_MODES: readonly FloorMode[] = ['bid', 'parallel', 'call', 'rotation'];

export const FLOOR_MODE_INFO: Record<FloorMode, { readonly label: string; readonly shortLabel: string; readonly description: string }> = {
  bid: {
    label: 'Bid & call',
    shortLabel: 'Bid',
    description: 'Agents raise hands first, then Desk calls on them one at a time.',
  },
  parallel: {
    label: 'Parallel queue',
    shortLabel: 'Parallel',
    description: 'All agents draft at once; non-passing replies queue to speak.',
  },
  call: {
    label: 'Call on hand',
    shortLabel: 'Call',
    description: 'Agents raise hands and wait for you to click or pick who speaks.',
  },
  rotation: {
    label: 'Turn-taking',
    shortLabel: 'Rotate',
    description: 'Agents take turns responding one per prompt.',
  },
};

export function nextFloorMode(current: FloorMode): FloorMode {
  const index = FLOOR_MODES.indexOf(current);
  return FLOOR_MODES[(index + 1) % FLOOR_MODES.length] ?? 'bid';
}

export function parseHandBid(raw: string): { readonly hand: boolean; readonly reason?: string } {
  const trimmed = raw.trim();
  if (trimmed === '' || /^\[?PASS\]?(?:\s|$)/iu.test(trimmed)) return { hand: false };
  const handMatch = /^\[?HAND\]?[:\s-]*(.*)$/isu.exec(trimmed);
  const body = (handMatch?.[1] ?? trimmed).split('\n')[0]?.trim() ?? '';
  return body === '' ? { hand: true } : { hand: true, reason: body.slice(0, 80) };
}

export interface AgentBidResult {
  readonly hand: boolean;
  readonly reason?: string | undefined;
  readonly error?: string | undefined;
}

export interface AgentBid {
  readonly promise: Promise<AgentBidResult>;
  dispose(): void;
}

export interface Agents {
  readonly profiles: readonly AgentProfile[];
  readonly defaultAgent?: string;
  readonly configError?: string | undefined;
  readonly project?: ProjectPort;
  readonly toolShelf?: () => Promise<string>;
  start(profile: AgentProfile, prompt: string, emit: (event: AgentEvent) => void, priorTurn?: string, required?: boolean): { dispose(): void; turnId?: string };
  bid?(profile: AgentProfile, prompt: string, priorTurn?: string): AgentBid;
  recordUserTurn?(prompt: string, agent?: string): Promise<string>;
}

export interface AgentRun {
  readonly id: string;
  readonly output: string;
  readonly running: boolean;
  readonly toolProgress?: string | undefined;
  readonly tool?: 'shelf' | 'agent';
  readonly error?: string | undefined;
}

export const AGENT_OUTPUT_LIMIT = 24_000;

export function routePrompt(text: string, selected: string | undefined): { id: string | undefined; prompt: string } {
  const prefix = /^\s*@([a-z0-9][a-z0-9_-]*)(?=\s|$)/iu.exec(text)
    ?? /^\s*(codex|agy)[:,]\s*/iu.exec(text);
  return prefix === null
    ? { id: selected, prompt: text }
    : { id: prefix[1]?.toLowerCase(), prompt: text.slice(prefix[0].length).trimStart() };
}

export function mentionedSpeaker(text: string): 'codex' | 'agy' | 'earthling' | undefined {
  const match = /(?:^|[^\p{L}\p{N}_@])@(codex|agy|earthling)(?![\p{L}\p{N}_-])/iu.exec(text);
  const name = match?.[1]?.toLowerCase();
  return name === 'codex' || name === 'agy' || name === 'earthling' ? name : undefined;
}
