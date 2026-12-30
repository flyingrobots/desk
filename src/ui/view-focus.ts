export type FocusView = 'main' | 'chat' | 'history' | 'settings' | 'palette' | 'studio' | 'jim';

export interface ViewFocus {
  readonly stack: readonly FocusView[];
  readonly active: FocusView;
}

export const initialViewFocus: ViewFocus = { stack: ['main'], active: 'main' };

export function focusView(focus: ViewFocus, view: FocusView): ViewFocus {
  if (focus.active === view) return focus;
  return { stack: focus.stack.includes(view) ? focus.stack : [...focus.stack, view], active: view };
}

export function dismissView(focus: ViewFocus, view: Exclude<FocusView, 'main'>): ViewFocus {
  const index = focus.stack.indexOf(view);
  if (index === -1) return focus;
  const active = focus.active === view ? focus.stack[index - 1] ?? 'main' : focus.active;
  return { stack: focus.stack.filter((item) => item !== view), active };
}

export function cycleView(focus: ViewFocus, reverse: boolean): ViewFocus {
  const { stack, active } = focus;
  const index = stack.indexOf(active);
  const next = stack[(index + (reverse ? 1 : -1) + stack.length) % stack.length];
  return next === undefined ? focus : focusView(focus, next);
}
