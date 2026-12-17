import assert from 'node:assert/strict';
import test from 'node:test';
import { cloneContextWithResolvedTheme, createResolved } from '@flyingrobots/bijou';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { parseKey } from '@flyingrobots/bijou-tui';
import { DESK_CHARCOAL } from '../dist/ui/desk-theme.js';
import { openDebugPalette, updateDebugPalette } from '../dist/ui/debug-palette.js';
import { drawThemePlayground, scrollThemePlayground, themeSwatches } from '../dist/ui/theme-playground.js';

test('filters the debug palette and selects Theme Playground', () => {
  let palette = openDebugPalette(24);
  for (const key of 'theme') {
    ({ palette } = updateDebugPalette(palette, parseKey(key)));
  }
  assert.equal(palette.filteredItems.length, 1);
  assert.deepEqual(updateDebugPalette(palette, parseKey('\r')), {
    palette: undefined, view: 'theme-playground',
  });
});

test('groups all paths sharing a theme color, including gradient stops', () => {
  const swatches = themeSwatches(DESK_CHARCOAL);
  const entry = swatches.find(({ hex }) => hex === DESK_CHARCOAL.semantic.primary.hex);
  assert.ok(entry.tokens.includes('surface.primary.fg'));
  assert.ok(entry.tokens.includes('semantic.primary.fg'));
  assert.ok(entry.tokens.includes('gradient.brand[1]'));
  assert.equal(new Set(swatches.map(({ hex }) => hex)).size, swatches.length);
});

test('renders swatches and scrolls through the token inventory', () => {
  const ctx = cloneContextWithResolvedTheme(initDefaultContext(), createResolved(DESK_CHARCOAL, false));
  const first = drawThemePlayground(ctx, 80, 24, 0);
  assert.equal(first.get(1, 3).bg, DESK_CHARCOAL.surface.primary.hex);
  const endOffset = scrollThemePlayground(ctx, 80, 24, Number.POSITIVE_INFINITY);
  assert.ok(endOffset > 0);
  const last = drawThemePlayground(ctx, 80, 24, endOffset);
  assert.notDeepEqual(first.getRow(2), last.getRow(2));
});
