import type { DraftLink, FloorDecision, HumanReference, HumanSubmission, Preparation, RoomBinding, RoomEntry, RoomFact } from './room-ledger.js';
import type { Listen } from './interjection.js';
import type { StudioAction, StudioRefusal } from './studio-bridge.js';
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
  readonly pronunciationAliases?: readonly string[];
  readonly voice?: string | undefined;
  readonly color?: 'accent' | 'success' | undefined;
  readonly shape?: 'trefoil' | 'cinquefoil' | 'figure8' | undefined;
  readonly mesh?: string | undefined;
}

export type AgentEvent =
  | { readonly type: 'agent.output'; readonly text: string; readonly live?: string; readonly replyDelta?: string; readonly replace?: true; readonly toolProgress?: true }
  | {
    readonly type: 'agent.ended';
    // Null means the adapter already checked the reply and found no batch.
    readonly studioActions?: readonly StudioAction[] | null;
    // Structured proposals carry no live release authority.
    readonly studioProposal?: readonly StudioAction[];
    readonly studioRefusal?: StudioRefusal;
    readonly studioError?: string | undefined;
    readonly response?: string;
    readonly spoken?: string;
    readonly subtitles?: string;
    readonly result?: true;
    readonly declined?: true;
    readonly error?: string | undefined;
  };

export type AgentBidResult = FloorBid;

export interface Agents {
  readonly profiles: readonly AgentProfile[];
  readonly defaultAgent?: string;
  readonly configError?: string | undefined;
  readonly kittenSyncWarning?: string;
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
  recordPrepared?(turn: string, speaker: string, text: string): Promise<void>;
  recordInterjection?(turn: string, speaker: string, text: string): Promise<void>;
  bid?(
    profile: AgentProfile,
    window: readonly RoomMessage[],
    signal?: AbortSignal,
    limits?: Preparation['limits'],
  ): Promise<AgentBidResult>;
  subscribeWarmup?(receive: (fact: RoomFact) => void): () => void;
  recordRoom?(fact: RoomFact, turn?: string): Promise<RoomFact>;
  bindRoom?(binding: RoomBinding, resume?: RoomEntry): Promise<RoomEntry>;
  postDraft?(entry: RoomEntry, source: string, text: string, submitted?: DraftLink):
    Promise<HumanReference & { turn: string; draft: DraftLink }>;
  verifyHumanPost?(post: HumanSubmission, turn: string): Promise<HumanReference>;
  verifyRoomRelease?(intent: Preparation | FloorDecision, turn: string): Promise<void>;
  recordUserTurn?(prompt: string, agent?: string, turnId?: string, submissionId?: string, mentions?: readonly string[]): Promise<string>;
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

// Only the explicit prefix can select a tool runner. Conversational addresses
// and pronunciation aliases are interpreted separately by the floor.
export function routePrompt(text: string, selected: string | undefined, profiles: readonly AgentProfile[] = []): { id: string | undefined; prompt: string } {
  const named = /^\s*([a-z0-9][a-z0-9_-]*)[:,]\s*/iu.exec(text);
  const prefix = /^\s*@([a-z0-9][a-z0-9_-]*)(?=\s|$)/iu.exec(text)
    ?? (named && profiles.some(p => p.id === named[1]?.toLowerCase()) ? named : null);
  return prefix === null
    ? { id: selected, prompt: text }
    : { id: prefix[1]?.toLowerCase(), prompt: text.slice(prefix[0].length).trimStart() };
}
