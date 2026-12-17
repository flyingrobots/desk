export const LEVEL_INTERVAL_MS = 50;

function pcmAudio(wave: Buffer) {
  if (wave.length < 12 || wave.toString('ascii', 0, 4) !== 'RIFF' || wave.toString('ascii', 8, 12) !== 'WAVE') return;
  let channels = 0;
  let rate = 0;
  for (let offset = 12; offset + 8 <= wave.length;) {
    const name = wave.toString('ascii', offset, offset + 4);
    const start = offset + 8;
    const size = wave.readUInt32LE(offset + 4);
    const end = start + size;
    if (end > wave.length) return;
    if (name === 'fmt ' && size >= 16) {
      if (wave.readUInt16LE(start) !== 1 || wave.readUInt16LE(start + 14) !== 16) return;
      channels = wave.readUInt16LE(start + 2);
      rate = wave.readUInt32LE(start + 4);
    } else if (name === 'data' && channels > 0 && rate > 0 && size % (channels * 2) === 0) {
      return { channels, rate, samples: wave.subarray(start, end) };
    }
    offset = end + (size % 2);
  }
  return undefined;
}

/** Adds two quiet reflections, keeping the original speech at the front of the mix. */
export function addSpeechEcho(wave: Buffer): Buffer {
  const pcm = pcmAudio(wave);
  if (pcm === undefined) return wave;
  const delay = Math.round(pcm.rate * 0.19) * pcm.channels * 2;
  const size = pcm.samples.length + 2 * delay;
  const result = Buffer.alloc(44 + size);
  result.write('RIFF', 0);
  result.writeUInt32LE(result.length - 8, 4);
  result.write('WAVEfmt ', 8);
  result.writeUInt32LE(16, 16);
  result.writeUInt16LE(1, 20);
  result.writeUInt16LE(pcm.channels, 22);
  result.writeUInt32LE(pcm.rate, 24);
  result.writeUInt32LE(pcm.rate * pcm.channels * 2, 28);
  result.writeUInt16LE(pcm.channels * 2, 32);
  result.writeUInt16LE(16, 34);
  result.write('data', 36);
  result.writeUInt32LE(size, 40);
  const sample = (offset: number) => offset < 0 || offset >= pcm.samples.length ? 0 : pcm.samples.readInt16LE(offset);
  for (let offset = 0; offset < size; offset += 2) {
    const mixed = 0.77 * sample(offset) + 0.19 * sample(offset - delay) + 0.09 * sample(offset - 2 * delay);
    result.writeInt16LE(Math.max(-32768, Math.min(32767, Math.round(mixed))), 44 + offset);
  }
  return result;
}

export function waveLevels(wave: Buffer): number[] {
  const pcm = pcmAudio(wave);
  if (pcm === undefined) return [];
  const window = Math.max(1, Math.floor(pcm.rate * LEVEL_INTERVAL_MS / 1000)) * pcm.channels * 2;
  const levels: number[] = [];
  for (let cursor = 0; cursor < pcm.samples.length;) {
    const end = Math.min(pcm.samples.length, cursor + window);
    const count = (end - cursor) / 2;
    let sum = 0;
    while (cursor < end) {
      const sample = pcm.samples.readInt16LE(cursor) / 32768;
      sum += sample * sample;
      cursor += 2;
    }
    levels.push(Math.min(1, Math.sqrt(sum / count) * 4));
  }
  return levels;
}
