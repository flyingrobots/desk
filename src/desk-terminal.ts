import { randomInt } from 'node:crypto';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { run } from '@flyingrobots/bijou-tui';
import { createDeskApp } from './desk-app.js';
import { readParleyHistory } from './parley-history.js';
import { openFlybyMeshes } from './node-flybys.js';
import { openSpeech } from './node-speech.js';
import { createChatHistoryReader } from './node-chat.js';
import { openAgents } from './node-agents.js';
import { openDraftEngine } from './open-draft-engine.js';
import { createDeskInputNormalizer } from './ui/terminal-keys.js';
import type { TickArtifactSink } from './echo-draft-engine.js';

const RESET_MOUSE_TRACKING = '\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l';
const ENABLE_SGR_BUTTON_TRACKING = '\x1b[?1006h\x1b[?1002h';

export async function runDesk(emitTick?: TickArtifactSink): Promise<void> {
  const engine = openDraftEngine(emitTick);
  try {
    const base = initDefaultContext();
    const ctx = {
      ...base,
      io: {
        ...base.io,
        rawInput: (handler: (key: string) => void) => {
          // Bijou opens the terminal before starting input. Select one tracking mode
          // in the order that forwards native mouse events in Rex.
          base.io.write(RESET_MOUSE_TRACKING + ENABLE_SGR_BUTTON_TRACKING);
          const normalize = createDeskInputNormalizer();
          return base.io.rawInput((raw) => {
            const input = normalize(raw);
            if (input !== '') handler(input);
          });
        },
      },
    };
    const [agents, flybys, speech] = await Promise.all([openAgents(), openFlybyMeshes(), openSpeech()]);
    const interactive = base.mode === 'interactive';
    if (interactive) base.io.write('\x1b[>1u\x1b[>4;1m');
    try {
      await run(createDeskApp(ctx, engine, readParleyHistory, agents, flybys, speech, randomInt(2 ** 32), createChatHistoryReader()), { ctx, mouse: true, mouseMode: 'drag' });
    } finally {
      if (interactive) base.io.write('\x1b[<1u\x1b[>4;0m');
    }
  } finally {
    engine.dispose();
  }
}
