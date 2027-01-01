import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = file => readFileSync(new URL('../' + file, import.meta.url), 'utf8');

test('the editor, native tools and provider archive use one Echo revision', async () => {
  const { echoCommit } = await import('../scripts/echo-runtime.mjs');
  assert.match(echoCommit, /^[0-9a-f]{40}$/u);
  for (const file of [
    'experiments/echo-draft/Cargo.lock',
    'rust/bin/Cargo.lock',
    'rust/project-warp/Cargo.lock',
    'rust/project-host/Cargo.lock',
    'rust/chat-kernel/Cargo.lock',
  ]) {
    const sources = read(file).split('\n').filter(line => line.startsWith('source = "git+https://github.com/flyingrobots/echo.git?'));
    assert.ok(sources.length > 0, file);
    for (const source of sources) assert.equal(source, 'source = "git+https://github.com/flyingrobots/echo.git?rev=' + echoCommit + '#' + echoCommit + '"', file);
  }
  const projectWarpSchema = read('rust/project-warp/src/schema.rs');
  assert.match(projectWarpSchema, new RegExp('pub const PINNED_ECHO_REVISION: &str = "' + echoCommit + '";'));
});
