import { spawn } from 'node:child_process';
import { access, constants } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import type { TypingPort } from './typing.js';

export async function openTyping(): Promise<(TypingPort & { stop(): void }) | undefined> {
  if (process.platform !== 'darwin') return undefined;
  for (const build of ['release', 'debug']) {
    const path = fileURLToPath(new URL('../target/' + build + '/desk-synth', import.meta.url));
    if (!await access(path, constants.X_OK).then(() => true, () => false)) continue;
    // Older synth versions ignore --live. Redirect their demo to the null device.
    const child = spawn(path, ['--live', '--out', '/dev/null'], { stdio: ['pipe', 'ignore', 'ignore'] });
    const input = child.stdin;
    const stop = () => { if (child.exitCode === null && !child.killed) child.kill(); };
    child.on('error', () => input.destroy());
    input.on('error', stop);
    return {
      now: () => performance.now(),
      play({ midi, voice, pan, gain, duration }) {
        if (!input.writable || input.writableLength >= 80) return;
        input.write(Buffer.from([midi, voice, Math.round(100 + pan * 100), Math.round(gain), Math.round(duration)]));
      },
      stop,
    };
  }
  return undefined;
}
