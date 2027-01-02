import type { ProjectState } from './project.js';
import genesis from './room-genesis.json' with { type: 'json' };
import { type BidLimits, validBidLimits } from './agent-protocol.js';

export interface HumanSubmission {
  readonly submissionId: string;
  readonly agent: string;
  readonly text: string;
  readonly mentions: readonly string[];
}

export interface HumanReference {
  readonly submissionId: string;
  readonly commitId: string;
}

export interface DraftLink {
  readonly bindingId: string;
  readonly source: string;
  readonly basis: string;
  readonly commitId: string;
}

export function draftSubmissionId(bindingId: string, source: string) {
  return 'draft:' + bindingId + ':' + source;
}

// A ballot records the outcome, never private model reasoning or provider output.
export type Ballot =
  | { id: string; status: 'bid'; score: number; penalty: number }
  | { id: string; status: 'pass' | 'error' | 'invalid' | 'timeout' | 'cancelled' };

export interface Preparation {
  kind: 'prepare';
  human?: HumanReference;
  ids: readonly string[];
  epoch: number;
  deadlineMs: number;
  // Historical preparations predate the structured provider budget.
  limits?: BidLimits;
  threshold: number;
  penalties: readonly number[];
}

export interface FloorDecision {
  kind: 'decision';
  human?: HumanReference;
  preparationEpoch?: number;
  elapsedMs?: number;
  prepared?: { id: string; text: string; epoch: number };
  reason: 'direct' | 'bid' | 'fallback' | 'silence' | 'yield';
  selected: readonly string[];
  ballots: readonly Ballot[];
  threshold: number;
}

export type Warmup = { kind: 'warmup'; id: string; state: 'warming' | 'ready' | 'failed'; elapsedMs?: number };

// desk.room-binding.v1 accepts only the W_chat genesis verified by the Rust host.
// Keep this pin when introducing later cuts so old receipts still replay.
const pinnedGenesis = JSON.stringify(genesis);
const localHuman = genesis.roster.find(p => p.role === 'human' && p.config_rev === 'human@local')?.participant_id;
const seats = genesis.roster.filter(p => p.role === 'agent').map(p => p.participant_id);

export interface RoomBinding {
  readonly project: string;
  readonly projection: string;
  readonly participant: string;
  readonly ownerEpoch: number;
  readonly basis: typeof genesis;
}

export interface RoomEntry {
  readonly status: 'available';
  readonly session: string;
  readonly commitId: string;
  readonly binding: RoomBinding;
}

export type RoomFact =
  | { kind: 'bind'; binding: RoomBinding; projection: string; profiles: readonly string[] }
  | Preparation
  | (HumanSubmission & { kind: 'human'; projection?: string; draft?: DraftLink })
  | Warmup
  | FloorDecision
  | { kind: 'roster' | 'poll'; ids: readonly string[] }
  | { kind: 'limit' }
  | { kind: 'cancel'; human?: HumanReference; submissionId?: string; recovered?: true }
  | { kind: 'firstOutput' | 'synthesis' | 'reply' | 'decline' | 'failure' | 'interrupted' | 'voice' | 'voiced' | 'voiceError'; id: string };

export interface RoomRecord {
  session: string;
  recordedAtMs: number;
  turn?: string;
  fact: RoomFact;
}

export interface LedgerLine {
  text: string;
  tone: 'normal' | 'muted' | 'success' | 'warning' | 'accent' | 'error';
}

