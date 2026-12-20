import { openJim } from './node-jim.js';
import { randomInt } from 'node:crypto';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { createEventBus, run } from '@flyingrobots/bijou-tui';
import { createDeskApplication } from './desk-application.js';
import { readParleyHistory } from './parley-history.js';
import { openFlybyMeshes } from './node-flybys.js';
import { openSpeech } from './node-speech.js';
import { openAmbient } from './node-ambient.js';
import { createChatHistoryReader } from './node-chat.js';
import { openAgents } from './node-agents.js';
import { openDraftEngine } from './open-draft-engine.js';
import { createDeskInputNormalizer, createDeskPasteReader } from './ui/terminal-keys.js';
import type { TickArtifactSink } from './echo-draft-engine.js';
import type { AmbientPort } from './node-ambient.js';

const RESET_MOUSE_TRACKING = '\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l';
const ENABLE_SGR_BUTTON_TRACKING = '\x1b[?1006h\x1b[?1002h';

export async function runDesk(emitTick: TickArtifactSink): Promise<void> {
  const base = initDefaultContext();
  const pasteBus = createEventBus<{ type: 'terminal.paste'; text: string }>();
  const ctx = {
    ...base,
    io: {
      ...base.io,
      rawInput: (handler: (key: string) => void) => {
        // Bijou opens the terminal before starting input. Select one tracking mode
        // in the order that forwards native mouse events in Rex.
        base.io.write(RESET_MOUSE_TRACKING + ENABLE_SGR_BUTTON_TRACKING + '\x1b[?2004h');
        const normalize = createDeskInputNormalizer();
        const reader = createDeskPasteReader((raw) => {
          const input = normalize(raw);
          if (input !== '') handler(input);
        }, (text) => pasteBus.emit({ type: 'terminal.paste', text }));
        const input = base.io.rawInput(reader.write);
        return { dispose() { reader.dispose(); input.dispose(); } };
      },
    },
  };
  let engine: ReturnType<typeof openDraftEngine> | undefined;
  let ambient: AmbientPort | undefined;
  const interactive = base.mode === 'interactive';
  if (interactive) base.io.write('\x1b[>1u\x1b[>4;1m');
  try {
    await run(createDeskApplication(ctx, { boot: async () => {
      engine = openDraftEngine(emitTick);
      const [agents, speech, openedAmbient] = await Promise.all([
        openAgents(undefined, emitTick), openSpeech(), openAmbient(),
      ]);
      ambient = openedAmbient;
      const flybys = await openFlybyMeshes(agents.profiles.flatMap(p => p.mesh ? [p.mesh] : []));
      return {
        engine,
        readHistory: readParleyHistory,
        agents,
        flybys,
        speech,
        bunnySeed: randomInt(2 ** 32),
        readChat: createChatHistoryReader(),
        readPaste: (receive) => pasteBus.on((event) => { if (event.type === 'terminal.paste') receive(event.text); }),
        ambient,
        openJim,
      };
    } }), { ctx, mouse: true, mouseMode: 'drag' });
  } finally {
    ambient?.stop();
    pasteBus.dispose();
    engine?.dispose();
    if (interactive) base.io.write('\x1b[?2004l\x1b[<1u\x1b[>4;0m');
  }
}
