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

function brailleCount(surface) {
  return cells(surface).filter(({ char }) => {
    const code = char.codePointAt(0) ?? 0;
    return code >= 0x2800 && code <= 0x28ff;
  }).length;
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

test('the contour field draws Braille isolines over the filled bands', () => {
  const ctx = cloneContextWithTheme(initDefaultContext(), DESK_CHARCOAL);
  const surface = createWorkspaceSurface(ctx, 80, 24);
  paintContourField(ctx, surface, 0.8);
  assert.ok(brailleCount(surface) >= 40, 'isolines use Braille dots rather than half-block bands');
  assert.equal(cells(surface).some(({ char }) => char === '▀'), false);
});

function wordmarkInk(ctx, screen, elapsed) {
  const field = createWorkspaceSurface(ctx, screen.width, screen.height);
  paintContourField(ctx, field, elapsed);
  const top = Math.max(0, Math.floor(screen.height / 2) - 8);
  const bottom = Math.min(screen.height, Math.floor(screen.height / 2) + 1);
  const left = Math.floor(screen.width / 4);
  const right = Math.ceil(screen.width * 3 / 4);
  let ink = 0;
  for (let y = top; y < bottom; y++) {
    for (let x = left; x < right; x++) {
      const cell = screen.get(x, y);
      const under = field.get(x, y);
      const code = cell.char.codePointAt(0) ?? 0;
      if (code < 0x2800 || code > 0x28ff || cell.char === '\u2800') continue;
      if (cell.char !== under.char || cell.fg !== under.fg || cell.bg !== under.bg) ink += 1;
    }
  }
  return ink;
}

test('the title screen shows a rasterized Desk wordmark and a Press Enter cue over the contours', () => {
  const ctx = cloneContextWithTheme(initDefaultContext(), DESK_CHARCOAL);
  const screen = drawTitleScreen(ctx, 80, 24, { phase: 'title', elapsed: 0.8 });
  const rendered = text(screen);
  assert.doesNotMatch(rendered, /____/u);
  assert.doesNotMatch(rendered, /\|  _ \\/u);
  assert.match(rendered, /Press Enter/u);
  assert.doesNotMatch(rendered, /Booting/u);
  assert.ok(new Set(cells(screen).map(({ bg }) => bg)).size >= 4);
  assert.ok(brailleCount(screen) >= 20, 'title screen keeps the Braille contour lines');
  assert.ok(wordmarkInk(ctx, screen, 0.8) >= 24, 'Desk wordmark is rasterized into Braille rather than ASCII art');
});

test('the boot screen keeps the contour field and names the boot phase', () => {
  const ctx = cloneContextWithTheme(initDefaultContext(), DESK_CHARCOAL);
  const screen = drawTitleScreen(ctx, 80, 24, { phase: 'boot', elapsed: 0.2 });
  const rendered = text(screen);
  assert.doesNotMatch(rendered, /____/u);
  assert.match(rendered, /Booting/u);
  assert.doesNotMatch(rendered, /Press Enter/u);
  assert.ok(wordmarkInk(ctx, screen, 0.2) >= 24, 'boot screen keeps the rasterized Desk wordmark');
});

test('title rotates four moving prints between contour visits, leaving boot alone', () => {
  const ctx = cloneContextWithTheme(initDefaultContext(), DESK_CHARCOAL);
  const frame = (elapsed, phase = 'title') => drawTitleScreen(ctx, 80, 24, { phase, elapsed });
  const signature = screen => cells(screen).map(c => c.bg).join('');
  const prints = [12, 24, 36, 48].map(t => {
    const screen = frame(t);
    assert.match(text(screen), /Press Enter/u);
    assert.match(text(screen), /▀/u);
    assert.notEqual(signature(screen) === signature(frame(t + 1)), true);
    assert.equal(signature(screen) === signature(frame(t + 60)), true);
    return signature(screen);
  });
  assert.equal(new Set(prints).size, 4);
  assert.doesNotMatch(text(frame(60)), /▀/u);
  assert.doesNotMatch(text(frame(28, 'boot')), /▀/u);
});
