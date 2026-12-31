import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import { z } from 'zod';
import type { Dictation, DictationEvent, Recognizer } from './dictation.js';

const response = z.union([
  z.object({ phase: z.literal('listening'), level: z.number().min(0).max(1) }),
  z.object({ phase: z.literal('transcribing') }),
  z.object({ text: z.string().max(16000) }),
  z.object({ error: z.string().max(256) }),
]);

const executable = fileURLToPath(new URL('../rust/listen/target/release/desk-listen', import.meta.url));

function launch(name: Recognizer) {
  const model = name === 'Parakeet' ? 'parakeet' : 'ggml-base.en.bin';
  const path = fileURLToPath(new URL('../target/dictation/' + model, import.meta.url));
  return spawn(executable, [path], { stdio: ['pipe', 'pipe', 'ignore'] });
}

export function openDictation(): Dictation {
  let worker: ReturnType<typeof launch> | undefined;
  let loaded: Recognizer | undefined;
  let listener: ((event: DictationEvent) => void) | undefined;
  let deadline: NodeJS.Timeout | undefined;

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

  function startWorker(name: Recognizer) {
    const child = launch(name);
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
      let event: DictationEvent;
      try {
        event = response.parse(JSON.parse(line));
      } catch {
        fail('Invalid response from desk-listen.');
        return;
      }
      const receive = listener;
      if ('error' in event) return fail(event.error);
      if ('text' in event) {
        listener = undefined;
        clearTimeout(deadline);
        deadline = setTimeout(cancel, 180_000).unref();
      }
      receive(event);
    });
  }

  return {
    start(name, receive) {
      if (listener || loaded !== name) cancel();
      clearTimeout(deadline);
      if (!worker) startWorker(name);
      listener = receive;
      deadline = setTimeout(() => fail('Dictation timed out.'), 75_000).unref();
      worker?.stdin.write('r');
    },
    finish() { if (listener) worker?.stdin.write('s'); },
    cancel,
  };
}
