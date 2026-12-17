import assert from 'node:assert/strict';
import test from 'node:test';
import { cloneContextWithTheme } from '@flyingrobots/bijou';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { createWorkspaceSurface, lowerWorkspace } from '../dist/ui/bijou-workspace.js';
import { DESK_CHARCOAL, DESK_PORCELAIN } from '../dist/ui/desk-theme.js';
import { arrivingKnotDistance, defaultKnotAppearance, drawTorusKnot, knotGlowIntensity, KNOT_ARRIVAL_SECONDS } from '../dist/ui/torus-knot.js';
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
  assert.match(withEditor.getRow(22).map(({ char }) => char).join(''), /^:: Desk▏ +$/u);
});

test('the torus arrives from distance 50 and settles monotonically at its target', () => {
  assert.equal(defaultKnotAppearance.distance, 4.5);
  assert.equal(defaultKnotAppearance.meshColor, 'primary');
  assert.equal(defaultKnotAppearance.lightColor, 'neutral');
  const distance = (time) => arrivingKnotDistance(4.5, time);
  assert.equal(distance(0), 50);
  assert.ok(50 - distance(0.02) < distance(0.02) - distance(0.04));
  let previous = 50;
  for (let frame = 1; frame <= 120; frame++) {
    const current = distance(frame / 60);
    assert.ok(current <= previous && current >= 4.5);
    previous = current;
  }
  assert.equal(distance(KNOT_ARRIVAL_SECONDS), 4.5);
});

test('the torus glow breathes and can change tint independently of its mesh', () => {
  assert.ok(knotGlowIntensity(1.2) > knotGlowIntensity(0));
  assert.ok(knotGlowIntensity(3.6) < knotGlowIntensity(0));
  assert.ok(Math.abs(knotGlowIntensity(4.8) - knotGlowIntensity(0)) < 1e-12);
  const ctx = cloneContextWithTheme(initDefaultContext(), DESK_CHARCOAL);
  const first = createWorkspaceSurface(ctx, 80, 24);
  const second = createWorkspaceSurface(ctx, 80, 24);
  drawTorusKnot(ctx, first, 1.2);
  drawTorusKnot(ctx, second, 1.2, { ...defaultKnotAppearance, glowColor: 'success' });
  const warm = readCells(first);
  const green = readCells(second);
  assert.deepEqual(warm.map(({ char }) => char), green.map(({ char }) => char));
  assert.notDeepEqual(warm.map(({ fg }) => fg), green.map(({ fg }) => fg));
});
