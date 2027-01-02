// Silent test data used only with fake Studio ports.
export function silentTrack(count = 1, overrides = {}) {
  return {
    bpm: 72, ticksPerBeat: 4, patches: [{ waveform: 'sine' }],
    notes: Array.from({ length: count }, (_, startTick) => ({
      channel: 0, midi: 60, startTick, durationTicks: 1, velocity: 0,
    })),
    ...overrides,
  };
}
