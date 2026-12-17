import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdtempSync, readdirSync, renameSync, rmSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const echoCommit = 'd35b68a24e35fa89bec46b2b88e59d343d1e457e';
const fixture = 'crates/warp-core/tests/fixtures/edict-pure-utf8-helper/edict.lawpack.json';
const provider = 'schemas/edict-provider/package/v1';
const root = fileURLToPath(new URL('..', import.meta.url));
if (process.argv.length !== 6) {
  throw new Error('Usage: node scripts/prepare-pure-tools.mjs OUTPUT AMBYTE_COMPILER ECHO_CHECKOUT ECHO_RUST_DEPS');
}
const [output, compiler, echo, deps] = process.argv.slice(2).map((arg) => resolve(arg));
if (existsSync(output)) throw new Error('Choose a new output directory.');
const stage = mkdtempSync(join(dirname(output), '.desk-toolchain-'));
try {
  const archive = execFileSync('git', ['-C', echo, 'archive', echoCommit, fixture, provider], { maxBuffer: 16 * 1024 * 1024 });
  execFileSync('tar', ['-xf', '-', '-C', stage], { input: archive });
  renameSync(join(stage, provider), join(stage, 'provider'));
  renameSync(join(stage, fixture), join(stage, basename(fixture)));
  rmSync(join(stage, 'crates'), { recursive: true });
  rmSync(join(stage, 'schemas'), { recursive: true });
  cpSync(compiler, join(stage, 'amblicit'));
  cpSync(join(root, 'experiments/ambyte-echo/edict.application.json'), join(stage, 'edict.application.json'));
  const libraries = readdirSync(deps);
  const args = ['--edition', '2024', '-L', `dependency=${deps}`];
  for (const crate of ['warp_core', 'echo_edict_canonical', 'hex']) {
    const matches = libraries.filter((file) => file.startsWith(`lib${crate}-`) && file.endsWith('.rlib'));
    if (matches.length !== 1) throw new Error(`Expected exactly one ${crate} library in the pinned Echo build directory.`);
    args.push('--extern', `${crate}=${join(deps, matches[0])}`);
  }
  args.push(join(root, 'rust/bin/desk-pure-tool.rs'), '-o', join(stage, 'desk-pure-tool'));
  execFileSync(process.env['DESK_RUSTC'] ?? 'rustc', args, { stdio: 'inherit', timeout: 120_000 });
  const settings = { schema: 'edict.compiler.settings/v1', type: 'compilerSettings', operation: 'build', lawpack: basename(fixture) };
  execFileSync(join(stage, 'amblicit'), [], {
    cwd: stage, input: `${JSON.stringify(settings)}\n`, timeout: 120_000, maxBuffer: 128 * 1024,
  });
  renameSync(stage, output);
} finally {
  rmSync(stage, { recursive: true, force: true });
}
console.log(`Set DESK_PURE_TOOLCHAIN=${output} to enable local Ambyte tools in Desk.`);
