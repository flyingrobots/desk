import assert from 'node:assert/strict';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { routePrompt } from '../dist/agents.js';
import { ECHO_CONTEXT_BUDGET_BYTES, loadEchoContext } from '../dist/echo-context.js';
import { promptWithContext } from '../dist/node-chat.js';

test('Golden: agent prompt assembly includes Echo role, Ambyte execution, receipts/ticks, and runtime boundaries', () => {
  for (const agent of ['codex', 'agy']) {
    const assembled = promptWithContext('Check the draft.', [], agent, false, true);
    assert.match(assembled, /\bEcho\b/u);
    assert.match(assembled, /\bAmbyte\b/u);
    assert.match(assembled, /receipts|ticks/iu);
    assert.match(assembled, /lawpack/iu);
    assert.match(assembled, /determinis/iu);
    assert.match(assembled, /footprint|budget/iu);
    assert.match(assembled, /host/iu);
  }
});

test('Golden: non-persona agent prompt with history includes Echo context and preserves JSON payload', () => {
  const history = [{ turn: '1', role: 'user', agent: 'custom', text: 'earlier' }];
  const assembled = promptWithContext('follow up', history, 'custom', false, false);
  assert.match(assembled, /\bEcho\b/u);
  const parts = assembled.split('\n\n');
  assert.ok(parts.length >= 2);
  const payload = JSON.parse(parts.at(-1));
  assert.equal(payload.current.text, 'follow up');
  assert.equal(payload.history.length, 1);
});

test('Golden: non-persona agent first turn with empty history includes Echo context and boundaries', () => {
  const assembled = promptWithContext('Check the draft.', [], 'custom', false, true);
  assert.match(assembled, /\bEcho\b/u);
  assert.match(assembled, /\bAmbyte\b/u);
  assert.match(assembled, /receipts|ticks/iu);
  assert.match(assembled, /lawpack/iu);
  assert.match(assembled, /determinis/iu);
  assert.match(assembled, /footprint|budget/iu);
  assert.match(assembled, /host/iu);
  const parts = assembled.split('\n\n');
  assert.ok(parts.length >= 2);
  const payload = JSON.parse(parts.at(-1));
  assert.equal(payload.current.text, 'Check the draft.');
  assert.deepEqual(payload.history, []);
});

test('Edges: Echo context stays within context budget and preserves /tool and unaddressed chat routing', () => {
  const echoContext = loadEchoContext();
  assert.ok(Buffer.byteLength(echoContext, 'utf8') > 0);
  assert.ok(
    Buffer.byteLength(echoContext, 'utf8') <= ECHO_CONTEXT_BUDGET_BYTES,
    `Echo context (${Buffer.byteLength(echoContext, 'utf8')} bytes) exceeds budget (${ECHO_CONTEXT_BUDGET_BYTES} bytes)`,
  );

  const toolAssembled = promptWithContext('/tool inspect', [], 'codex', false, true);
  const payload = JSON.parse(toolAssembled.split('\n\n').at(-1));
  assert.equal(payload.current.text, '/tool inspect');

  assert.deepEqual(routePrompt('/tool inspect', undefined), { id: undefined, prompt: '/tool inspect' });
  assert.deepEqual(routePrompt('hello world', undefined), { id: undefined, prompt: 'hello world' });
});

test('Known failure modes: missing or malformed Echo skill template fails loudly', async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-echo-ctx-'));
  t.after(async () => {
    await rm(root, { recursive: true, force: true });
  });

  const missingPath = join(root, 'missing-SKILL.md');
  assert.throws(() => loadEchoContext(missingPath), /Echo context template/iu);

  const emptyPath = join(root, 'empty-SKILL.md');
  await writeFile(emptyPath, '   \n', 'utf8');
  assert.throws(() => loadEchoContext(emptyPath), /empty|malformed/iu);

  const unclosedFrontmatterPath = join(root, 'unclosed-SKILL.md');
  await writeFile(unclosedFrontmatterPath, '---\nname: desk-echo\nEcho Ambyte lawpack', 'utf8');
  assert.throws(() => loadEchoContext(unclosedFrontmatterPath), /frontmatter|malformed/iu);

  const incompletePath = join(root, 'incomplete-SKILL.md');
  await writeFile(incompletePath, 'This is unrelated text without runtime boundaries.', 'utf8');
  assert.throws(() => loadEchoContext(incompletePath), /Echo|boundary|malformed/iu);

  const oversizedPath = join(root, 'oversized-SKILL.md');
  const filler = 'x'.repeat(ECHO_CONTEXT_BUDGET_BYTES + 100);
  await writeFile(oversizedPath, `Echo Ambyte lawpack footprint budget host receipts ticks ${filler}`, 'utf8');
  assert.throws(() => loadEchoContext(oversizedPath), /budget/iu);
});
