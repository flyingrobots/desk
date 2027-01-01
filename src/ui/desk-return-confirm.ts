import { stringToSurface, type BijouContext } from '@flyingrobots/bijou';
import { modal, type Overlay } from '@flyingrobots/bijou-tui';

export function renderDeskReturnOverlay(
  screenWidth: number,
  screenHeight: number,
  ctx: BijouContext,
): Overlay {
  const modalWidth = Math.min(48, Math.max(8, screenWidth - 4));
  const bodyWidth = Math.max(0, modalWidth - 4);
  return modal({
    title: 'Return to title screen?',
    body: stringToSurface('Leave cosmos and show the title screen?', bodyWidth, 1),
    hint: 'Y Return • N Stay',
    borderToken: ctx.border('primary'),
    bgToken: ctx.surface('elevated'),
    ctx,
    width: modalWidth,
    screenWidth,
    screenHeight,
  });
}