const line = (text: string, tone: LedgerLine['tone'] = 'normal'): LedgerLine => ({ text, tone });
export function describeRoom(fact: RoomFact): LedgerLine[] {
  switch (fact.kind) {
    case 'bind': return [line('Room bound', 'muted')];
    case 'human': return [line('Message sent', 'muted')];
    case 'warmup': {
      if (fact.state === 'warming') return [line(fact.id + ' warming up…', 'muted')];
      const elapsed = ((fact.elapsedMs ?? 0) / 1000).toFixed(1) + 's';
      return [fact.state === 'ready' ? line(fact.id + ' ready · ' + elapsed, 'success')
        : line(fact.id + ' warm-up failed · ' + elapsed, 'warning')];
    }
    case 'roster': return fact.ids.map(id => line(id + ' joined the room', 'muted'));
    case 'prepare': return [line('Preparing replies · ' + fact.ids.join(', '), 'muted')];
    case 'poll': return [line('Checking bids · ' + fact.ids.join(', '), 'muted')];
    case 'limit': return [line('Three replies · back to you', 'muted')];
    case 'cancel': return [line(fact.recovered ? 'Recovered missing Stop' : 'Turn interrupted', 'warning')];
    case 'firstOutput': return [line(fact.id + ' started replying', 'muted')];
    case 'synthesis': return [line('Preparing speech · ' + fact.id, 'muted')];
    case 'reply': return [line(fact.id + ' posted a reply', 'success')];
    case 'decline': return [line(fact.id + ' declined to speak', 'warning')];
    case 'failure': return [line(fact.id + ' could not reply', 'error')];
    case 'voice': return [line(fact.id + ' is speaking', 'accent')];
    case 'voiced': return [line(fact.id + ' finished speaking', 'muted')];
    case 'interrupted': return [line(fact.id + ' · speech interrupted', 'warning')];
    case 'voiceError': return [line(fact.id + ' · playback failed', 'error')];
    case 'decision': break;
  }
  const lines = fact.ballots.map(ballot => {
    const { id } = ballot;
    if (ballot.status === 'pass') return line(id + ' passed', 'muted');
    if (ballot.status === 'error') return line(id + ' · bid failed', 'error');
    if (ballot.status === 'invalid') return line(id + ' · invalid prepared reply', 'warning');
    if (ballot.status === 'cancelled') return line(id + ' · another reply was ready', 'muted');
    if (ballot.status !== 'bid') return line(id + ' · bid timed out', 'warning');
    const score = ballot.penalty ? ballot.score + ' − ' + ballot.penalty : ballot.score;
    return line(id + ' bid ' + score + ' · needs ' + fact.threshold, 'normal');
  });
  const [speaker, ...queue] = fact.selected;
  if (!speaker) {
    lines.push(line(fact.reason === 'yield' ? 'Floor returned to you' : 'No qualifying bid', 'muted'));
  } else {
    if (queue.length) lines.push(line('Queued · ' + queue.join(', '), 'muted'));
    lines.push(line(speaker + (fact.reason === 'direct' ? ' · directly requested'
      : fact.reason === 'fallback' ? ' · timeout fallback' : ' won the floor'), 'accent'));
    if (fact.elapsedMs !== undefined) lines.push(line('Ready in ' + fact.elapsedMs + ' ms', 'muted'));
    if (!fact.prepared) lines.push(line(speaker + ' is thinking…', 'muted'));
  }
  return lines;
}

export function humanPostIndex(history: readonly { room?: RoomRecord }[], submissionId: string): number {
  return history.findIndex(({ room }) => room?.fact.kind === 'human' && room.fact.submissionId === submissionId);
}

// A Stop can cover both the last verified post and a pending continuation.
// Older records with neither reference used the turn alone.
function cancelledBy(fact: Extract<RoomFact, { kind: 'cancel' }>, human?: HumanReference): boolean {
  if (!fact.submissionId && !fact.human) return true;
  return !!human && (fact.submissionId === human.submissionId
    || (fact.human?.submissionId === human.submissionId && fact.human.commitId === human.commitId));
}

// A conversational turn can contain several submissions. Only the newest
// verified post of the current session can authorize a new release.
export function requireCurrentHuman(state: ProjectState, session: string, turn?: string, human?: HumanReference): void {
  const i = state.activity.findLastIndex(({ room }) => room?.session === session
    && (room.fact.kind === 'human' || (room.fact.kind === 'cancel'
      && (room.turn === turn || (!!room.fact.submissionId && room.fact.submissionId === human?.submissionId))
      && cancelledBy(room.fact, human))));
  const entry = state.activity[i];
  const post = entry?.room?.fact;
  const tick = state.ticks[i];
  if (!turn || !human || entry?.actor !== 'human:local' || entry.room?.turn !== turn
    || post?.kind !== 'human' || !post.projection || post.submissionId !== human.submissionId
    || tick?.posture !== 'committed' || !tick.commitId || tick.commitId !== human.commitId) {
    throw Error('Missing or stale human submission.');
  }
}

