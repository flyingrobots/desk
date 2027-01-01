import { constants, copyFileSync, existsSync, renameSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { runeCargo, runeTarget } from './rune-cargo.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));
const binary = join(root, 'target/desk-rune');
const firstLaunch = process.argv.includes('--if-missing');

async function buildWindow() {
  if (!existsSync(join(root, 'target/rune/crates/rune/Cargo.toml'))) {
    throw new Error('Missing Rune sources. Follow experiments/rune-block/README.md or run npm run tui.');
  }
  const code = await runeCargo('build', ['--bin', 'desk-rune'], process.argv.includes('--verbose'));
  if (code !== 0) {
    process.exitCode = code;
    return;
  }

  // A running window can finish with its existing executable.
  const next = binary + '.' + process.pid;
  copyFileSync(join(runeTarget, 'debug/desk-rune'), next, constants.COPYFILE_EXCL);
  renameSync(next, binary);
}

if (!firstLaunch || !existsSync(binary)) await buildWindow();
