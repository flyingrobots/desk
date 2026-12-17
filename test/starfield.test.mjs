import assert from 'node:assert/strict';
import test from 'node:test';
import { cloneContextWithTheme } from '@flyingrobots/bijou';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { createWorkspaceSurface, lowerWorkspace } from '../dist/ui/bijou-workspace.js';
import { DESK_CHARCOAL, DESK_PORCELAIN } from '../dist/ui/desk-theme.js';
import { paintStarfield } from '../dist/ui/starfield.js';

function readCells(surface) {
  return Array.from({ length: surface.height }, (_, row) => surface.getRow(row)).flat();
}

test('stars move across the workspace and keep its theme background', () => {
  for (const theme of [DESK_CHARCOAL, DESK_PORCELAIN]) {
    const ctx = cloneContextWithTheme(initDefaultContext(), theme);
    const before = createWorkspaceSurface(ctx, 80, 24);
    const after = createWorkspaceSurface(ctx, 80, 24);
    paintStarfield(ctx, before, 0);
    paintStarfield(ctx, after, 2);
    const stars = readCells(after).filter(({ char }) => char !== ' ');
    assert.ok(stars.length > 0);
    assert.ok(stars.every(({ bg }) => bg === theme.surface.primary.bg));
    assert.notDeepEqual(readCells(before).map(({ char }) => char), readCells(after).map(({ char }) => char));
  }
});

test('the editor draws over the starfield on the same workspace surface', () => {
  const ctx = cloneContextWithTheme(initDefaultContext(), DESK_CHARCOAL);
  const screen = createWorkspaceSurface(ctx, 80, 24);
  paintStarfield(ctx, screen, 2);
  const top = screen.getRow(0);
  const withEditor = lowerWorkspace()(ctx, 80, 24, { draft: 'Desk' }, 4, screen);
  assert.deepEqual(withEditor.getRow(0), top);
  assert.match(withEditor.getRow(23).map(({ char }) => char).join(''), /^> Desk▏ +$/u);
});
