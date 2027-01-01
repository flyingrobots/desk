import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import { z } from 'zod';
import type { Dictation, DictationEvent, Recognizer } from './dictation.js';

const response = z.union([
  z.object({ ready: z.literal(true) }),
  z.object({ phase: z.literal('listening'), level: z.number().min(0).max(1) }),
  z.object({ phase: z.literal('transcribing') }),
  z.object({ text: z.string().max(16000), paused: z.boolean().default(false) }),
  z.object({ error: z.string().max(256) }),
]);

const executable = fileURLToPath(new URL('../rust/listen/target/release/desk-listen', import.meta.url));

function launch(name: Recognizer, hints: string) {
  const model = name === 'Parakeet' ? 'parakeet' : 'ggml-base.en.bin';
  const path = fileURLToPath(new URL('../target/dictation/' + model, import.meta.url));
  return spawn(executable, [path], {
    stdio: ['pipe', 'pipe', 'ignore'], env: { ...process.env, DESK_LISTEN_NAMES: hints },
  });
}

export function openDictation(spawnListener = launch): Dictation {
  let worker: ReturnType<typeof launch> | undefined;
  let loaded: Recognizer | undefined;
  let vocabulary = '';
  let listener: ((event: DictationEvent) => void) | undefined;
  let deadline: NodeJS.Timeout | undefined;
  let opening = false;
  let autoSend = false;

  function limit(ms: number, error: string) {
    clearTimeout(deadline);
    deadline = setTimeout(() => fail(error), ms).unref();
  }

  function cancel() {
    clearTimeout(deadline);
    listener = undefined;
    const old = worker;
    worker = undefined;
    old?.kill();
  }

  function fail(error: string) {
    const receive = listener;
    cancel();
    receive?.({ error });
  }

  function startWorker(name: Recognizer, hints: string) {
    const child = spawnListener(name, hints);
    vocabulary = hints;
    worker = child;
    loaded = name;
    const lost = () => {
      if (worker === child) fail('Listener unavailable. Check the desk-listen build and microphone access.');
    };
    child.on('error', lost);
    child.on('close', lost);
    child.stdin.on('error', lost);
    createInterface({ input: child.stdout }).on('line', line => {
      if (worker !== child || !listener) return;
      let event: z.infer<typeof response>;
      try {
        event = response.parse(JSON.parse(line));
      } catch {
        fail('Invalid response from desk-listen.');
        return;
      }
      const receive = listener;
      if ('error' in event) return fail(event.error);
      if ('ready' in event) {
        opening = true;
        limit(10_000, 'Microphone startup timed out. Check terminal permission and Sound → Input on the Desk host.');
        child.stdin.write(autoSend ? 'a' : 'r');
        receive({ phase: 'opening' });
        return;
      }
      if (opening && 'phase' in event) {
        opening = false;
        limit(75_000, 'Dictation timed out.');
      }
      if ('text' in event) {
        listener = undefined;
        clearTimeout(deadline);
        deadline = setTimeout(cancel, 180_000).unref();
      }
      receive('text' in event ? { ...event, paused: autoSend && event.paused } : event);
    });
  }

  return {
    start(name, receive, automatic, names = []) {
      const hints = name === 'Whisper' ? names.slice(0, 16).join(', ').slice(0, 384) : '';
      autoSend = automatic;
      if (listener || loaded !== name || vocabulary !== hints) cancel();
      clearTimeout(deadline);
      if (!worker) startWorker(name, hints);
      listener = receive;
      limit(30_000, name + ' model loading timed out.');
      worker?.stdin.write('?');
    },
    finish() {
      autoSend = false;
      if (listener) worker?.stdin.write('s');
    },
    cancel,
  };
}
