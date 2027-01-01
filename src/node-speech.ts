import { execFile, type ChildProcess } from 'node:child_process';
import { constants } from 'node:fs';
import { access, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { homedir, tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import { promisify } from 'node:util';
import { addSpeechEcho, LEVEL_INTERVAL_MS, waveLevels } from './wave-levels.js';
import { createKokoroSession } from './node-kokoro.js';
import { speechChunks } from './speech-chunks.js';
import type { PauseSpeech, Speech } from './speech.js';

const execute = promisify(execFile);

// Pause only the audio player. The model and synthesis worker stay live.
function pausePlayer(child: ChildProcess, signal: AbortSignal, adjust?: (ms: number) => void): PauseSpeech {
  return () => {
    if (signal.aborted || child.exitCode !== null || child.signalCode !== null || !child.kill('SIGSTOP')) return;
    const started = performance.now();
    let paused = true;
    const resume = (): void => {
      if (!paused) return;
      paused = false;
      signal.removeEventListener('abort', resume);
      adjust?.(performance.now() - started);
      child.kill('SIGCONT');
    };
    signal.addEventListener('abort', resume, { once: true });
    return resume;
  };
}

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
  const kokoroSession = kokoro !== undefined ? createKokoroSession(kokoro) : undefined;
  return {
    canInstallKokoro: uv !== undefined && player !== undefined && !engines.includes('Kokoro'),
    engines,
    async warm(engine, signal, voice) {
      if (engine === 'Kokoro') await kokoroSession?.warm(signal, voice);
    },
    async speak(source, text, engine, signal, level, caption, configuredVoice) {
      const chunks = speechChunks(text);
      if (engine === nativeName && native !== undefined) {
        for (const [index, chunk] of chunks.entries()) {
          await withSpeechFile(chunk, async (input) => {
            const playback = execute(native, ['-f', input], { signal });
            caption(chunk, pausePlayer(playback.child, signal));
            level(null, index / chunks.length);
            await playback;
            level(0, (index + 1) / chunks.length);
          });
        }
      } else if (engine === 'Kokoro' && kokoroSession !== undefined && player !== undefined) {
        const voice = configuredVoice ?? (source === 'desk-agy' ? 'af_heart' : 'am_michael');
        let chunkIndex = 0;
        await kokoroSession.speak(voice, chunks, signal, async (output, chunk) => {
          const page = chunkIndex++;
          const progress = (within: number) => (page + within) / chunks.length;
          const wave = addSpeechEcho(await readFile(output, { signal }));
          await writeFile(output, wave, { signal });
          const levels = waveLevels(wave);
          let started = performance.now();
          let paused = false;
          let visible = false;
          const report = () => {
            if (paused) return;
            const index = Math.floor((performance.now() - started) / LEVEL_INTERVAL_MS);
            const amplitude = levels[index] ?? 0;
            if (!visible && (amplitude > 0.01 || levels.length === 0)) {
              caption(chunk, () => {
                const resume = pausePlayer(playback.child, signal, ms => { started += ms; paused = false; })();
                paused = resume !== undefined;
                return resume;
              });
              visible = true;
            }
            if (visible) level(levels.length === 0 ? null : amplitude, progress(Math.min(1, index / Math.max(1, levels.length - 1))));
          };
          const playback = execute(player, [output], { signal });
          const timer = setInterval(report, LEVEL_INTERVAL_MS);
          report();
          try {
            await playback;
            if (!visible) caption(chunk);
            level(0, progress(1));
          } finally {
            clearInterval(timer);
          }
        });
      } else {
        throw new Error('The selected speech engine is unavailable.');
      }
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
