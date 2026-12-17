import { execFile } from 'node:child_process';
import { constants } from 'node:fs';
import { access, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { homedir, tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import { promisify } from 'node:util';
import { addSpeechEcho, LEVEL_INTERVAL_MS, waveLevels } from './wave-levels.js';
import type { Speech } from './speech.js';

const execute = promisify(execFile);

async function findExecutable(name: string, candidates: string[] = []): Promise<string | undefined> {
  const directories = (process.env['PATH'] ?? '').split(delimiter).filter(Boolean);
  for (const path of [...candidates, ...directories.map((directory) => join(directory, name))]) {
    const executable = await access(path, constants.X_OK).then(() => true, () => false);
    if (executable) return path;
  }
  return undefined;
}

async function withSpeechFile(text: string, run: (input: string, output: string) => Promise<void>): Promise<void> {
  const directory = await mkdtemp(join(tmpdir(), 'desk-speech-'));
  try {
    const input = join(directory, 'reply.txt');
    await writeFile(input, text, { mode: 0o600 });
    await run(input, join(directory, 'reply.wav'));
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

export async function openSpeech(): Promise<Speech> {
  const mac = process.platform === 'darwin';
  const userBin = join(homedir(), '.local', 'bin');
  const [native, kokoro, player, uv] = await Promise.all([
    mac ? findExecutable('say', ['/usr/bin/say']) : findExecutable('espeak-ng'),
    findExecutable('kokoro', [
      join(userBin, 'kokoro'),
      join(process.env['UV_TOOL_DIR'] ?? join(homedir(), '.local/share/uv/tools'), 'ai-tts/bin/kokoro'),
    ]),
    mac ? findExecutable('afplay', ['/usr/bin/afplay']) : findExecutable('aplay'),
    findExecutable('uv', [join(userBin, 'uv')]),
  ]);
  const nativeName = mac ? 'macOS' : 'eSpeak NG';
  const engines = [...(kokoro && player ? ['Kokoro'] : []), ...(native ? [nativeName] : [])];
  return {
    canInstallKokoro: uv !== undefined && player !== undefined && !engines.includes('Kokoro'),
    engines,
    async speak(source, text, engine, signal, level) {
      await withSpeechFile(text, async (input, output) => {
        if (engine === nativeName && native !== undefined) {
          level(null);
          await execute(native, ['-f', input], { signal });
        } else if (engine === 'Kokoro' && kokoro !== undefined && player !== undefined) {
          const voice = source === 'desk-agy' ? 'af_heart' : 'am_michael';
          await execute(kokoro, ['--voice', voice, '-i', input, '-o', output], { signal });
          const wave = addSpeechEcho(await readFile(output, { signal }));
          await writeFile(output, wave, { signal });
          const levels = waveLevels(wave);
          const started = performance.now();
          const report = () => level(levels[Math.floor((performance.now() - started) / LEVEL_INTERVAL_MS)] ?? 0);
          if (levels.length === 0) {
            level(null);
            await execute(player, [output], { signal });
          } else {
            report();
            const timer = setInterval(report, LEVEL_INTERVAL_MS);
            try {
              await execute(player, [output], { signal });
            } finally {
              clearInterval(timer);
            }
          }
        } else {
          throw new Error('The selected speech engine is unavailable.');
        }
      });
    },
    async setup() {
      if (uv === undefined || player === undefined) throw new Error('Kokoro needs uv and an audio player.');
      await execute(uv, ['tool', 'install', '--python', '3.12', '--with', 'soundfile', 'kokoro==0.9.4'], { timeout: 600_000 });
      const installed = await findExecutable('kokoro', [join(userBin, 'kokoro')]);
      if (installed === undefined) throw new Error('Kokoro executable was not found.');
      await withSpeechFile('Speech is ready.', async (input, output) => {
        await execute(installed, ['-i', input, '-o', output], { timeout: 600_000 });
      });
      return openSpeech();
    },
  };
}
