import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { prepareAudioSdks } from '../scripts/prepare-audio-sdks.mjs';

test('a failed audio SDK preparation preserves existing kit data', t => {
  const kit = mkdtempSync(join(tmpdir(), 'desk-upgrade-'));
  t.after(() => rmSync(kit, { recursive: true, force: true }));
  mkdirSync(join(kit, 'ambient'));
  const original = join(kit, 'ambient', 'keep');
  writeFileSync(original, 'original');
  assert.throws(() => prepareAudioSdks(kit));
  assert.equal(readFileSync(original, 'utf8'), 'original');
});
