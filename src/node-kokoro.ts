import { once } from 'node:events';
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

// Keep one pipeline warm for this Desk session. Stdout announces complete files.
const worker = String.raw`
import contextlib
import json
import sys
from pathlib import Path

with contextlib.redirect_stdout(sys.stderr):
    import numpy as np
    import soundfile as sf
    from kokoro import KPipeline
    pipeline = KPipeline(lang_code="a")
    if len(sys.argv) > 1:
        sample = next((part.audio for part in pipeline("Hi.", voice=sys.argv[1]) if part.audio is not None), None)
        if sample is None or sample.numel() == 0:
            raise RuntimeError("Kokoro warm-up produced no audio")
        del sample
print("ready", flush=True)
for line in sys.stdin:
    path, voice = json.loads(line)
    directory = Path(path)
    for index, text in enumerate(json.loads((directory / "chunks.json").read_text(encoding="utf-8"))):
        with contextlib.redirect_stdout(sys.stderr):
            samples = [result.audio.detach().cpu().numpy()
                       for result in pipeline(text, voice=voice) if result.audio is not None]
            if not samples:
                raise RuntimeError("Kokoro generated no audio for a subtitle")
            sf.write(directory / f"{index}.wav", np.concatenate(samples), 24000, subtype="PCM_16")
        print(index, flush=True)
`;

async function openWorker(executable: string, signal: AbortSignal, prime?: string) {
  const entry = await readFile(executable, { encoding: 'utf8', signal });
  const shebang = /^#!([^\r\n]+python(?:[\d.]+)?)$/mu.exec(entry)?.[1];
  // uv uses a shell trampoline when the interpreter path contains spaces.
  const trampoline = /^'''exec' "([^"\r\n]+)" "\$0" "\$@"$/mu.exec(entry)?.[1];
  const python = shebang ?? trampoline;
  if (python === undefined) throw new Error('Unable to locate the Kokoro Python interpreter.');
  const child = spawn(python, ['-u', '-c', worker, ...(prime ? [prime] : [])], { signal, stdio: ['pipe', 'pipe', 'ignore'] });
  const done = new Promise<void>((resolve) => {
    child.once('error', () => resolve());
    child.once('close', () => resolve());
  });
  child.stdin.on('error', () => {});
  const lines = createInterface({ input: child.stdout, crlfDelay: Infinity });
  const output = lines[Symbol.asyncIterator]();
  // The worker is shared with the first real sentence. Only consume its
  // readiness marker here, never in the numbered audio stream.
  const timeout = setTimeout(() => child.kill(), 90_000);
  try {
    if ((await output.next()).value !== 'ready') throw new Error('Kokoro did not start.');
    return { child, done, lines, output };
  } catch (error) {
    child.kill();
    throw error;
  } finally {
    clearTimeout(timeout);
  }
}

export function createKokoroSession(executable: string) {
  let opening: ReturnType<typeof openWorker> | undefined;

  async function getWorker(signal: AbortSignal, prime?: string) {
    if (!opening) {
      signal.throwIfAborted();
      const started = openWorker(executable, signal, prime);
      opening = started;
      // An interrupted worker can take a few frames to exit. Never send the
      // next turn to its closed stdin, even if 'close' has not arrived yet.
      const forget = () => {
        if (opening === started) opening = undefined;
        signal.removeEventListener('abort', forget);
      };
      signal.addEventListener('abort', forget, { once: true });
      void started.then(worker => worker.done).then(forget, forget);
    }
    return opening;
  }

  return {
    async warm(signal: AbortSignal, voice = 'am_michael'): Promise<void> {
      await getWorker(signal, voice);
    },
    async speak(
      voice: string, chunks: readonly string[], signal: AbortSignal,
      play: (file: string, text: string) => Promise<void>,
    ): Promise<void> {
      const directory = await mkdtemp(join(tmpdir(), 'desk-kokoro-'));
      try {
        await writeFile(join(directory, 'chunks.json'), JSON.stringify(chunks), { mode: 0o600, signal });
        const pending = getWorker(signal);
        const current = opening;
        const { child, output, done, lines } = await pending;
        signal.throwIfAborted();
        // A boot-owned worker outlives the turn. Drop it only if there are
        // unread chunk indexes that would corrupt the next request.
        const discard = () => {
          if (opening === current) opening = undefined;
          lines.close();
          if (child.exitCode === null && child.signalCode === null) child.kill();
        };
        signal.addEventListener('abort', discard, { once: true });
        try {
          if (!child.stdin.write(JSON.stringify([directory, voice]) + '\n')) await once(child.stdin, 'drain', { signal });
          for (const [index, text] of chunks.entries()) {
            const line = await output.next();
            if (line.done || line.value !== String(index)) throw new Error('Kokoro did not finish the reply.');
            if (index === chunks.length - 1) signal.removeEventListener('abort', discard);
            signal.throwIfAborted();
            await play(join(directory, `${index}.wav`), text);
          }
        } catch (error) {
          if (!signal.aborted || child.killed) {
            discard();
            await done;
          }
          throw error;
        } finally {
          signal.removeEventListener('abort', discard);
        }
      } finally {
        await rm(directory, { recursive: true, force: true });
      }
    },
  };
}
