import { execFileSync } from 'node:child_process';
import { copyFileSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const revisions = new Set();
for (const path of [
  'rust/bin/Cargo.lock',
  'experiments/echo-draft/Cargo.lock',
  'rust/project-warp/Cargo.lock',
  'rust/project-host/Cargo.lock',
  'rust/chat-kernel/Cargo.lock',
]) {
  const lock = readFileSync(join(root, path), 'utf8');
  const sources = lock.split('\n').filter(line => line.startsWith('source = "git+https://github.com/flyingrobots/echo.git?'));
  if (!sources.length) throw new Error('Missing Echo source in ' + path);
  for (const line of sources) {
    const match = /[?]rev=([a-f0-9]{40})#\1"$/u.exec(line);
    if (!match) throw new Error('Expected a commit-pinned Echo source in ' + path);
    revisions.add(match[1]);
  }
}
if (revisions.size !== 1) throw new Error('Desk draft and native Echo revisions disagree.');
export const [echoCommit] = revisions;

// Cargo tracks the SDK pin and the compiled file packages through env! and include_bytes!.
export function buildRuntime(stage, name, bindings) {
  const manifest = join(root, 'rust/bin/Cargo.toml');
  const output = execFileSync('cargo', [
    'build', '--locked', '--manifest-path', manifest, '--bin', name, '--message-format=json-render-diagnostics',
  ], { cwd: root, env: { ...process.env, ...bindings }, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 8 * 1024 * 1024 });
  const binary = output.trim().split('\n').map(line => JSON.parse(line))
    .find(event => event.reason === 'compiler-artifact' && event.target.name === name && event.executable);
  if (!binary) throw new Error('Cargo did not produce ' + name);
  copyFileSync(binary.executable, join(stage, name));
}
