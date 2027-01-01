// A ballot records the outcome, never private model reasoning or provider output.
export type Ballot =
  | { id: string; status: 'bid'; score: number; penalty: number }
  | { id: string; status: 'pass' | 'error' | 'timeout' };

export interface FloorDecision {
  kind: 'decision';
  reason: 'direct' | 'bid' | 'fallback' | 'silence' | 'yield';
  selected: readonly string[];
  ballots: readonly Ballot[];
  threshold: number;
}

export type Warmup = { kind: 'warmup'; id: string; state: 'warming' | 'ready' | 'failed'; elapsedMs?: number };

export type RoomFact =
  | Warmup
  | FloorDecision
  | { kind: 'roster' | 'poll'; ids: readonly string[] }
  | { kind: 'limit' | 'cancel' }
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
    case 'warmup': {
      if (fact.state === 'warming') return [line(fact.id + ' warming up…', 'muted')];
      const elapsed = ((fact.elapsedMs ?? 0) / 1000).toFixed(1) + 's';
      return [fact.state === 'ready' ? line(fact.id + ' ready · ' + elapsed, 'success')
        : line(fact.id + ' warm-up failed · ' + elapsed, 'warning')];
    }
    case 'roster': return fact.ids.map(id => line(id + ' joined the room', 'muted'));
    case 'poll': return [line('Checking bids · ' + fact.ids.join(', '), 'muted')];
    case 'limit': return [line('Three replies · back to you', 'muted')];
    case 'cancel': return [line('Turn interrupted', 'warning')];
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
    lines.push(line(speaker + ' is thinking…', 'muted'));
  }
  return lines;
}
