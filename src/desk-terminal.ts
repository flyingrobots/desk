import { initDefaultContext } from '@flyingrobots/bijou-node';
import { run } from '@flyingrobots/bijou-tui';
import { createDeskApp } from './desk-app.js';
import { readParleyHistory } from './parley-history.js';
import { openDraftEngine } from './open-draft-engine.js';
import type { TickArtifactSink } from './echo-draft-engine.js';

export async function runDesk(emitTick?: TickArtifactSink): Promise<void> {
  const engine = openDraftEngine(emitTick);
  try {
    const ctx = initDefaultContext();
    await run(createDeskApp(ctx, engine, readParleyHistory), { ctx, mouse: true, mouseMode: 'press' });
  } finally {
    engine.dispose();
  }
}
