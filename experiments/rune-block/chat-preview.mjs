// Only the offline launcher imports this module. It never constructs a live Desk session.
import { readFileSync } from 'node:fs';
import * as kernel from '../group-chat-graph-model/pkg/group_chat_kernel.js';
import { settingsContext } from '../../dist/ui/settings.js';
import { tick } from '@flyingrobots/bijou-tui';
import { capture } from '../../dist/blocks/view.js';
import { dialSeat } from '../../dist/ui/parley-dial.js';
import { chatThread } from '../../dist/ui/chat-thread.js';

const roomQuery = 0x4351_0001;
const seekCut = 0x4341_0003;

function observeRoom() {
  const request = kernel.pack_query_observe_cbor('w0', roomQuery, '');
  const result = JSON.parse(kernel.decode_observe_envelope_json(kernel.observe(request)));
  if (!result.ok || !result.payload?.data || result.payload.data.worldline_id !== 'w0') {
    throw new Error('Chat room observation unavailable.');
  }
  return result.payload.data;
}

// This short frame sequence only interpolates a committed presentation change.
function interpolate(model, id, turn, started) {
  const poses = new Map(model.poses);
  const now = performance.now();
  const progress = started === undefined ? 0 : Math.min(1, (now - started) / 1225);
  poses.set(id, { turn, progress });
  const next = { type: 'portrait.frame', id, turn, started: started ?? now };
  return [{ ...model, poses }, progress < 1 ? [tick(20, next)] : []];
}

export function chatPreview(ctx, shift) {
  const wasm = new URL('../group-chat-graph-model/pkg/group_chat_kernel_bg.wasm', import.meta.url);
  kernel.initSync({ module: readFileSync(wasm) });
  kernel.init_chat('wallet');
  const theme = settingsContext(ctx, false);
  return {
    init: () => [{ room: observeRoom(), columns: 100, rows: 34 }, []],
    update(event, model) {
      if (event.type === 'resize') return [{ ...model, columns: event.columns, rows: event.rows }, []];
      if (event.type === 'portrait.frame') {
        if (model.poses?.get(event.id)?.turn !== event.turn) return [model, []];
        return interpolate(model, event.id, event.turn, event.started);
      }
      let id;
      if (event.type === 'mouse' && event.action === 'press' && event.button === 'left') {
        const { root } = this.viewBlocks(model);
        const controls = root.children[0].children.flatMap(node => node.children);
        const ring = controls.find(node => node.role === 'dial');
        if (ring) {
          const [x, y, w, h] = ring.box;
          const seats = model.room.participants.filter(p => p.role === 'agent');
          const seat = dialSeat((event.col + 0.5 - x) * 2 / w - 1, (event.row + 0.5 - y) * 2 / h - 1, seats.length);
          if (seat >= 0) id = seats[seat].participant_id;
        }
        id ??= controls.find(node => {
          if (node.role !== 'portrait') return false;
          const [x, y, w, h] = node.box;
          return event.col >= x && event.col < x + w && event.row >= y && event.row < y + h;
        })?.identity;
      }
      if (event.type === 'key' && !event.ctrl && !event.alt && /^[1-9]$/u.test(event.key)) {
        id = model.room.participants.filter(p => p.role === 'agent')[Number(event.key) - 1]?.participant_id;
      }
      if (id) return interpolate(model, id, shift(id, model.room.cut_id));
      if (event.type !== 'key' || event.ctrl || event.alt) return [model, []];
      const delta = event.key === 'left' ? -1 : event.key === 'right' ? 1 : 0;
      const index = model.room.cut_index + delta;
      if (!delta || index < 0 || index > model.room.tip_cut_index) return [model, []];
      const coordinate = JSON.stringify({ worldline_id: 'w0', cut_index: index });
      const intent = kernel.pack_app_intent_eint(seekCut, coordinate);
      const result = JSON.parse(kernel.decode_dispatch_envelope_json(kernel.dispatch_intent(intent)));
      if (!result.ok || !result.accepted) throw new Error('Chat seek refused.');
      const room = observeRoom();
      if (room.cut_index !== index) throw new Error('Chat seek readback mismatch.');
      return [{ ...model, room }, []];
    },
    viewBlocks({ columns, rows, room, poses }) {
      const { root, mount, bindings } = capture(columns, rows, false);
      const surface = chatThread(mount, theme, room, columns, rows, poses);
      return { root, bindings, surface };
    },
  };
}
