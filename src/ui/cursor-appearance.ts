export const cursorShapes = ['bar', 'box', 'underscore'] as const;
export const cursorEffects = ['alpha ease-in', 'alpha ease-out'] as const;

export interface CursorAppearance {
  readonly blinkRate: number;
  readonly shape: typeof cursorShapes[number];
  readonly effect: typeof cursorEffects[number];
}

export const defaultCursor: CursorAppearance = { blinkRate: 0, shape: 'bar', effect: 'alpha ease-out' };

export function cursorAlpha(cursor: CursorAppearance, seconds: number): number {
  if (cursor.blinkRate === 0) return 1;
  const phase = (seconds * (0.5 + 5.5 * cursor.blinkRate)) % 1;
  return cursor.effect === 'alpha ease-in' ? phase ** 2 : (1 - phase) ** 2;
}
