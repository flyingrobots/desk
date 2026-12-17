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

async function openWorker(executable: string, signal: AbortSignal) {
  const entry = await readFile(executable, { encoding: 'utf8', signal });
  const shebang = /^#!([^\r\n]+python(?:[\d.]+)?)$/mu.exec(entry)?.[1];
  // uv uses a shell trampoline when the interpreter path contains spaces.
  const trampoline = /^'''exec' "([^"\r\n]+)" "\$0" "\$@"$/mu.exec(entry)?.[1];
  const python = shebang ?? trampoline;
  if (python === undefined) throw new Error('Unable to locate the Kokoro Python interpreter.');
  const child = spawn(python, ['-u', '-c', worker], { signal, stdio: ['pipe', 'pipe', 'ignore'] });
  const done = new Promise<void>((resolve) => {
    child.once('error', () => resolve());
    child.once('close', () => resolve());
  });
  child.stdin.on('error', () => {});
  const lines = createInterface({ input: child.stdout, crlfDelay: Infinity });
  return { child, done, lines, output: lines[Symbol.asyncIterator]() };
}

export function createKokoroSession(executable: string) {
  let opening: ReturnType<typeof openWorker> | undefined;

  async function getWorker(signal: AbortSignal) {
    opening ??= openWorker(executable, signal);
    const pending = opening;
    try {
      const session = await pending;
      void session.done.then(() => { if (opening === pending) opening = undefined; });
      return session;
    } catch (error) {
      if (opening === pending) opening = undefined;
      throw error;
    }
  }

  return {
    async warm(signal: AbortSignal): Promise<void> {
      await getWorker(signal);
    },
    async speak(
      voice: string, chunks: readonly string[], signal: AbortSignal,
      play: (file: string, text: string) => Promise<void>,
    ): Promise<void> {
      const directory = await mkdtemp(join(tmpdir(), 'desk-kokoro-'));
      try {
        await writeFile(join(directory, 'chunks.json'), JSON.stringify(chunks), { mode: 0o600, signal });
        const { child, output, done, lines } = await getWorker(signal);
        try {
          signal.throwIfAborted();
          if (!child.stdin.write(JSON.stringify([directory, voice]) + '\n')) await once(child.stdin, 'drain', { signal });
          for (const [index, text] of chunks.entries()) {
            const line = await output.next();
            if (line.done || line.value !== String(index)) throw new Error('Kokoro did not finish the reply.');
            await play(join(directory, `${index}.wav`), text);
          }
        } catch (error) {
          lines.close();
          if (child.exitCode === null && child.signalCode === null) child.kill();
          await done;
          throw error;
        }
      } finally {
        await rm(directory, { recursive: true, force: true });
      }
    },
  };
}
