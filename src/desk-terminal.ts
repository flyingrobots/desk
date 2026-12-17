import { initDefaultContext } from '@flyingrobots/bijou-node';
import { run } from '@flyingrobots/bijou-tui';
import { createDeskApp } from './desk-app.js';
import { readParleyHistory } from './parley-history.js';
import { openDraftEngine } from './open-draft-engine.js';
import { normalizeDeskKeys } from './ui/terminal-keys.js';
import type { TickArtifactSink } from './echo-draft-engine.js';

export async function runDesk(emitTick?: TickArtifactSink): Promise<void> {
  const engine = openDraftEngine(emitTick);
  try {
    const base = initDefaultContext();
    const ctx = {
      ...base,
      io: {
        ...base.io,
        rawInput: (handler: (key: string) => void) =>
          base.io.rawInput((raw) => handler(normalizeDeskKeys(raw))),
      },
    };
    const interactive = base.mode === 'interactive';
    if (interactive) base.io.write('\x1b[>1u\x1b[>4;1m');
    try {
      await run(createDeskApp(ctx, engine, readParleyHistory), { ctx, mouse: true, mouseMode: 'press' });
    } finally {
      if (interactive) base.io.write('\x1b[<1u\x1b[>4;0m');
    }
  } finally {
    engine.dispose();
  }
}
