import assert from 'node:assert/strict';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { lowerWorkspace } from '../dist/ui/bijou-workspace.js';
import { workspaceScene } from '../dist/ui/workspace.scene.js';

test('lowers the draft binding to the bottom text-entry block', () => {
  const ctx = initDefaultContext({ mode: 'interactive' });
  const screen = lowerWorkspace()(ctx, 20, 8, { draft: 'Hello' }, 0);
  const row = screen.getRow(6).map((cell) => cell.char).join('');
  assert.match(row, /^│Hello +│$/u);
  assert.ok(screen.get(1, 6).modifiers?.includes('inverse'));
  assert.equal(screen.getRow(0).map((cell) => cell.char).join('').trim(), '');
});

test('rejects a workspace scene without a draft binding', () => {
  assert.throws(() => lowerWorkspace({ ...workspaceScene, bindings: [] }), /requires a draft binding/);
});
