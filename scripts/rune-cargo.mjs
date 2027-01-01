import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { resolve, sep } from 'node:path';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const rune = resolve(root, 'target/rune') + sep;
export const runeTarget = resolve(root, process.env.CARGO_TARGET_DIR || 'target/rune-window');

// Cargo repeats diagnostics even for fresh path dependencies. Classify by
// manifest so a Desk warning pointing into a Rune macro stays visible.
export async function reportCargo(input, stdout, stderr) {
  let finished = false;
  for await (const line of createInterface({ input, crlfDelay: Infinity })) {
    // Test and application output follows Cargo's build-finished record.
    if (finished || !line.startsWith('{')) {
      stdout.write(line + '\n');
      continue;
    }
    let record;
    try { record = JSON.parse(line); } catch { stdout.write(line + '\n'); continue; }
    if (record.reason === 'build-finished') {
      finished = true;
    } else if (record.reason === 'compiler-message') {
      const message = record.message;
      if (message.level === 'warning' && record.manifest_path?.startsWith(rune)) continue;
      stderr.write(message.rendered ?? message.message + '\n');
    } else if (record.reason !== 'compiler-artifact' && record.reason !== 'build-script-executed') {
      stdout.write(line + '\n');
    }
  }
}

export async function runeCargo(command, args, verbose = false) {
  const child = spawn('cargo', [
    command, '--locked', '--manifest-path', 'experiments/rune-block/Cargo.toml',
    '--target-dir', runeTarget, ...(verbose ? [] : ['--quiet', '--message-format=json']), ...args,
  ], { cwd: root, stdio: ['inherit', verbose ? 'inherit' : 'pipe', 'inherit'] });
  const [[code]] = await Promise.all([
    once(child, 'close'),
    child.stdout && reportCargo(child.stdout, process.stdout, process.stderr),
  ]);
  return code ?? 1;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [command, ...args] = process.argv.slice(2);
  process.exitCode = await runeCargo(command, args);
}
