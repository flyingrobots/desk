import { clipToWidth, stringToSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';
import { drawerVisibleWidth } from './drawer-motion.js';

export function chatDrawerSize(rows: number, progress: number) {
  const height = rows >= 9 ? Math.min(rows - 2, Math.max(8, Math.floor(rows * 0.58))) : 0;
  const visible = drawerVisibleWidth(height, progress);
  const composer = Math.min(5, Math.max(0, height - 3));
  return { height, visible, composer, list: height - composer, top: rows - 1 - visible };
}

export function paintChatControl(
  ctx: BijouContext, screen: Surface, open: boolean, current: string | undefined,
  next: string | undefined, queued: number, activity?: string, floorLabel?: string, raisedHands?: readonly string[],
): void {
  if (screen.width === 0 || screen.height === 0) return;
  const mode = floorLabel ? `  F4 ${floorLabel}` : '';
  const hands = raisedHands && raisedHands.length > 0 ? `  ✋ ${raisedHands.join(', ')}` : '';
  const order = next === undefined ? '' : current === undefined ? `  Next ${next}` : `  ${current} → ${next}`;
  const count = queued === 0 ? '' : `  ${queued} ${queued === 1 ? 'message' : 'messages'} queued`;
  const stop = current !== undefined || next !== undefined || queued > 0 || (raisedHands?.length ?? 0) > 0 ? '  Ctrl+X Stop' : '';
  const label = `${open ? '▾' : '▴'} Chat${mode}  F6 Tools  F8 Studio  F9 Files${hands}${order}${count}${stop}${activity ? '  ' + activity : ''}`;
  const token = ctx.surface('secondary');
  const row = stringToSurface(clipToWidth(label, screen.width), screen.width, 1);
  row.fill({ char: ' ', fg: token.hex, bg: token.bg }, 0, 0, screen.width, 1, { fg: true, bg: true });
  screen.blit(row, 0, screen.height - 1);
}
