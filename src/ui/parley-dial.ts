import { clipToWidth, stringToSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';
import { component, type Rect } from '../blocks/view.js';
import type { Pose } from './kitten-portrait.js';

interface Seat { participant_id: string; display_name: string }

const inks = ['#39e1b0', '#ff9852', '#bd94ff', '#49baff'];

// Seat zero faces up. Angles increase clockwise in screen space.
export function dialSeat(x: number, y: number, count: number) {
  const radius = Math.hypot(x, y);
  if (!count || radius < 0.38 || radius > 0.84) return -1;
  const step = Math.PI * 2 / count;
  const angle = Math.atan2(x, -y);
  const nearest = Math.round(angle / step);
  if ((step / 2 - Math.abs(angle - nearest * step)) * radius < 0.026) return -1;
  return (nearest + count) % count;
}

export const parleyDial = component('ParleyDial', 'section', 'Inspect the last published speaker and try a seat.',
  (m, ctx: BijouContext, surface: Surface, box: Rect, seats: readonly Seat[], author: Seat | undefined,
    lease: string | undefined, poses: ReadonlyMap<string, Pose>) => {
    const [x, y, width, height] = box;
    const active = seats.findIndex(s => s.participant_id === author?.participant_id);
    const holder = seats.findIndex(s => s.participant_id === lease);
    const palette = seats.map((_, i) => inks[i % inks.length]!);
    const caption = author ? 'Last · ' + author.display_name.replace(/[\p{Cc}\p{Bidi_Control}]/gu, '�') : 'No messages';
    const touch = seats.map(s => {
      const t = poses.get(s.participant_id)?.progress ?? 1;
      return Math.max(0, 1 - t * 3);
    });
    m.child('Ring').describe({ role: 'dial', box, label: caption, palette, value: active, samples: [holder, author && active < 0 ? 1 : 0, ...touch] });
    const primary = ctx.surface('primary');
    for (let row = 0; row < height; row++) {
      for (let col = 0; col < width; col++) {
        const dx = (col + 0.5) * 2 / width - 1;
        const dy = (row + 0.5) * 2 / height - 1;
        const r = Math.hypot(dx, dy);
        const seat = dialSeat(dx, dy, seats.length);
        const lit = seat >= 0 && (seat === active || touch[seat]! > 0);
        if (r > 0.92) continue;
        const char = seat >= 0 ? lit ? '█' : seat === holder ? '▒' : '░'
          : r > 0.84 || (r > 0.26 && r < 0.35) ? '·' : ' ';
        surface.set(x + col, y + row, { char, fg: palette[seat] ?? '#8a8986' }, { char: true, fg: true });
      }
    }
    const center = Math.floor(height / 2);
    const human = author && active < 0;
    surface.set(x + height - 1, y + center, { char: human ? '●' : '○', fg: human ? '#fff1ce' : '#999999' },
      { char: true, fg: true });
    const title = clipToWidth(caption, width);
    const offset = x + Math.floor((width - title.length) / 2);
    const color = palette[active] ?? primary.hex;
    const line = stringToSurface(title, title.length, 1);
    line.fill({ char: ' ', fg: color, bg: primary.bg }, 0, 0, title.length, 1, { fg: true, bg: true });
    surface.blit(line, offset, y + height);
    m.child('Label').describe({ role: 'text', box: [offset, y + height, title.length, 1.1], label: title, color });
  });
