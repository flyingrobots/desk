import { execFile } from 'node:child_process';
import { access } from 'node:fs/promises';
import { constants } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { setTimeout } from 'node:timers/promises';
import { promisify } from 'node:util';
import type { Speech } from './speech.js';

const execute = promisify(execFile);
const terminalStates = new Set(['Played', 'Skipped', 'Cancelled', 'Failed']);

async function speechCommand(): Promise<string> {
  const override = process.env['DESK_SPEECH_COMMAND'];
  if (override !== undefined) return override;
  const installed = join(homedir(), '.local/bin/ai-tts');
  return access(installed, constants.X_OK).then(() => installed, () => 'ai-tts');
}

export async function openSpeech(command?: string): Promise<Speech> {
  const executable = command ?? await speechCommand();
  async function request(args: string[], signal?: AbortSignal): Promise<unknown> {
    const { stdout } = await execute(executable, args, { signal, timeout: 15_000 });
    return JSON.parse(stdout);
  }

  const result = await request(['engines']).catch(() => undefined);
  const engines = isObject(result) && Array.isArray(result['engines'])
    ? result['engines'].flatMap((engine: unknown) =>
      isObject(engine) && engine['is_local'] === true && engine['state'] === 'ready' && typeof engine['name'] === 'string'
        ? [engine['name']] : [])
    : [];
  return {
    available: isObject(result) && result['ok'] === true,
    engines,
    async speak(source, text, engine, signal) {
      const receipt = await request(['say', '--source', source, '--engine', engine, '--format', 'markdown', '--', text], signal);
      if (!isObject(receipt) || typeof receipt['id'] !== 'string') throw new Error('Speech submission returned no receipt.');
      for (;;) {
        const status = await request(['get', receipt['id']], signal);
        const state = isObject(status) && isObject(status['item']) ? status['item']['state'] : undefined;
        if (typeof state !== 'string') throw new Error('Speech status is unavailable.');
        if (terminalStates.has(state)) {
          if (state === 'Failed') throw new Error('Speech playback failed.');
          return;
        }
        await setTimeout(500, undefined, { signal });
      }
    },
    async setup() {
      await request(['model-setup', 'kokoro']);
      const deadline = Date.now() + 600_000;
      while (Date.now() < deadline) {
        const catalog = await request(['engines']);
        const models = isObject(catalog) ? catalog['models'] : undefined;
        const kokoro: unknown = Array.isArray(models)
          ? models.find((model: unknown) => isObject(model) && model['name'] === 'kokoro')
          : undefined;
        if (!isObject(kokoro) || kokoro['state'] === 'failed' || kokoro['state'] === 'cancelled') break;
        if (kokoro['state'] === 'ready') return openSpeech(executable);
        await setTimeout(1000, undefined, { ref: false });
      }
      throw new Error('Kokoro setup incomplete.');
    },
  };
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}
