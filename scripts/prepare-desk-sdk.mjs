import { buildRuntime } from './echo-runtime.mjs';
import { prepareProject } from './prepare-project.mjs';
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdtempSync, readFileSync, renameSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));

// Publish beside the original evaluator. Existing releases pin that binary.
export function prepareDeskSdk(kit) {
  const destination = join(kit, 'sdk');
  if (existsSync(destination)) throw new Error('This kit already contains a Desk SDK.');
  const stage = mkdtempSync(join(kit, '.sdk-'));
  try {
    for (const file of ['desk.lawpack.json', 'desk.application.json']) {
      cpSync(join(root, 'sdk', file), join(stage, file));
    }
    const settings = { schema: 'edict.compiler.settings/v1', type: 'compilerSettings', operation: 'build', lawpack: 'desk.lawpack.json' };
    execFileSync(join(kit, 'amblicit'), [], {
      cwd: stage, input: JSON.stringify(settings) + '\n', timeout: 120_000, maxBuffer: 128 * 1024,
    });
    const pin = readFileSync(join(stage, 'vendor/desk/manifest.sha256'), 'utf8').trim();
    if (!/^sha256:[0-9a-f]{64}$/.test(pin)) throw new Error('Invalid Desk SDK manifest identity.');
    buildRuntime(stage, 'desk-pure-tool', { DESK_SDK_PIN: pin.slice(7) });
    renameSync(stage, destination);
    prepareProject(kit);
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (![3, 4].includes(process.argv.length)) throw new Error('Usage: node scripts/prepare-desk-sdk.mjs KIT');
  prepareDeskSdk(resolve(process.argv[2]));
}
