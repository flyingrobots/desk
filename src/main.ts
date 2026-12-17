import { initDefaultContext } from '@flyingrobots/bijou-node';
import { run } from '@flyingrobots/bijou-tui';
import { createDeskApp } from './desk-app.js';
import { openDraftEngine } from './open-draft-engine.js';

const engine = openDraftEngine();
try {
  const ctx = initDefaultContext();
  await run(createDeskApp(ctx, engine), { ctx });
} finally {
  engine.dispose();
}
