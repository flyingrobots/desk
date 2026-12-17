export const LEVEL_INTERVAL_MS = 50;

/** Read a short RMS envelope from a PCM WAV without retaining the audio in the UI. */
export function waveLevels(wave: Buffer): number[] {
  if (wave.length < 12 || wave.toString('ascii', 0, 4) !== 'RIFF' || wave.toString('ascii', 8, 12) !== 'WAVE') return [];
  let samplesPerWindow = 0;
  for (let offset = 12; offset + 8 <= wave.length;) {
    const name = wave.toString('ascii', offset, offset + 4);
    const start = offset + 8;
    const size = wave.readUInt32LE(offset + 4);
    const end = start + size;
    if (end > wave.length) return [];
    if (name === 'fmt ' && size >= 16) {
      if (wave.readUInt16LE(start) !== 1 || wave.readUInt16LE(start + 14) !== 16) return [];
      const channels = wave.readUInt16LE(start + 2);
      const rate = wave.readUInt32LE(start + 4);
      samplesPerWindow = Math.floor(rate * LEVEL_INTERVAL_MS / 1000) * channels;
    } else if (name === 'data' && samplesPerWindow > 0) {
      const levels: number[] = [];
      for (let cursor = start; cursor + 1 < end;) {
        const windowEnd = Math.min(end - (size % 2), cursor + samplesPerWindow * 2);
        const count = (windowEnd - cursor) / 2;
        let sum = 0;
        while (cursor < windowEnd) {
          const sample = wave.readInt16LE(cursor) / 32768;
          sum += sample * sample;
          cursor += 2;
        }
        levels.push(Math.min(1, Math.sqrt(sum / count) * 4));
      }
      return levels;
    }
    offset = end + (size % 2);
  }
  return [];
}
