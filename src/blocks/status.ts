import { stringToSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';
import { renderNotificationStack, type NotificationState } from '@flyingrobots/bijou-tui';
import { button, component, key, label } from './view.js';

export const fpsMeter = component('FrameRate', 'diagnostic', 'Report the current frame rate.',
  (m, ctx: BijouContext, screen: Surface, fps: number) => {
    const text = 'FPS ' + fps;
    const width = Math.min(text.length, screen.width);
    const meter = stringToSurface(text, width, 1);
    const token = ctx.surface('primary');
    meter.fill({ char: ' ', fg: token.hex, bg: token.bg }, 0, 0, width, 1, { fg: true, bg: true });
    screen.blit(meter, screen.width - width, 0);
    m.describe({ role: 'text', box: [screen.width - width, 0, width, 1], label: text, tone: 'muted' });
  });

function banner(name: string) {
  return component(name, 'inline', 'Show the current input status in the workspace.',
    (m, screen: Surface, text: string) => {
      screen.blit(stringToSurface(text, Math.min(screen.width, text.length), 1), 0, 0);
      if (!m.node) return;
      m.describe({ role: 'card', box: [0, 0, Math.min(screen.width, text.length + 16), 1.8] });
      label(m, [1, 0, text.length + 1, 1.8], text, 'accent');
      if (name === 'SendMode') button(m, [text.length + 2, 0, 12, 1.8], 'Toggle', 'entry.auto', key('t', true));
    });
}
export const microphone = banner('Microphone');
export const sendMode = banner('SendMode');

export const notifications = component('NotificationStack', 'overlay', 'Display the current Desk notifications.',
  (m, ctx: BijouContext, screen: Surface, state: NotificationState<unknown>) => {
    const overlays = renderNotificationStack(state, { screenWidth: screen.width, screenHeight: screen.height, ctx, margin: 1 });
    overlays.forEach((overlay, i) => {
      if (!overlay.surface) return;
      screen.blit(overlay.surface, overlay.col, overlay.row);
      const item = state.items[i];
      if (!m.node || !item) return;
      const card = m.child('Notification');
      const width = overlay.surface.width;
      card.describe({ role: 'card', box: [overlay.col, overlay.row, width, overlay.surface.height] });
      label(card, [1, 0, width - 2, 1.5], item.title, item.tone === 'ERROR' ? 'error' : 'accent', true);
      label(card, [1, 1.5, width - 2, overlay.surface.height - 1.5], item.message);
    });
  });
