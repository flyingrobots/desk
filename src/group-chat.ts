import type { Ballot, FloorDecision, Preparation, RoomFact } from './room-ledger.js';
import { BID_LIMITS, type BidLimits, validBidLimits } from './agent-protocol.js';
import { resolveAddress as normalizeHumanInput } from './room-address.js';
import { replyBody } from './agent-persona.js';

export const DEBOUNCE_HUMAN_MS = 0;
export const DEBOUNCE_MENTION_MS = 0;
export const DEBOUNCE_BOT_MS = 400;
export const MAX_CONSECUTIVE_BOTS = 3;
export const BID_THRESHOLD = 7;
export const BID_ESCALATION_PER_BOT_TURN = 1.5;
export const RECENCY_PENALTY = 2;
export const RECENCY_TURNS = 2;
export const RECENT_WINDOW_SIZE = 15;
export const BID_DEADLINE_MS = 1000;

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
  readonly failure?: 'invalid' | 'timeout' | 'cancelled';
  readonly prepared?: string;
  readonly pass: boolean;
  readonly score: number;
  readonly reason?: string | undefined;
  readonly error?: string | undefined;
}

export interface GeneratedReply {
  readonly text: string;
  readonly declined?: boolean | undefined;
  readonly turnId?: string | undefined;
}

export interface TimerHandle {
  cancel(): void;
}

export interface SchedulerPort {
  now(): number;
  setTimer(delayMs: number, callback: () => void): TimerHandle;
  sleep(delayMs: number, signal: AbortSignal): Promise<void>;
}

export interface RandomPort {
  intInclusive(min: number, max: number): number;
}

export interface RoomAgentPort {
  readonly id: string;
  bid(window: readonly RoomMessage[], signal: AbortSignal, limits?: BidLimits): Promise<FloorBid>;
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
  onGenerateFailure?(agentId: string, error: string): void;
  onEvaluationStarted?(): void;
  onActivity?(fact: RoomFact): void;
  onPrepare?(intent: Preparation): Promise<Preparation>;
  onPoll?(intent: Preparation): Promise<Preparation>;
  onDecision?(decision: FloorDecision): Promise<FloorDecision> | void;
  onRoundSettled?(): void;
}

export interface GroupChatRoomOptions {
  readonly agents: () => readonly RoomAgentPort[];
  readonly scheduler: SchedulerPort;
  readonly callbacks?: GroupChatCallbacks | undefined;
  readonly initialHistory?: readonly RoomMessage[] | undefined;
}

interface ScheduledTimer {
  readonly id: number;
  readonly dueAtMs: number;
  readonly callback: () => void;
}

export class VirtualScheduler implements SchedulerPort {
  private currentMs = 0;
  private targetMs = 0;
  private nextId = 1;
  private advancing = false;
  private readonly timers = new Map<number, ScheduledTimer>();

  now(): number {
    return this.currentMs;
  }

  hasPendingTimers(): boolean {
    return this.timers.size > 0;
  }

  setTimer(delayMs: number, callback: () => void): TimerHandle {
    const id = this.nextId++;
    const dueAtMs = this.currentMs + Math.max(0, delayMs);
    this.timers.set(id, { id, dueAtMs, callback });
    return {
      cancel: () => {
        this.timers.delete(id);
      },
    };
  }

  sleep(delayMs: number, signal: AbortSignal): Promise<void> {
    if (signal.aborted) return Promise.resolve();
    return new Promise<void>((resolve) => {
      let handle: TimerHandle | undefined;
      const onAbort = (): void => {
        handle?.cancel();
        resolve();
      };
      signal.addEventListener('abort', onAbort, { once: true });
      handle = this.setTimer(delayMs, () => {
        signal.removeEventListener('abort', onAbort);
        resolve();
      });
    });
  }

  async advance(dtMs: number): Promise<void> {
    this.targetMs += Math.max(0, dtMs);
    if (this.advancing) return;
    this.advancing = true;
    try {
      while (true) {
        let earliest: ScheduledTimer | undefined;
        for (const entry of this.timers.values()) {
          if (
            entry.dueAtMs <= this.targetMs
            && (
              earliest === undefined
              || entry.dueAtMs < earliest.dueAtMs
              || (entry.dueAtMs === earliest.dueAtMs && entry.id < earliest.id)
            )
          ) {
            earliest = entry;
          }
        }
        if (earliest === undefined) {
          this.currentMs = this.targetMs;
          break;
        }
        this.timers.delete(earliest.id);
        this.currentMs = earliest.dueAtMs;
        earliest.callback();
        for (let tick = 0; tick < 8; tick += 1) {
          await Promise.resolve();
        }
      }
      for (let tick = 0; tick < 4; tick += 1) {
        await Promise.resolve();
      }
    } finally {
      this.advancing = false;
    }
  }
}

