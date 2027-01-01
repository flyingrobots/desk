import { clipToWidth, stringToSurface, wrapToWidth, type BijouContext } from '@flyingrobots/bijou';
import { button, component, key, label, type Tone } from '../blocks/view.js';
import { parleyDial } from './parley-dial.js';
import { kittenPortrait, portraitColor, type Pose } from './kitten-portrait.js';
import { createWorkspaceSurface } from './bijou-workspace.js';

/** Public fields of QUERY_CHAT_ROOM. Only pass an authorized observation. */
interface RoomCut {
  cut_id: string;
  cut_index: number;
  tip_cut_index: number;
  title: string;
  state_root_hex: string;
  participants: readonly { participant_id: string; display_name: string; role: string }[];
  transcript: { messages: readonly { message_id: string; author_id: string; text: string; is_agent: boolean }[] };
  floor: {
    phase: string;
    active_lease: { holder_agent_id: string } | null;
    active_round: { slots: readonly { agent_id: string; state: { status: string } }[] } | null;
  };
}

function clean(value: string) {
  return value.replace(/[\p{Cc}\p{Bidi_Control}]/gu, '�');
}

function floorLine({ phase, active_lease, active_round }: RoomCut['floor']) {
  if (active_lease) return active_lease.holder_agent_id + ' has the floor · ' + phase;
  if (!active_round) return 'Floor · ' + phase;
  return active_round.slots.map(({ agent_id, state }) =>
    agent_id + ' ' + (state.status === 'pass' ? 'passed' : state.status === 'score' ? 'bid' : state.status)
  ).join('   ·   ');
}

export const chatThread = component('ChatThread', 'workspace', 'Read an ordered Echo room cut and inspect the floor.',
  (mount, ctx: BijouContext, room: RoomCut, columns: number, rows: number, poses: ReadonlyMap<string, Pose> = new Map()) => {
    const surface = createWorkspaceSurface(ctx, columns, rows);
    const width = Math.min(84, columns - 6);
    const x = Math.floor((columns - width) / 2);
    const primary = ctx.surface('primary');
    mount.describe({ identity: room.cut_id + '/' + room.state_root_hex, box: [0, 0, columns, rows] });
    function line(y: number, value: string, tone: Tone = 'normal', heading = false, cells = width, ink?: string) {
      const text = clipToWidth(clean(value), cells);
      if (ink) mount.child('Label').describe({ role: 'heading', box: [x, y, cells, 1.2], label: text, color: ink });
      else label(mount, [x, y, cells, 1.2], text, tone, heading);
      const color = tone === 'normal' ? primary.hex : tone === 'muted' ? ctx.surface('secondary').hex : ctx.semantic(tone).hex;
      const row = stringToSurface(text, cells, 1);
      row.fill({ char: ' ', fg: ink ?? color, bg: primary.bg }, 0, 0, cells, 1, { fg: true, bg: true });
      surface.blit(row, x, y);
    }
    const names = new Map(room.participants.map(p => [p.participant_id, p.display_name]));
    line(1, room.title, 'accent', true, Math.min(width, columns - x - 26));
    const agents = room.participants.filter(p => p.role === 'agent');
    const span = Math.min(192, columns - 2);
    const slot = Math.floor(span / (agents.length + 1));
    const height = Math.min(24, Math.floor(slot / 2), Math.floor(rows * 0.4));
    const portraits = agents.length > 0 && agents.length <= 8 && height >= 6;
    if (portraits) {
      const origin = Math.floor((columns - slot * (agents.length + 1)) / 2);
      const author = room.transcript.messages.at(-1)?.author_id;
      parleyDial(mount, ctx, surface, [origin + Math.floor(slot / 2) - height, 3, 2 * height, height],
        agents, room.participants.find(p => p.participant_id === author), room.floor.active_lease?.holder_agent_id, poses);
      agents.forEach(({ participant_id: id, display_name }, i) => {
        const bid = room.floor.active_round?.slots.find(s => s.agent_id === id)?.state.status;
        const status = room.floor.active_lease?.holder_agent_id === id ? room.floor.phase
          : bid === 'pass' ? 'passed' : bid === 'score' ? 'bid' : bid ?? 'listening';
        kittenPortrait(mount, ctx, surface, origin + (i + 1) * slot, slot, height, id, clean(display_name), clean(status), i, poses.get(id));
      });
    } else line(3, [...names.values()].join('   ·   '), 'muted');
    const first = portraits ? height + 5 : 5;
    const messages = room.transcript.messages;
    if (!messages.length) line(first + 1, 'No messages yet', 'muted');
    let bottom = rows - 7;
    for (let i = messages.length - 1; i >= 0 && bottom > first; i--) {
      const message = messages[i]!;
      const body = message.text.split('\n').flatMap(s => s ? wrapToWidth(clean(s), width) : ['']);
      const visible = body.slice(-(bottom - first));
      const author = names.get(message.author_id) ?? message.author_id;
      line(bottom - visible.length, author + (visible.length < body.length ? ' · continued' : ''),
        message.is_agent ? 'accent' : 'normal', true, width, message.is_agent ? portraitColor(message.author_id) : undefined);
      visible.forEach((s, index) => line(bottom - visible.length + 1 + index, s));
      bottom -= visible.length + 2;
    }
    line(rows - 5, floorLine(room.floor), 'accent');
    line(rows - 3, 'Replay  ·  ' + room.cut_id + '  ·  Read only', 'muted', false, width - 28);
    for (const [offset, direction, caption, enabled] of [
      [28, 'left', '← Previous', room.cut_index > 0],
      [13, 'right', 'Next →', room.cut_index < room.tip_cut_index],
    ] as const) {
      if (!enabled) continue;
      const start = x + width - offset;
      button(mount, [start, rows - 3.4, 13, 1.8], caption,
        direction === 'left' ? 'chat.previous' : 'chat.next', key(direction));
      const row = stringToSurface(caption, 13, 1);
      row.fill({ char: ' ', fg: primary.hex, bg: primary.bg }, 0, 0, 13, 1, { fg: true, bg: true });
      surface.blit(row, start, rows - 3);
    }
    return surface;
  });
