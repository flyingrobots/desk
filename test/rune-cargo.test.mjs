import { strict as assert } from 'node:assert';
import { Readable, PassThrough } from 'node:stream';
import { text } from 'node:stream/consumers';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { reportCargo } from '../scripts/rune-cargo.mjs';

test('a clean build with only Rune warnings stays quiet', async () => {
  const records = [
    {
      reason: 'compiler-message',
      manifest_path: fileURLToPath(new URL('../target/rune/crates/rune-host/Cargo.toml', import.meta.url)),
      message: { level: 'warning', rendered: 'hidden glob\n' },
    },
    { reason: 'build-finished', success: true },
  ];
  const stdout = new PassThrough();
  const stderr = new PassThrough();
  await reportCargo(Readable.from(records.map(record => JSON.stringify(record)).join('\n')), stdout, stderr);
  assert.equal(await text(stdout.end()), '');
  assert.equal(await text(stderr.end()), '');
});

test('only Rune compiler warnings are suppressed, even when tests print JSON', async () => {
  function diagnostic(path, level, rendered) {
    return JSON.stringify({
      reason: 'compiler-message',
      manifest_path: fileURLToPath(new URL(`../${path}/Cargo.toml`, import.meta.url)),
      message: { level, rendered: rendered + '\n' },
    });
  }
  const warning = diagnostic('target/rune/crates/rune-host', 'warning', 'hidden glob');
  const lines = [
    warning, warning,
    diagnostic('target/rune/crates/rune-host', 'error', 'Rune failed'),
    diagnostic('experiments/rune-block', 'warning', 'linker warning'),
    diagnostic('target/rune-window', 'warning', 'unrelated warning'),
    '{"reason":"compiler-artifact"}',
    '{"reason":"build-finished","success":true}',
    warning, 'test result: ok.',
  ];
  const stdout = new PassThrough();
  const stderr = new PassThrough();
  await reportCargo(Readable.from(lines.join('\n')), stdout, stderr);
  assert.equal(await text(stdout.end()), warning + '\ntest result: ok.\n');
  assert.equal(await text(stderr.end()), 'Rune failed\nlinker warning\nunrelated warning\n');
});
