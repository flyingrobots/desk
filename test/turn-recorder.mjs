// Use only when the test explicitly isolates presentation or scheduling.
// Real room admission and replay run against openAgents in floor-modes.
export function fakeTurnRecorder() {
  let counter = 0;
  return async (_text, _agent, prior) => prior ?? 'turn-' + (++counter);
}

// Isolate legacy score-only scheduling with explicit receipt ports. Keep
// bare recorders for refusal tests and real Echo for the authority checks.
export function fakeRoomReceipts() {
  let latest;
  let release;
  return {
    async verifyHumanPost({ submissionId }, turn) {
      latest = { submissionId, commitId: turn + '/' + submissionId };
      return latest;
    },
    async recordRoom(fact, turn) {
      if (fact.kind === 'prepare' || fact.kind === 'decision') {
        if (!latest || fact.human !== latest) throw Error('Unexpected human reference.');
        release = { fact, turn };
      }
      return fact;
    },
    async verifyRoomRelease(fact, turn) {
      if (!release || release.fact !== fact || release.turn !== turn) throw Error('Unexpected floor release.');
    },
  };
}

// Let the receipt and provider promises drain before reading the rendered
// frame. This leaves the virtual floor clock at exactly the requested time.
export async function pulseRoom(runtime, seconds) {
  await runtime.pulse(seconds);
  await new Promise(resolve => setImmediate(resolve));
  await runtime.settle();
}
