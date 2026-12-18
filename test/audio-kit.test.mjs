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

test('all five installed bundles share a generation and survive a failed upgrade',
  { skip: !process.env.DESK_SDK_TEST }, async t => {
    const { symlinkSync, unlinkSync } = await import('node:fs');
    const kit = mkdtempSync(join(tmpdir(), 'desk-audio-'));
    t.after(() => rmSync(kit, { recursive: true, force: true }));
    const compiler = join(kit, 'amblicit');
    symlinkSync(join(process.env.DESK_SDK_TEST, 'amblicit'), compiler);
    prepareAudioSdks(kit);
    const current = () => readFileSync(join(kit, 'desk-audio.current'), 'utf8');
    const generation = current();
    unlinkSync(compiler);
    assert.throws(() => prepareAudioSdks(kit));
    assert.equal(current(), generation);
    for (const name of ['ambient', 'synth', 'instrument', 'studio', 'kitten']) {
      const dir = join(kit, generation, name);
      const { lawpack } = JSON.parse(readFileSync(join(dir, 'lawpack.json')));
      const namespace = ['studio', 'kitten'].includes(name) ? 'desk' : 'studio';
      assert.equal(lawpack.id, namespace + '.' + name);
      assert.match(readFileSync(join(dir, 'vendor', name, 'manifest.sha256'), 'utf8'), /^sha256:[0-9a-f]{64}\s*$/u);
    }
  });
