import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const AUDIO_SDKS = ['ambient', 'synth', 'studio', 'instrument', 'kitten'];

export function prepareAudioSdks(kit) {
  const metadata = JSON.parse(execFileSync('cargo', ['metadata', '--locked', '--format-version', '1'], {
    cwd: root, encoding: 'utf8', maxBuffer: 8 * 1024 * 1024,
  }));
  const studio = metadata.packages.find(pkg => pkg.name === 'studio-dsp');
  if (!studio) throw new Error('Missing locked Studio renderer.');
  const library = join(dirname(studio.manifest_path), 'lawpacks');
  const pointer = join(kit, 'desk-audio.current');
  if (existsSync(pointer) && !/^desk-audio-[a-zA-Z0-9]{6}$/u.test(readFileSync(pointer, 'utf8'))) {
    throw new Error('Unrecognized audio installation pointer.');
  }
  // Publish only after the whole generation builds. Old kits and in-flight readers stay valid.
  const generation = mkdtempSync(join(kit, 'desk-audio-'));
  try {
    for (const name of AUDIO_SDKS) {
      const source = join(['studio', 'kitten'].includes(name) ? join(root, 'sdk') : library, name);
      const stage = join(generation, name);
      mkdirSync(stage);
      cpSync(join(source, 'lawpack.json'), join(stage, 'lawpack.json'));
      cpSync(join(source, 'application.json'), join(stage, 'application.json'));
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
    }
    const pending = join(generation, 'install');
    writeFileSync(pending, basename(generation), { flag: 'wx' });
    renameSync(pending, pointer);
  } catch (error) {
    rmSync(generation, { recursive: true, force: true });
    throw error;
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.length !== 3) {
    throw new Error('Usage: node scripts/prepare-audio-sdks.mjs KIT');
  }
  prepareAudioSdks(resolve(process.argv[2]));
}