export function createSeededRandom(seed: number): RandomPort {
  let state = seed >>> 0;
  return {
    intInclusive(min, max) {
      const lo = Math.ceil(Math.min(min, max));
      const hi = Math.floor(Math.max(min, max));
      if (lo >= hi) return lo;
      state = (state + 0x6d2b79f5) >>> 0;
      let t = Math.imul(state ^ (state >>> 15), 1 | state);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      const unit = ((t ^ (t >>> 14)) >>> 0) / 4294967296;
      return lo + Math.floor(unit * (hi - lo + 1));
    },
  };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function clampBidScore(score: number): number {
  return Math.max(0, Math.min(10, score));
}

function cleanBidReason(raw: string | undefined): string | undefined {
  if (raw === undefined) return undefined;
  const trimmed = raw.trim().replace(/^[-:=]+\s*/u, '').trim();
  return trimmed === '' ? undefined : trimmed.slice(0, 80);
}

function extractBalancedLeadingJsonObject(text: string): string | null {
  if (!text.startsWith('{')) return null;
  let depth = 0;
  let inString = false;
  let escaped = false;
  for (let index = 0; index < text.length; index += 1) {
    const ch = text[index];
    if (inString) {
      if (escaped) {
        escaped = false;
      } else if (ch === '\\') {
        escaped = true;
      } else if (ch === '"') {
        inString = false;
      }
      continue;
    }
    if (ch === '"') {
      inString = true;
    } else if (ch === '{') {
      depth += 1;
    } else if (ch === '}') {
      depth -= 1;
      if (depth === 0) {
        return text.slice(0, index + 1);
      }
    }
  }
  return null;
}

function tryParseJsonBidObject(candidate: string): FloorBid | null {
  try {
    const parsed: unknown = JSON.parse(candidate);
    if (!isRecord(parsed)) return null;
    if (parsed['pass'] === true) return { pass: true, score: 0 };
    const numeric = parsed['score'];
    if (typeof numeric === 'number' && Number.isFinite(numeric)) {
      const reason = typeof parsed['reason'] === 'string' ? cleanBidReason(parsed['reason']) : undefined;
      return {
        pass: false,
        score: clampBidScore(numeric),
        ...(reason !== undefined ? { reason } : {}),
      };
    }
  } catch {
    return null;
  }
  return null;
}

export function parseFloorBid(raw: string): FloorBid {
  const withoutThink = raw.replace(/<think>[\s\S]*?<\/think>/giu, '').trim();
  if (withoutThink === '') return { pass: true, score: 0 };

  const fencedBlockRegex = /```(?:json)?\s*([\s\S]*?)```/giu;
  let fencedMatch: RegExpExecArray | null;
  while ((fencedMatch = fencedBlockRegex.exec(withoutThink)) !== null) {
    const body = fencedMatch[1]?.trim() ?? '';
    if (body !== '') {
      const parsedFenced = tryParseJsonBidObject(body);
      if (parsedFenced !== null) return parsedFenced;
    }
  }

  const leadingObject = extractBalancedLeadingJsonObject(withoutThink);
  if (leadingObject !== null) {
    const parsedLeading = tryParseJsonBidObject(leadingObject);
    if (parsedLeading !== null) return parsedLeading;
  }

  const lines = withoutThink
    .split('\n')
    .map((line) => line
      .trim()
      .replace(/^[-*>•]+\s*/u, '')
      .replace(/^`+|`+$/gu, '')
      .replace(/^\*+|\*+$/gu, '')
      .trim())
    .filter((line) => line !== '' && !line.startsWith('```'));

  if (lines.length === 0) return { pass: true, score: 0 };

  // First scan all cleaned lines for an explicit [BID/SCORE/HAND N] or [PASS] tag (handles preambles).
  for (const line of lines) {
    const cleaned = line.replace(/`+|\*\*+/gu, '');
    if (/^\[PASS\](?:\b|\s|$)/iu.test(cleaned)) {
      return { pass: true, score: 0 };
    }
    const bracketTagged = /^\[(?:BID|SCORE|HAND)\s*[:=-]?\s*(-?\d+(?:\.\d+)?)(?:\s*\/\s*10)?\](?:[\s:=-]+(.*))?$/iu.exec(cleaned);
    if (bracketTagged !== null) {
      const score = clampBidScore(Number(bracketTagged[1]));
      const reason = cleanBidReason(bracketTagged[2]);
      return {
        pass: false,
        score,
        ...(reason !== undefined ? { reason } : {}),
      };
    }
  }

  const firstLine = lines[0]?.replace(/`+|\*\*+/gu, '') ?? '';
  if (
    firstLine === ''
    || /^\[?PASS\]?(?:\b|\s|$)/iu.test(firstLine)
    || /\b(?:i\s+will\s+pass|i\s+pass|passing)\b/iu.test(firstLine)
  ) {
    return { pass: true, score: 0 };
  }

  const tagged = /^\[?(?:BID|SCORE|HAND)\s*[:=-]?\s*(-?\d+(?:\.\d+)?)(?:\s*\/\s*10)?\]?(?:[\s:=-]+(.*))?$/iu.exec(firstLine);
  if (tagged !== null) {
    const score = clampBidScore(Number(tagged[1]));
    const reason = cleanBidReason(tagged[2]);
    return {
      pass: false,
      score,
      ...(reason !== undefined ? { reason } : {}),
    };
  }

  if (!/^\d{4}-\d{2}/u.test(firstLine)) {
    const slashTenLead = /^\[?(-?\d+(?:\.\d+)?)\s*\/\s*10\]?(?:$|[\s:=-]+(.*)$)/u.exec(firstLine);
    if (slashTenLead !== null) {
      const score = clampBidScore(Number(slashTenLead[1]));
      const reason = cleanBidReason(slashTenLead[2]);
      return {
        pass: false,
        score,
        ...(reason !== undefined ? { reason } : {}),
      };
    }

    const numericLead = /^\[?(-?\d+(?:\.\d+)?)\]?(?:$|\s*[:=—–-]\s*(.*)$)/u.exec(firstLine);
    if (numericLead !== null) {
      const numeric = Number(numericLead[1]);
      if (Number.isFinite(numeric) && numeric >= 0 && numeric <= 10) {
        const reason = cleanBidReason(numericLead[2]);
        return {
          pass: false,
          score: clampBidScore(numeric),
          ...(reason !== undefined ? { reason } : {}),
        };
      }
    }
  }

  const legacyHand = /^(?:\[HAND\]|HAND(?=\s|:|-|$))(?:[\s:=-]+(.*))?$/iu.exec(firstLine);
  if (legacyHand !== null) {
    const reason = cleanBidReason(legacyHand[1]);
    return {
      pass: false,
      score: BID_THRESHOLD,
      ...(reason !== undefined ? { reason } : {}),
    };
  }

  return { pass: true, score: 0 };
}

export { normalizeHumanInput };

function finalBotLine(msg: RoomMessage): string {
  return replyBody(msg.sender.id, msg.rawText ?? msg.text).trim().split('\n').at(-1)?.trim() ?? '';
}

export function extractMentions(msg: RoomMessage, agentIds: readonly string[]): string[] {
  const known = new Set(agentIds.map((id) => id.toLowerCase()));
  if (msg.sender.isHuman) {
    if (msg.mentions !== undefined) {
      const filtered: string[] = [];
      for (const item of msg.mentions) {
        const lower = item.toLowerCase();
        if (known.has(lower) && !filtered.includes(lower)) filtered.push(lower);
      }
      return filtered;
    }
    return [...normalizeHumanInput(msg.rawText ?? msg.text, agentIds).mentions];
  }

  const lastLine = finalBotLine(msg);
  const handoff = /^@([a-z0-9][a-z0-9_-]*)$/iu.exec(lastLine);
  if (handoff === null) return [];
  const target = handoff[1]?.toLowerCase() ?? '';
  return known.has(target) ? [target] : [];
}

export function extractMentionsSinceLastBotTurn(
  recentWindow: readonly RoomMessage[],
  agentIds: readonly string[],
  attempted?: ReadonlySet<string>,
): { readonly agents: readonly string[]; readonly yieldToHuman: boolean } {
  if (recentWindow.length === 0) return { agents: [], yieldToHuman: false };

  const lastMessage = recentWindow.at(-1);
  const yielded = lastMessage !== undefined && !lastMessage.sender.isHuman
    && /^@earthling$/iu.test(finalBotLine(lastMessage));

  let cursor = recentWindow.length - 1;
  const trailingBots: RoomMessage[] = [];
  while (cursor >= 0) {
    const entry = recentWindow[cursor];
    if (entry === undefined || entry.sender.isHuman) break;
    trailingBots.unshift(entry);
    cursor -= 1;
  }

  const humanBurst: RoomMessage[] = [];
  while (cursor >= 0) {
    const entry = recentWindow[cursor];
    if (entry === undefined || !entry.sender.isHuman) break;
    humanBurst.unshift(entry);
    cursor -= 1;
  }

  const spokenSinceHuman = new Set(trailingBots.map((m) => m.sender.id.toLowerCase()));
  const pending: string[] = [];
  for (const human of humanBurst) {
    for (const mentioned of extractMentions(human, agentIds)) {
      if (!attempted?.has(mentioned) && !spokenSinceHuman.has(mentioned) && !pending.includes(mentioned)) {
        pending.push(mentioned);
      }
    }
  }

  // A speaker can end discretionary follow-ups, never cancel a human invitation.
  if (yielded && !pending.length) return { agents: [], yieldToHuman: true };
  const latestBot = trailingBots.at(-1);
  if (latestBot !== undefined) {
    for (const handoffTarget of extractMentions(latestBot, agentIds)) {
      if (handoffTarget !== latestBot.sender.id.toLowerCase() && !attempted?.has(handoffTarget) && !pending.includes(handoffTarget)) {
        pending.push(handoffTarget);
      }
    }
  }

  return { agents: pending, yieldToHuman: false };
}

export function spokeInLastNTurns(
  agentId: string,
  window: readonly RoomMessage[],
  turns = RECENCY_TURNS,
): boolean {
  if (turns <= 0) return false;
  const target = agentId.toLowerCase();
  return window.slice(-turns).some((msg) => !msg.sender.isHuman && msg.sender.id.toLowerCase() === target);
}

export function effectiveBidThreshold(consecutiveBotTurns: number): number {
  return BID_THRESHOLD + consecutiveBotTurns * BID_ESCALATION_PER_BOT_TURN;
}

export function selectBidder(
  agentIds: readonly string[],
  bids: readonly FloorBid[],
  window: readonly RoomMessage[],
  consecutiveBotTurns: number,
): string[] {
  const threshold = effectiveBidThreshold(consecutiveBotTurns);
  let bestAgent: string | undefined;
  let bestScore = Number.NEGATIVE_INFINITY;

  const count = Math.min(agentIds.length, bids.length);
  for (let index = 0; index < count; index += 1) {
    const agentId = agentIds[index];
    const bid = bids[index];
    if (agentId === undefined || bid === undefined || bid.pass) continue;
    const penalty = spokeInLastNTurns(agentId, window, RECENCY_TURNS) ? RECENCY_PENALTY : 0;
    const finalScore = bid.score - penalty;
    if (finalScore >= threshold && finalScore > bestScore) {
      bestScore = finalScore;
      bestAgent = agentId;
    }
  }

  return bestAgent === undefined ? [] : [bestAgent];
}

export class GroupChatRoom {
  private readonly getAgents: () => readonly RoomAgentPort[];
  private readonly scheduler: SchedulerPort;
  private readonly callbacks: GroupChatCallbacks | undefined;
  private readonly historyList: RoomMessage[];
  private currentEpoch = 0;
  private lastFallback: string | undefined;
  private botTurnCount = 0;
  private burstStartIndex = 0;
  private debounceTimer: TimerHandle | null = null;
  private activeAbort: AbortController | null = null;
  private typingAgentId: string | null = null;
  private botDebounceHeld = false;
  private releasePrepared: (() => void) | undefined;
  private heldBotDebounceEpoch: number | null = null;
  private readonly attemptedInCurrentBurst = new Set<string>();
  private phase: 'idle' | 'debouncing' | 'evaluating' | 'generating' = 'idle';

  constructor(options: GroupChatRoomOptions) {
    this.getAgents = options.agents;
    this.scheduler = options.scheduler;
    this.callbacks = options.callbacks;
    this.historyList = options.initialHistory ? [...options.initialHistory] : [];
    let trailingBots = 0;
    for (let idx = this.historyList.length - 1; idx >= 0; idx -= 1) {
      const entry = this.historyList[idx];
      if (entry === undefined || entry.sender.isHuman) break;
      trailingBots += 1;
    }
    this.botTurnCount = trailingBots;
  }

  get history(): readonly RoomMessage[] {
    return this.historyList;
  }

  get epoch(): number {
    return this.currentEpoch;
  }

  get consecutiveBotTurns(): number {
    return this.botTurnCount;
  }

  get typingAgent(): string | null {
    return this.typingAgentId;
  }

  get isBusy(): boolean {
    return (
      this.phase !== 'idle'
      || this.debounceTimer !== null
      || this.heldBotDebounceEpoch !== null
      || this.activeAbort !== null
    );
  }

  isBotDebounceHeld(): boolean {
    return this.botDebounceHeld;
  }

  setBotDebounceHold(held: boolean): void {
    if (this.botDebounceHeld === held) return;
    this.botDebounceHeld = held;
    if (!held) this.releasePrepared?.();
    if (!held && this.heldBotDebounceEpoch !== null) {
      const targetEpoch = this.heldBotDebounceEpoch;
      this.heldBotDebounceEpoch = null;
      if (targetEpoch === this.currentEpoch) {
        this.phase = 'debouncing';
        this.debounceTimer = this.scheduler.setTimer(DEBOUNCE_BOT_MS, () => {
          this.debounceTimer = null;
          void this.evaluateFloor(targetEpoch);
        });
      }
    }
  }

  private cancelInFlight(): void {
    this.heldBotDebounceEpoch = null;
    this.debounceTimer?.cancel();
    this.debounceTimer = null;
    if (this.activeAbort !== null) {
      const prev = this.activeAbort;
      this.activeAbort = null;
      prev.abort();
    }
    if (this.typingAgentId !== null) {
      const prevAgent = this.typingAgentId;
      this.typingAgentId = null;
      this.callbacks?.onTypingIndicator?.(prevAgent, false);
    }
  }

  stop(): void {
    if (this.isBusy) this.callbacks?.onActivity?.({ kind: 'cancel' });
    this.currentEpoch += 1;
    this.botDebounceHeld = false;
    this.attemptedInCurrentBurst.clear();
    this.burstStartIndex = this.historyList.length;
    this.cancelInFlight();
    this.phase = 'idle';
  }

  onMessage(msg: RoomMessage, admission?: Promise<string | undefined>): void {
    if (msg.sender.isHuman && (this.phase === 'evaluating' || this.phase === 'generating')) {
      this.callbacks?.onActivity?.({ kind: 'cancel' });
    }
    if (msg.sender.isHuman && this.phase === 'generating') {
      this.burstStartIndex = this.historyList.length;
    }
    // 1. Cancel any pending debounce, routing/bidding, or in-flight generation.
    this.currentEpoch += 1;
    if (msg.sender.isHuman) {
      this.botDebounceHeld = false;
      this.attemptedInCurrentBurst.clear();
    }
    this.cancelInFlight();

    // Stop must remain available during a write. Only admitted posts enter the
    // window, in submission order, and only the newest can start evaluation.
    const myEpoch = this.currentEpoch;
    const accepted = admission?.then(turnId => {
      if (turnId) {
        // Refusal advances the mention window. An unchanged retry can
        // resume the same turn, including invitations on earlier lines.
        if (msg.turnId === turnId) {
          while (this.burstStartIndex > 0) {
            const prior = this.historyList[this.burstStartIndex - 1];
            if (!prior?.sender.isHuman || prior.turnId !== turnId) break;
            this.burstStartIndex--;
          }
        }
        this.historyList.push({ ...msg, turnId });
      } else this.settleIdle(myEpoch);
      return turnId;
    });
    if (!accepted) this.historyList.push(msg);

    // 2. Track consecutive bot turns & enforce hard cap.
    if (msg.sender.isHuman) {
      this.botTurnCount = 0;
    } else {
      this.botTurnCount += 1;
      if (this.botTurnCount >= MAX_CONSECUTIVE_BOTS) {
        this.callbacks?.onActivity?.({ kind: 'limit' });
        this.settleIdle(this.currentEpoch);
        return;
      }
    }

    // 3. Schedule floor evaluation after debounce window.
    if (!accepted && this.getAgents().length === 0) {
      this.phase = 'idle';
      return;
    }

    const delay = msg.sender.isHuman || this.callbacks?.onPrepare ? DEBOUNCE_HUMAN_MS : DEBOUNCE_BOT_MS;

    this.phase = 'debouncing';
    if (!msg.sender.isHuman && this.botDebounceHeld && !this.callbacks?.onPrepare) {
      this.heldBotDebounceEpoch = myEpoch;
      return;
    }

    this.debounceTimer = this.scheduler.setTimer(delay, () => {
      this.debounceTimer = null;
      if (accepted) {
        void accepted.then(turn => { if (turn) void this.evaluateFloor(myEpoch); });
      } else {
        void this.evaluateFloor(myEpoch);
      }
    });
  }

  private scheduleBotContinuation(expectedEpoch: number): void {
    if (this.currentEpoch !== expectedEpoch) return;
    this.phase = 'debouncing';
    if (this.botDebounceHeld) {
      this.heldBotDebounceEpoch = expectedEpoch;
      return;
    }
    this.debounceTimer = this.scheduler.setTimer(DEBOUNCE_BOT_MS, () => {
      this.debounceTimer = null;
      void this.evaluateFloor(expectedEpoch);
    });
  }

  private settleIdle(expectedEpoch: number): void {
    if (this.currentEpoch !== expectedEpoch) return;
    this.activeAbort = null;
    this.burstStartIndex = this.historyList.length;
    this.phase = 'idle';
    this.callbacks?.onRoundSettled?.();
  }

  private mentionWindow(): readonly RoomMessage[] {
    return this.historyList.slice(this.burstStartIndex);
  }

  private async evaluateFloor(expectedEpoch: number): Promise<void> {
    if (this.currentEpoch !== expectedEpoch) return;

    const roomAgents = this.getAgents();
    if (roomAgents.length === 0) {
      this.settleIdle(expectedEpoch);
      return;
    }

    this.callbacks?.onEvaluationStarted?.();
    if (this.currentEpoch !== expectedEpoch) return;

    const controller = new AbortController();
    this.activeAbort = controller;
    const { signal } = controller;
    this.phase = 'evaluating';
    const recentWindow = this.historyList.slice(-RECENT_WINDOW_SIZE);
    const agentIds = roomAgents.map((agent) => agent.id);

    // 1. Deterministic @mention override (skip bidding while unattempted mentions remain).
    const mentioned = extractMentionsSinceLastBotTurn(this.mentionWindow(), agentIds, this.attemptedInCurrentBurst);
    const waiting = mentioned.agents;
    const direct = waiting.length > 0;
    const threshold = effectiveBidThreshold(this.botTurnCount);
    let decision: FloorDecision | undefined = direct || mentioned.yieldToHuman
      ? { kind: 'decision', reason: direct ? 'direct' : 'yield', threshold, selected: waiting, ballots: [] }
      : await this.selectViaBidding(roomAgents, recentWindow, signal, expectedEpoch);
    if (!decision || signal.aborted || this.currentEpoch !== expectedEpoch) return;

    // Prepare while the previous voice plays. Only publication needs the floor.
    if (this.callbacks?.onPrepare && this.botDebounceHeld && decision.selected.length) {
      await new Promise<void>(resolve => {
        const release = (): void => {
          signal.removeEventListener('abort', release);
          this.releasePrepared = undefined;
          resolve();
        };
        this.releasePrepared = release;
        signal.addEventListener('abort', release, { once: true });
      });
      if (signal.aborted || this.currentEpoch !== expectedEpoch) return;
    }

    // Recheck the epoch across readback before publishing or invoking a direct speaker.
    try {
      const receipt = this.callbacks?.onDecision?.(decision);
      if (receipt) decision = await receipt;
      else if (this.callbacks?.onPrepare) throw Error('Missing floor receipt.');
    } catch {
      if (signal.aborted || this.currentEpoch !== expectedEpoch) return;
      this.callbacks?.onGenerateFailure?.('desk', this.callbacks?.onPrepare ? 'Could not confirm the floor decision or save its reply.' : 'Could not commit the room decision. No agent was launched.');
      this.settleIdle(expectedEpoch);
      return;
    }
    if (signal.aborted || this.currentEpoch !== expectedEpoch) return;
    const selected = decision.selected;
    const isMentioned = decision.reason === 'direct';
    if (decision.reason === 'fallback') this.lastFallback = selected[0];
    if (selected.length === 0) {
      this.settleIdle(expectedEpoch);
      return;
    }

    // 3. Dispatch winner (or first in queue; subsequent bots trigger via onMessage).
    const nextAgentId = selected[0];
    const nextAgent = nextAgentId === undefined
      ? undefined
      : roomAgents.find((agent) => agent.id.toLowerCase() === nextAgentId.toLowerCase());
    if (nextAgent === undefined) {
      this.settleIdle(expectedEpoch);
      return;
    }
    if (this.callbacks?.onPrepare && !isMentioned) {
      const ready = decision.prepared;
      if (decision.reason !== 'bid' || !ready || ready.epoch !== expectedEpoch || ready.id !== nextAgent.id) {
        this.settleIdle(expectedEpoch);
        return;
      }
      this.publish(nextAgent, { text: ready.text }, expectedEpoch, false);
      return;
    }
    await this.generateAndPost(nextAgent, expectedEpoch, signal, isMentioned);
  }

  private async selectViaBidding(
    roomAgents: readonly RoomAgentPort[],
    window: readonly RoomMessage[],
    signal: AbortSignal,
    expectedEpoch: number,
  ): Promise<FloorDecision | undefined> {
    const ids = roomAgents.map(a => a.id);
    const prepare = this.callbacks?.onPrepare;
    const threshold = effectiveBidThreshold(this.botTurnCount);
    const penalties = ids.map(id => spokeInLastNTurns(id, window) ? RECENCY_PENALTY : 0);
    let deadline = BID_DEADLINE_MS;
    // Both prepared replies and score-only bids need authorization.
    const authorize = prepare ?? this.callbacks?.onPoll;
    if (authorize) {
      const intent: Preparation = { kind: 'prepare', ids, epoch: expectedEpoch, deadlineMs: prepare ? 30_000 : deadline, threshold, penalties, limits: BID_LIMITS };
      try {
        const receipt = await authorize(intent);
        if (receipt.kind !== 'prepare' || receipt.epoch !== expectedEpoch || receipt.deadlineMs !== intent.deadlineMs
          || !validBidLimits(receipt.limits)
          || receipt.ids.length !== ids.length || ids.some((id, i) => receipt.ids[i] !== id)) throw Error('Wrong preparation receipt');
        deadline = receipt.deadlineMs;
      } catch {
        if (!signal.aborted && this.currentEpoch === expectedEpoch) {
          this.callbacks?.onGenerateFailure?.('desk', 'Could not commit reply preparation.');
          this.settleIdle(expectedEpoch);
        }
        return undefined;
      }
      if (signal.aborted || this.currentEpoch !== expectedEpoch) return undefined;
    } else this.callbacks?.onActivity?.({ kind: 'poll', ids });
    const started = this.scheduler.now();
    const due = started + deadline;
    let elapsedMs = 0;
    const pending = new Set(roomAgents.map((_, index) => index));
    const bids: FloorBid[] = roomAgents.map(() => ({ pass: true, score: 0 }));
    const round = new AbortController();
    await new Promise<void>((resolve) => {
      const finish = (observed: number): void => {
        if (round.signal.aborted) return;
        elapsedMs = observed >= due ? deadline : Math.floor(observed - started);
        timer.cancel();
        signal.removeEventListener('abort', stop);
        round.abort(!signal.aborted && observed >= due ? new DOMException('Bid deadline', 'TimeoutError') : undefined);
        resolve();
      };
      const stop = (): void => finish(this.scheduler.now());
      const wake = (): void => {
        if (round.signal.aborted) return;
        const observed = this.scheduler.now();
        if (observed >= due) finish(observed);
        else timer = this.scheduler.setTimer(due - observed, wake);
      };
      let timer = this.scheduler.setTimer(deadline, wake);
      signal.addEventListener('abort', stop, { once: true });
      roomAgents.forEach(async (agent, index) => {
        let bid: FloorBid;
        try {
          bid = await agent.bid(window, round.signal, prepare ? BID_LIMITS : undefined);
        } catch (error) {
          bid = { pass: true, score: 0, error: error instanceof Error ? error.message : 'Bid request failed.' };
        }
        if (round.signal.aborted) return;
        // A completion can be queued ahead of the deadline wake at the
        // same clock sample. The preparation window is half-open.
        const observed = this.scheduler.now();
        if (prepare && observed >= due) return finish(observed);
        if (prepare && !bid.pass && (bid.error || !bid.prepared?.trim())) {
          bid = { pass: true, score: 0, failure: 'invalid', error: 'Missing prepared reply.' };
        }
        bids[index] = bid;
        pending.delete(index);
        if (!pending.size || (prepare && selectBidder(ids, bids, window, this.botTurnCount).length)) finish(observed);
      });
    });

    if (signal.aborted || this.currentEpoch !== expectedEpoch) return undefined;

    const failures: { readonly id: string; readonly error: string }[] = [];
    for (let index = 0; index < roomAgents.length; index += 1) {
      const agent = roomAgents[index];
      const bid = bids[index];
      if (agent !== undefined && bid?.error !== undefined) {
        failures.push({ id: agent.id, error: bid.error });
      }
    }
    if (failures.length > 0) {
      this.callbacks?.onBidFailures?.(failures);
    }

    const winners = selectBidder(
      roomAgents.map((agent) => agent.id),
      bids,
      window,
      this.botTurnCount,
    );
    const ballots = roomAgents.map(({ id }, index): Ballot => {
      const bid = bids[index];
      if (pending.has(index)) return { id, status: prepare && winners.length ? 'cancelled' : 'timeout' };
      if (bid?.failure) return { id, status: bid.failure };
      if (!bid || bid.error !== undefined) return { id, status: 'error' };
      if (bid.pass) return { id, status: 'pass' };
      return { id, status: 'bid', score: bid.score, penalty: penalties[index] ?? 0 };
    });
    if (prepare) {
      const timing = { preparationEpoch: expectedEpoch, elapsedMs };
      const id = winners[0];
      const text = id ? bids[ids.indexOf(id)]?.prepared : undefined;
      return id && text
        ? { ...timing, kind: 'decision', reason: 'bid', selected: [id], ballots, threshold, prepared: { id, text, epoch: expectedEpoch } }
        : { ...timing, kind: 'decision', reason: 'silence', selected: [], ballots, threshold };
    }
    if (!winners.length && window.at(-1)?.sender.isHuman && pending.size) {
      const start = roomAgents.findIndex(agent => agent.id === this.lastFallback) + 1;
      const candidates = [...roomAgents.slice(start), ...roomAgents.slice(0, start)];
      const fallback = candidates.find(agent => ballots.some(b => b.id === agent.id && b.status === 'timeout'));
      if (fallback) return { kind: 'decision', reason: 'fallback', selected: [fallback.id], ballots, threshold };
    }
    return { kind: 'decision', reason: winners.length ? 'bid' : 'silence', selected: winners, ballots, threshold };
  }

  private async generateAndPost(
    agent: RoomAgentPort,
    expectedEpoch: number,
    signal: AbortSignal,
    isMentioned: boolean,
  ): Promise<void> {
    this.phase = 'generating';
    this.typingAgentId = agent.id;
    this.callbacks?.onTypingIndicator?.(agent.id, true);
    if (signal.aborted || this.currentEpoch !== expectedEpoch) return;
    const historySnapshot = this.historyList.slice();
    let reply: GeneratedReply | null = null;
    try {
      reply = await agent.generate(historySnapshot, signal, { mentioned: isMentioned });
    } catch (error: unknown) {
      reply = null;
      if (!signal.aborted && this.currentEpoch === expectedEpoch) {
        this.callbacks?.onGenerateFailure?.(
          agent.id,
          error instanceof Error ? error.message : 'Generation request failed.',
        );
      }
    } finally {
      if (this.currentEpoch === expectedEpoch && this.typingAgentId === agent.id) {
        this.typingAgentId = null;
        this.callbacks?.onTypingIndicator?.(agent.id, false);
      }
    }

    // Atomic commit guard: drop reply if room moved on during generation.
    if (signal.aborted || this.currentEpoch !== expectedEpoch) {
      return;
    }

    this.publish(agent, reply, expectedEpoch, isMentioned);
  }

  private publish(agent: RoomAgentPort, reply: GeneratedReply | null, expectedEpoch: number, isMentioned: boolean): void {
    this.activeAbort = null;
    this.callbacks?.onActivity?.({ kind: !reply ? 'failure' : reply.declined ? 'decline' : 'reply', id: agent.id });
    if (reply === null || reply.declined) {
      this.attemptedInCurrentBurst.add(agent.id.toLowerCase());
      if (isMentioned) {
        const agentIds = this.getAgents().map((candidate) => candidate.id);
        const mentioned = extractMentionsSinceLastBotTurn(this.mentionWindow(), agentIds, this.attemptedInCurrentBurst);
        if (!mentioned.yieldToHuman && mentioned.agents.length > 0) {
          this.scheduleBotContinuation(expectedEpoch);
          return;
        }
      }
      this.settleIdle(expectedEpoch);
      return;
    }

    // 4. Commit to room (re-enters onMessage, incrementing consecutiveBotTurns).
    this.callbacks?.onPostMessage?.(agent.id, reply.text);
    if (this.currentEpoch !== expectedEpoch) {
      return;
    }
    this.onMessage({
      sender: { id: agent.id, isHuman: false },
      text: reply.text,
      ...(reply.turnId !== undefined ? { turnId: reply.turnId } : {}),
    });
  }
}
