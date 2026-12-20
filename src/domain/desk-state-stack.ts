import type { DeskScreenState, DeskStateStack, StackMode } from '../generated/desk-application.js';

export function initialBootStack(): DeskStateStack {
  return { screens: [{ id: 'boot', screen: 'BOOT' }] };
}

export function activeScreen(stack: DeskStateStack): DeskScreenState | undefined {
  return stack.screens[stack.screens.length - 1];
}

export function placeScreen(
  stack: DeskStateStack,
  screen: DeskScreenState,
  mode: StackMode,
): DeskStateStack {
  switch (mode) {
    case 'STACK':
      return { screens: [...stack.screens, screen] };
    case 'REPLACE':
      if (stack.screens.length === 0) return { screens: [screen] };
      return { screens: [...stack.screens.slice(0, -1), screen] };
    default: {
      const exhaustive: never = mode;
      throw new Error(`Unknown stack mode: ${String(exhaustive)}`);
    }
  }
}