// The version is committed with the Echo event. Historical unversioned
// activities can be replayed, but can never authorize a new floor release.
export function admitRoom(state: ProjectState, room: RoomRecord, actor: string, invocation: string, legacy: boolean): string {
  const { fact, turn, session } = room;
  if (fact.kind === 'bind') {
    const { binding } = fact;
    if (legacy || actor !== 'human:local' || !session || invocation !== session || turn !== undefined
      || state.roomBindings?.has(session) || binding.ownerEpoch !== (state.roomBindings?.size ?? 0) + 1
      || binding.project !== state.name || !/^[0-9a-f]{64}$/u.test(fact.projection)
      || binding.projection !== fact.projection || !localHuman || binding.participant !== localHuman
      || fact.profiles.length !== seats.length || seats.some((id, i) => id !== fact.profiles[i])
      || JSON.stringify(binding.basis) !== pinnedGenesis) throw Error('Invalid or duplicate room binding.');
    return 'desk.room-binding.v1';
  }
  const guarded = fact.kind === 'human' || fact.kind === 'prepare' || fact.kind === 'decision';
  if (fact.kind === 'cancel' && fact.submissionId !== undefined) {
    if (legacy || actor !== 'desk' || !session || session !== invocation || !fact.submissionId || !!fact.human !== !!turn) {
      throw Error('Invalid pending cancellation.');
    }
    return 'desk.human-post.v1';
  }
  if (!guarded) return '';
  if (fact.kind === 'human') {
    if (actor !== 'human:local' || !session || !turn || !fact.submissionId || fact.submissionId !== invocation
      || state.activity.some(({ room }) => room?.session === session && room.fact.kind === 'cancel'
        && room.fact.submissionId === fact.submissionId)
      || fact.submissionId === turn || humanPostIndex(state.activity, fact.submissionId) !== -1
      || (legacy ? fact.projection !== undefined : !fact.projection || !fact.text.trim() || !fact.agent
        || !Array.isArray(fact.mentions) || fact.mentions.some(id => typeof id !== 'string' || !id))) {
      throw Error('Invalid or duplicate human submission.');
    }
    if (fact.draft !== undefined) {
      const index = state.roomBindings?.get(session) ?? -1;
      const owner = state.activity[index]?.room?.fact;
      const binding = state.ticks[index];
      const { bindingId, source, basis, commitId } = fact.draft;
      // The bounded draft pilot must still have one Echo edit left to clear on acceptance.
      const cut = /^([1-9]\d{0,19}):([1-9]\d{0,2}):[a-f0-9]{64}$/u;
      const before = cut.exec(source);
      const after = cut.exec(basis);
      if (legacy || fact.agent !== 'floor' || owner?.kind !== 'bind' || owner.binding.ownerEpoch !== state.roomBindings?.size
        || owner.projection !== fact.projection || binding?.posture !== 'committed' || binding.commitId !== bindingId
        || !before || !after || before[1] !== after[1] || Number(after[2]) !== Number(before[2]) + 1
        || Number(after[2]) >= 256 || !/^[a-f0-9]{64}$/u.test(commitId)
        || fact.submissionId !== draftSubmissionId(bindingId, source)) {
        throw Error('Invalid draft or room binding.');
      }
      return 'desk.draft-post.v1';
    }
  } else {
    if (legacy) {
      if (fact.human !== undefined) throw Error('Unversioned human reference.');
    } else {
      if (actor !== 'desk' || !session || session !== invocation) throw Error('Invalid floor actor or session.');
      requireCurrentHuman(state, session, turn, fact.human);
    }
    admitPreparedFloor(state.activity, room);
  }
  return legacy ? '' : 'desk.human-post.v1';
}

// Admission runs both on append and during cold Echo replay. Each preparation
// authorizes one attempt per seat and exactly one close on this session/turn.
export function admitPreparedFloor(history: readonly { room?: RoomRecord }[], next: RoomRecord): void {
  const { fact } = next;
  if (fact.kind !== 'prepare' && !(fact.kind === 'decision' && (fact.preparationEpoch !== undefined || fact.prepared))) return;
  if (!next.turn) throw Error('Missing floor turn.');
  const prior = history.findLast(({ room }) => room?.session === next.session
    && (room.fact.kind === 'prepare' || room.fact.kind === 'decision'
      || (room.fact.kind === 'cancel' && cancelledBy(room.fact, fact.human))))?.room;
  if (fact.kind === 'prepare') {
    if (!fact.ids.length || new Set(fact.ids).size !== fact.ids.length || fact.penalties.length !== fact.ids.length
      || !Number.isSafeInteger(fact.epoch) || fact.deadlineMs !== 30_000
      || (fact.limits !== undefined && !validBidLimits(fact.limits))
      || (prior?.fact.kind === 'prepare' && prior.fact.epoch >= fact.epoch)
      || (prior?.fact.kind === 'decision' && (prior.fact.preparationEpoch ?? -1) >= fact.epoch)) {
      throw Error('Invalid floor preparation.');
    }
    return;
  }
  const intent = prior?.fact;
  if (intent?.kind !== 'prepare' || prior?.turn !== next.turn || intent.epoch !== fact.preparationEpoch
    || intent.human?.submissionId !== fact.human?.submissionId || intent.human?.commitId !== fact.human?.commitId
    || intent.threshold !== fact.threshold || intent.ids.length !== fact.ballots.length
    || fact.elapsedMs === undefined || !Number.isFinite(fact.elapsedMs) || fact.elapsedMs < 0 || fact.elapsedMs > intent.deadlineMs) {
    throw Error('Stale floor preparation.');
  }
  const eligible: string[] = [];
  if (intent.limits) {
    const expired = fact.elapsedMs === intent.deadlineMs;
    if (!Number.isSafeInteger(fact.elapsedMs) || expired !== fact.ballots.some(b => b.status === 'timeout')
      || (expired && fact.reason !== 'silence')) throw Error('Invalid preparation deadline outcome.');
  }
  for (const [index, ballot] of fact.ballots.entries()) {
    if (intent.ids[index] !== ballot.id) throw Error('Wrong floor seat.');
    if (ballot.status !== 'bid') continue;
    if (ballot.penalty !== intent.penalties[index] || !Number.isFinite(ballot.score) || ballot.score < 0 || ballot.score > 10) {
      throw Error('Invalid floor score.');
    }
    if (ballot.score - ballot.penalty >= intent.threshold) eligible.push(ballot.id);
  }
  const ready = fact.prepared;
  if (!eligible.length && fact.reason === 'silence' && !fact.selected.length && !ready) return;
  if (eligible.length !== 1 || fact.reason !== 'bid' || fact.selected.length !== 1 || !ready
    || eligible[0] !== ready.id || ready.id !== fact.selected[0] || ready.epoch !== intent.epoch || !ready.text.trim()) {
    throw Error('Unprepared floor award.');
  }
}
