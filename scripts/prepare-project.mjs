import { execFileSync } from 'node:child_process';
import { cpSync, mkdtempSync, renameSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export function prepareProject(kit) {
  const sdk = join(kit, 'sdk');
  const stage = mkdtempSync(join(kit, '.project-'));
  try {
    cpSync(join(sdk, 'vendor'), join(stage, 'vendor'), { recursive: true });
    cpSync(join(kit, 'provider'), join(stage, 'provider'), { recursive: true });
    cpSync(join(sdk, 'desk.application.json'), join(stage, 'desk.application.json'));
    cpSync(new URL('../sdk/project.ambyte', import.meta.url), join(stage, 'Tool.edict'));
    const build = { schema: 'edict.compiler.settings/v1', type: 'compilerSettings', operation: 'build', application: 'desk.application.json' };
    execFileSync(join(kit, 'amblicit'), [], { cwd: stage, input: JSON.stringify(build) + '\n', timeout: 120_000 });
    renameSync(join(stage, 'application-output'), join(sdk, 'project'));
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.length !== 3) throw new Error('Usage: node scripts/prepare-project.mjs KIT');
  prepareProject(resolve(process.argv[2]));
}
