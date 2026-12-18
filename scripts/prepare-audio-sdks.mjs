import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const AUDIO_SDKS = ['ambient', 'synth', 'studio', 'instrument', 'kitten'];

export function prepareAudioSdks(kit) {
  for (const name of AUDIO_SDKS) {
    const destination = join(kit, name);
    if (existsSync(destination)) rmSync(destination, { recursive: true, force: true });
    const stage = mkdtempSync(join(kit, `.${name}-`));
    try {
      cpSync(join(root, 'sdk', name, 'lawpack.json'), join(stage, 'lawpack.json'));
      cpSync(join(root, 'sdk', name, 'application.json'), join(stage, 'application.json'));
      const build = {
        schema: 'edict.compiler.settings/v1',
        type: 'compilerSettings',
        operation: 'build',
        lawpack: 'lawpack.json',
      };
      execFileSync(join(kit, 'amblicit'), [], {
        cwd: stage,
        input: JSON.stringify(build) + '\n',
        timeout: 120_000,
        maxBuffer: 256 * 1024,
      });
      const pin = readFileSync(join(stage, 'vendor', name, 'manifest.sha256'), 'utf8').trim();
      if (!/^sha256:[0-9a-f]{64}$/.test(pin)) {
        throw new Error(`Invalid ${name} lawpack manifest identity.`);
      }
      mkdirSync(destination, { recursive: true });
      renameSync(join(stage, 'vendor'), join(destination, 'vendor'));
      cpSync(join(stage, 'application.json'), join(destination, 'application.json'));
    } finally {
      rmSync(stage, { recursive: true, force: true });
    }
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.length !== 3) {
    throw new Error('Usage: node scripts/prepare-audio-sdks.mjs KIT');
  }
  prepareAudioSdks(resolve(process.argv[2]));
}
