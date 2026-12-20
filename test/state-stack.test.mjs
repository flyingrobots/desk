import assert from 'node:assert/strict';
import test from 'node:test';
import { activeScreen, initialBootStack, placeScreen } from '../dist/domain/desk-state-stack.js';

test('the application state stack begins in boot', () => {
  const stack = initialBootStack();
  assert.deepEqual(stack.screens.map(({ screen }) => screen), ['BOOT']);
  assert.equal(activeScreen(stack)?.screen, 'BOOT');
});

test('placing the title screen stacks it above boot', () => {
  const stack = placeScreen(initialBootStack(), { id: 'title', screen: 'TITLE' }, 'STACK');
  assert.deepEqual(stack.screens.map(({ screen }) => screen), ['BOOT', 'TITLE']);
  assert.equal(activeScreen(stack)?.screen, 'TITLE');
});

test('placing cosmos replaces the title screen and leaves boot underneath', () => {
  const titled = placeScreen(initialBootStack(), { id: 'title', screen: 'TITLE' }, 'STACK');
  const stack = placeScreen(titled, { id: 'cosmos', screen: 'COSMOS' }, 'REPLACE');
  assert.deepEqual(stack.screens.map(({ screen }) => screen), ['BOOT', 'COSMOS']);
  assert.equal(activeScreen(stack)?.screen, 'COSMOS');
});
