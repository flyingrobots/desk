// Use only when the test explicitly isolates presentation or scheduling.
// Real room admission and replay run against openAgents in floor-modes.
export function fakeTurnRecorder() {
  let counter = 0;
  return async (_text, _agent, prior) => prior ?? 'turn-' + (++counter);
}
