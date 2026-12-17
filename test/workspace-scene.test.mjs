import assert from 'node:assert/strict';
import test from 'node:test';
import { cloneContextWithTheme, themeContrastRatio } from '@flyingrobots/bijou';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { createWorkspaceSurface, lowerWorkspace } from '../dist/ui/bijou-workspace.js';
import { DESK_CHARCOAL, DESK_PORCELAIN } from '../dist/ui/desk-theme.js';
import { workspaceScene } from '../dist/ui/workspace.scene.js';

test('lowers the draft binding to the bottom text-entry block', () => {
  const ctx = initDefaultContext({ mode: 'interactive' });
  const screen = lowerWorkspace()(ctx, 20, 8, { draft: 'Hello' }, 5);
  const row = screen.getRow(6).map((cell) => cell.char).join('');
  assert.match(row, /^:: Hello▏ +$/u);
  assert.equal(screen.get(8, 6).char, '▏');
  for (const y of [5, 7]) {
    assert.ok(screen.getRow(y).every(({ char, bg }) => char === ' ' && bg === ctx.surface('secondary').bg));
  }
  assert.equal(screen.getRow(0).map((cell) => cell.char).join('').trim(), '');
});

test('rejects a workspace scene without a draft binding', () => {
  assert.throws(() => lowerWorkspace({ ...workspaceScene, bindings: [] }), /requires a draft binding/);
});

test('uses the active theme for the canvas, editor, and focused text', () => {
  const base = initDefaultContext();
  const render = lowerWorkspace();
  for (const theme of [DESK_CHARCOAL, DESK_PORCELAIN]) {
    const ctx = cloneContextWithTheme(base, theme);
    const screen = render(ctx, 20, 8, { draft: 'Hello' }, 5);
    assert.equal(createWorkspaceSurface(ctx, 20, 8).get(0, 0).bg, theme.surface.primary.bg);
    assert.equal(screen.get(0, 0).bg, theme.surface.primary.bg);
    assert.equal(screen.get(0, 6).fg, theme.semantic.accent.hex);
    assert.equal(screen.get(0, 6).bg, theme.surface.secondary.bg);
    assert.equal(screen.get(2, 6).fg, theme.surface.secondary.hex);
    assert.equal(screen.get(2, 6).bg, theme.surface.secondary.bg);
    assert.equal(screen.get(8, 6).char, '▏');
  }
});

test('Desk themes keep editor text, outlines, and settings accents legible', () => {
  for (const theme of [DESK_CHARCOAL, DESK_PORCELAIN]) {
    const { primary, secondary, overlay } = theme.surface;
    assert.ok(themeContrastRatio(secondary.hex, secondary.bg) >= 4.5);
    assert.ok(themeContrastRatio(theme.border.primary.hex, primary.bg) >= 3);
    assert.ok(themeContrastRatio(theme.border.primary.hex, secondary.bg) >= 3);
    assert.ok(themeContrastRatio(theme.semantic.accent.hex, overlay.bg) >= 4.5);
  }
});
