import schema from '../schemas/desk.engine.status.v1.json' with { type: 'json' };
import { defineTool, main } from '../target/desk-parley/writer.mjs';

const engineName = process.env['DESK_ECHO_PILOT'] === '1' ? 'echo-wasm' : 'rust-wasm';
const resultType = { id: 'desk.engine.status', version: '1.0.0' };
const tool = defineTool({
  name: 'desk',
  version: '0.1.0',
  commands: {
    status: {
      intent: 'Check that the selected Desk engine opens and supplies its initial draft',
      effects: { reads: ['Desk Wasm bindings and module'], writes: [], network: false, idempotent: true },
      emits: [{ ...resultType, schema }],
    },
  },
  retention: { count: 50 },
  human: (record) => record.event === 'result' ? `Desk engine ready (${record.engine}).` : null,
});

process.exitCode = await main(tool, ['desk', ...process.argv.slice(2)], async (run) => {
  const { openDraftEngine } = await import('../dist/open-draft-engine.js');
  const engine = openDraftEngine();
  try {
    let receivedDraft = false;
    const subscription = engine.subscribeToDraft(() => { receivedDraft = true; });
    subscription.dispose();
    if (!receivedDraft) throw new Error('Desk did not publish its initial draft.');
  } finally {
    engine.dispose();
  }

  run.result({
    event: 'result',
    engine: engineName,
  }, resultType);
}, {
  resolved(args, command) {
    if (args.length > 0) throw new Error('desk status takes no arguments.');
    return { command, args, engine: engineName };
  },
});
