import type { Listen } from './interjection.js';
import type { StudioAction } from './studio-bridge.js';
import type { ProjectPort } from './project.js';
import { parseFloorBid, type FloorBid, type RoomMessage } from './group-chat.js';

export { parseFloorBid, type FloorBid, type RoomMessage };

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
  | { readonly type: 'agent.output'; readonly text: string; readonly live?: string; readonly replyDelta?: string; readonly replace?: true; readonly toolProgress?: true }
  | { readonly type: 'agent.ended'; readonly studioActions?: readonly StudioAction[]; readonly studioError?: string | undefined; readonly response?: string; readonly spoken?: string; readonly result?: true; readonly declined?: true; readonly error?: string | undefined };

export type AgentBidResult = FloorBid;

export interface Agents {
  readonly profiles: readonly AgentProfile[];
  readonly defaultAgent?: string;
  readonly configError?: string | undefined;
  readonly project?: ProjectPort;
  readonly toolShelf?: () => Promise<string>;
  start(
    profile: AgentProfile,
    prompt: string,
    emit: (event: AgentEvent) => void,
    priorTurn?: string,
    required?: boolean,
  ): { dispose(): void; turnId?: string };
  interject?: Listen;
  recordInterjection?(turn: string, speaker: string, text: string): Promise<void>;
  bid?(
    profile: AgentProfile,
    window: readonly RoomMessage[],
    signal?: AbortSignal,
  ): Promise<AgentBidResult>;
  recordUserTurn?(prompt: string, agent?: string, turnId?: string): Promise<string>;
  abandonRecordedTurn?(turnId?: string): void;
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
