// Pure projections. The kernel, never the transition effect, selects the winner.
export function precedingAward(history) {
  const branch = history?.branches.find(b => b.worldline_id === history.cursor_worldline_id);
  return branch?.cuts.findLast(c => c.cut_index < history.cursor_cut_index &&
    c.milestone_tag === "round_resolved_winner");
}

// End is exclusive. Only the portion actually scheduled before the stop can be heard.
export function reverseTail(channels, end, limit) {
  if (!Number.isSafeInteger(end) || !Number.isSafeInteger(limit) || end < 0 || limit < 0) {
    throw new RangeError("Expected nonnegative frame counts");
  }
  const count = Math.min(end, limit);
  return channels.map(samples => {
    if (end > samples.length) throw new RangeError("Past the end of the source");
    return samples.slice(end - count, end).reverse();
  });
}

// An asymmetric tape transport sound for the otherwise silent fixture.
// No microphone, external sample, recorded voice or room audio is required.
export function mechanism(rate) {
  const samples = new Float32Array(Math.round(rate * 1.6));
  let seed = 71;
  let phase = 0;
  let last = 0;
  for (let i = 0; i < samples.length; i++) {
    const t = i / rate;
    const u = i / samples.length;
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    const noise = seed / 2147483648 - 1;
    const speed = Math.sin(Math.PI * u) ** 0.7;
    phase += 2 * Math.PI * (92 + speed * 340 + 32 * u) / rate;
    const pawl = Math.exp(-((t * 14 + t * t * 8) % 1) * 18);
    const click = Math.exp(-Math.abs(t - 0.046) * 120);
    const hiss = (noise - last) * (0.022 * speed + 0.06 * pawl + 0.15 * click);
    last = noise;
    samples[i] = Math.min(1, i / 120, (samples.length - i) / 120) *
      (hiss + speed * (0.078 * Math.sin(phase) + 0.031 * Math.sin(2.016 * phase)) +
       click * 0.32 * Math.sin(phase * 0.58));
  }
  return samples;
}

// Equal-duration linear ramps. Their integral is the exact source duration.
export function ratePlan(seconds) {
  const duration = Math.min(1.18, seconds);
  const edge = 0.7;
  return { duration, edge, peak: 2 * seconds / duration - edge };
}

export function createDeck(report) {
  let context;
  let source;
  let forward;
  let ticket = 0;

  function cancel() {
    ticket++;
    source?.stop();
    source = null;
    forward = null;
    report("");
  }

  function open() {
    context ??= new AudioContext();
    return context;
  }

  function play(buffer, reverse, label) {
    const ctx = context;
    const node = ctx.createBufferSource();
    const gain = ctx.createGain();
    node.buffer = buffer;
    node.connect(gain).connect(ctx.destination);
    const start = ctx.currentTime;
    const { duration, edge, peak } = ratePlan(buffer.duration);
    const length = reverse ? duration : buffer.duration;
    if (reverse) {
      node.playbackRate.setValueAtTime(edge, start);
      node.playbackRate.linearRampToValueAtTime(peak, start + length / 2);
      node.playbackRate.linearRampToValueAtTime(edge, start + length);
    }
    const fade = Math.min(0.012, length / 4);
    gain.gain.setValueAtTime(0, start);
    gain.gain.linearRampToValueAtTime(0.65, start + fade);
    gain.gain.setValueAtTime(0.65, start + length - fade);
    gain.gain.linearRampToValueAtTime(0, start + length);
    node.onended = () => {
      node.disconnect();
      gain.disconnect();
      if (source !== node) return;
      source = null;
      report(reverse ? "" : "Clip ready · R to reverse");
    };
    source = node;
    if (!reverse) forward = { buffer, start };
    node.start(start);
    report(label);
  }

  async function preview(file) {
    cancel();
    const id = ticket;
    try {
      if (file.size > 4000000 || !/\.wav$/i.test(file.name)) throw new Error();
      const ctx = open();
      await ctx.resume();
      if (id !== ticket) return;
      const buffer = await ctx.decodeAudioData(await file.arrayBuffer());
      if (id !== ticket) return;
      if (buffer.numberOfChannels > 2 || buffer.duration > 12 || !buffer.length) throw new Error();
      play(buffer, false, "Local clip · R to reverse");
    } catch {
      if (id === ticket) report("Use a mono or stereo WAV · up to 12 s / 4 MB");
    }
  }

  async function rewind() {
    const clip = forward;
    const count = clip ? Math.min(clip.buffer.length,
      Math.max(0, Math.floor((context.currentTime - clip.start) * clip.buffer.sampleRate))) : 0;
    cancel();
    const id = ticket;
    try {
      const ctx = open();
      const requested = performance.now();
      await ctx.resume();
      if (id !== ticket || performance.now() - requested > 250) return;
      if (clip && !count) return;
      const input = clip
        ? Array.from({ length: clip.buffer.numberOfChannels }, (_, i) => clip.buffer.getChannelData(i))
        : [mechanism(ctx.sampleRate)];
      const samples = reverseTail(input, clip ? count : input[0].length, Math.floor(ctx.sampleRate * 3));
      const buffer = ctx.createBuffer(samples.length, samples[0].length, ctx.sampleRate);
      samples.forEach((data, i) => buffer.copyToChannel(data, i));
      play(buffer, true, clip ? "Reversing local clip" : "Rewind cue");
    } catch {
      if (id === ticket) report("Audio unavailable");
    }
  }

  return { preview, rewind, cancel };
}
