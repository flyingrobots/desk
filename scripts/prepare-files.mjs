import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdtempSync, readdirSync, renameSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));

export function prepareFiles(kit, deps) {
  if (existsSync(join(kit, 'files'))) throw new Error('This kit already contains std.files.');
  const stage = mkdtempSync(join(kit, '.files-'));
  const build = settings => execFileSync(join(kit, 'amblicit'), [], {
    cwd: stage, timeout: 120_000,
    input: JSON.stringify({ schema: 'edict.compiler.settings/v1', type: 'compilerSettings', operation: 'build', ...settings }) + '\n',
  });
  try {
    cpSync(join(kit, 'provider'), join(stage, 'provider'), { recursive: true });
    cpSync(join(root, 'sdk/files'), stage, { recursive: true });
    build({ lawpack: 'lawpack.json' });
    for (const operation of ['create', 'read', 'fork', 'replace']) {
      cpSync(join(stage, operation + '.ambyte'), join(stage, 'Tool.edict'));
      const result = build({ application: 'application.json' });
      const events = result.toString().trim().split('\n').map(line => JSON.parse(line));
      if (!events.some(e => e.type === 'status' && e.status === 'ok' && e.checked === 1)) throw new Error('File compilation failed.');
      renameSync(join(stage, 'application-output'), join(stage, operation));
    }
    linkFiles(stage, deps);
    const smoke = { actor: 'builder', project: 'check', invocation: 'build', basis: '', history: [],
      operations: [{ op: 'create', path: 'a', text: 'one' }, { op: 'read', path: 'a' },
        { op: 'replace', path: 'a', revision: 1, text: 'two' }, { op: 'fork', path: 'a', revision: 1, destination: 'b' }] };
    const rows = JSON.parse(execFileSync(join(stage, 'std-files'), [], { input: JSON.stringify(smoke), timeout: 8000 }));
    if (rows.map(row => row.text).join(',') !== 'one,one,two,one') throw new Error('Unexpected std.files readback.');
    rmSync(join(stage, 'provider'), { recursive: true });
    rmSync(join(stage, 'Tool.edict'));
    renameSync(stage, join(kit, 'files'));
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
}

export function linkFiles(stage, deps) {
  const libraries = readdirSync(deps);
  const args = ['--edition', '2024', '-L', 'dependency=' + deps];
  for (const crate of ['warp_core', 'echo_edict_canonical', 'hex', 'serde_json', 'blake3']) {
    const matches = libraries.filter(file => file.startsWith('lib' + crate + '-') && file.endsWith('.rlib'));
    if (matches.length !== 1) throw new Error('Expected one pinned ' + crate + ' library.');
    args.push('--extern', crate + '=' + join(deps, matches[0]));
  }
  execFileSync(process.env.DESK_RUSTC ?? 'rustc', [...args, join(root, 'rust/bin/std-files.rs'), '-o', join(stage, 'std-files')], {
    env: { ...process.env, STD_FILES: stage }, stdio: 'inherit', timeout: 120_000,
  });
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.length !== 4) throw new Error('Usage: node scripts/prepare-files.mjs KIT ECHO_RUST_DEPS');
  prepareFiles(resolve(process.argv[2]), resolve(process.argv[3]));
}
