import assert from 'node:assert/strict';
import test from 'node:test';
import { cloneContextWithTheme } from '@flyingrobots/bijou';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { DESK_CHARCOAL, DESK_PORCELAIN } from '../dist/ui/desk-theme.js';
import { drawTitleScreen, paintContourField } from '../dist/ui/title-screen.js';
import { createWorkspaceSurface } from '../dist/ui/bijou-workspace.js';

function cells(surface) {
  return Array.from({ length: surface.height }, (_, row) => surface.getRow(row)).flat();
}

function text(surface) {
  return Array.from({ length: surface.height }, (_, row) => surface.getRow(row).map(({ char }) => char).join('')).join('\n');
}

test('the contour field paints filled bands that move over time', () => {
  for (const theme of [DESK_CHARCOAL, DESK_PORCELAIN]) {
    const ctx = cloneContextWithTheme(initDefaultContext(), theme);
    const before = createWorkspaceSurface(ctx, 64, 20);
    const after = createWorkspaceSurface(ctx, 64, 20);
    paintContourField(ctx, before, 0);
    paintContourField(ctx, after, 2.4);
    const backgrounds = new Set(cells(before).map(({ bg }) => bg));
    assert.ok(backgrounds.size >= 4, 'contour field uses several filled bands');
    assert.notDeepEqual(
      cells(before).map(({ char, fg, bg }) => `${char}:${fg}:${bg}`),
      cells(after).map(({ char, fg, bg }) => `${char}:${fg}:${bg}`),
    );
  }
});

test('the title screen shows Desk and a Press Enter cue over the contours', () => {
  const ctx = cloneContextWithTheme(initDefaultContext(), DESK_CHARCOAL);
  const screen = drawTitleScreen(ctx, 80, 24, { phase: 'title', elapsed: 0.8 });
  const rendered = text(screen);
  assert.match(rendered, /DESK/u);
  assert.match(rendered, /Press Enter/u);
  assert.doesNotMatch(rendered, /Booting/u);
  assert.ok(new Set(cells(screen).map(({ bg }) => bg)).size >= 4);
});

test('the boot screen keeps the contour field and names the boot phase', () => {
  const ctx = cloneContextWithTheme(initDefaultContext(), DESK_CHARCOAL);
  const screen = drawTitleScreen(ctx, 80, 24, { phase: 'boot', elapsed: 0.2 });
  const rendered = text(screen);
  assert.match(rendered, /DESK/u);
  assert.match(rendered, /Booting/u);
  assert.doesNotMatch(rendered, /Press Enter/u);
});
