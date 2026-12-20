export const DEBOUNCE_HUMAN_MS = 1500;
export const DEBOUNCE_MENTION_MS = 300;
export const DEBOUNCE_BOT_MS = 400;
export const MAX_CONSECUTIVE_BOTS = 3;
export const BID_THRESHOLD = 7;
export const BID_ESCALATION_PER_BOT_TURN = 1.5;
export const RECENCY_PENALTY = 2;
export const RECENCY_TURNS = 2;
export const RECENT_WINDOW_SIZE = 15;
export const TYPING_JITTER_MIN_MS = 800;
export const TYPING_JITTER_MAX_MS = 2500;

export interface RoomSender {
  readonly id: string;
  readonly isHuman: boolean;
}

export interface RoomMessage {
  readonly sender: RoomSender;
  readonly text: string;
  readonly rawText?: string | undefined;
  readonly mentions?: readonly string[] | undefined;
  readonly turnId?: string | undefined;
}

export interface FloorBid {
  readonly pass: boolean;
  readonly score: number;
  readonly reason?: string | undefined;
  readonly error?: string | undefined;
}

export interface GeneratedReply {
  readonly text: string;
  readonly declined?: boolean | undefined;
}

export interface TimerHandle {
  cancel(): void;
}

export interface SchedulerPort {
  setTimer(delayMs: number, callback: () => void): TimerHandle;
  sleep(delayMs: number, signal: AbortSignal): Promise<void>;
}

export interface RandomPort {
  intInclusive(min: number, max: number): number;
}

export interface RoomAgentPort {
  readonly id: string;
  bid(window: readonly RoomMessage[], signal: AbortSignal): Promise<FloorBid>;
  generate(
    history: readonly RoomMessage[],
    signal: AbortSignal,
    options: { readonly mentioned: boolean },
  ): Promise<GeneratedReply | null>;
}

export interface GroupChatCallbacks {
  onTypingIndicator?(agentId: string, typing: boolean): void;
  onPostMessage?(agentId: string, reply: string): void;
  onBidFailures?(failures: readonly { readonly id: string; readonly error: string }[]): void;
}

export interface GroupChatRoomOptions {
  readonly agents: () => readonly RoomAgentPort[];
  readonly scheduler: SchedulerPort;
  readonly random: RandomPort;
  readonly callbacks?: GroupChatCallbacks | undefined;
  readonly initialHistory?: readonly RoomMessage[] | undefined;
  readonly biddingEnabled?: () => boolean;
}

export class VirtualScheduler implements SchedulerPort {
  now(): number {
    throw new Error('not implemented');
  }

  hasPendingTimers(): boolean {
    throw new Error('not implemented');
  }

  setTimer(_delayMs: number, _callback: () => void): TimerHandle {
    throw new Error('not implemented');
  }

  sleep(_delayMs: number, _signal: AbortSignal): Promise<void> {
    throw new Error('not implemented');
  }

  advance(_dtMs: number): Promise<void> {
    throw new Error('not implemented');
  }
}

export function createSeededRandom(_seed: number): RandomPort {
  throw new Error('not implemented');
}

export function parseFloorBid(_raw: string): FloorBid {
  throw new Error('not implemented');
}

export function normalizeHumanInput(
  _rawText: string,
  _agentIds: readonly string[],
): {
  readonly prompt: string;
  readonly mentions: readonly string[];
  readonly unknownPrefix?: string | undefined;
} {
  throw new Error('not implemented');
}

export function extractMentions(_msg: RoomMessage, _agentIds: readonly string[]): string[] {
  throw new Error('not implemented');
}

export function extractMentionsSinceLastBotTurn(
  _recentWindow: readonly RoomMessage[],
  _agentIds: readonly string[],
): { readonly agents: readonly string[]; readonly yieldToHuman: boolean } {
  throw new Error('not implemented');
}

export function spokeInLastNTurns(
  _agentId: string,
  _window: readonly RoomMessage[],
  _turns?: number,
): boolean {
  throw new Error('not implemented');
}

export function effectiveBidThreshold(_consecutiveBotTurns: number): number {
  throw new Error('not implemented');
}

export function selectBidder(
  _agentIds: readonly string[],
  _bids: readonly FloorBid[],
  _window: readonly RoomMessage[],
  _consecutiveBotTurns: number,
): string[] {
  throw new Error('not implemented');
}

export class GroupChatRoom {
  constructor(_options: GroupChatRoomOptions) {
    throw new Error('not implemented');
  }

  get history(): readonly RoomMessage[] {
    throw new Error('not implemented');
  }

  get epoch(): number {
    throw new Error('not implemented');
  }

  get consecutiveBotTurns(): number {
    throw new Error('not implemented');
  }

  get typingAgent(): string | null {
    throw new Error('not implemented');
  }

  get isBusy(): boolean {
    throw new Error('not implemented');
  }

  isBotDebounceHeld(): boolean {
    throw new Error('not implemented');
  }

  setBotDebounceHold(_held: boolean): void {
    throw new Error('not implemented');
  }

  onMessage(_msg: RoomMessage): void {
    throw new Error('not implemented');
  }

  stop(): void {
    throw new Error('not implemented');
  }
}
