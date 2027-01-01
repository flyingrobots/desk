// Only the offline launcher imports this module. It never constructs a live Desk session.
import { readFileSync } from 'node:fs';
import * as kernel from '../group-chat-graph-model/pkg/group_chat_kernel.js';
import { settingsContext } from '../../dist/ui/settings.js';
import { capture } from '../../dist/blocks/view.js';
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

export function chatPreview(ctx) {
  const wasm = new URL('../group-chat-graph-model/pkg/group_chat_kernel_bg.wasm', import.meta.url);
  kernel.initSync({ module: readFileSync(wasm) });
  kernel.init_chat('wallet');
  const theme = settingsContext(ctx, false);
  return {
    init: () => [{ room: observeRoom(), columns: 100, rows: 34 }, []],
    update(event, model) {
      if (event.type === 'resize') return [{ ...model, columns: event.columns, rows: event.rows }, []];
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
    viewBlocks({ columns, rows, room }) {
      const { root, mount, bindings } = capture(columns, rows, false);
      const surface = chatThread(mount, theme, room, columns, rows);
      return { root, bindings, surface };
    },
  };
}
