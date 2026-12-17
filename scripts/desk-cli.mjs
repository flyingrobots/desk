import schema from '../schemas/desk.engine.status.v1.json' with { type: 'json' };
import tickSchema from '../schemas/desk.echo.tick.v1.json' with { type: 'json' };
import { checkRecord, defineTool, main } from '../target/desk-parley/writer.mjs';

const engineName = process.env['DESK_ECHO_PILOT'] === '1' ? 'echo-wasm' : 'rust-wasm';
const resultType = { id: 'desk.engine.status', version: '1.0.0' };
const tickType = { id: 'desk.echo.tick', version: '1.0.0' };
const { _schema, t, seq, run, ...tickProperties } = tickSchema.properties;
const tickPayloadSchema = {
  type: 'object',
  properties: tickProperties,
  required: Object.keys(tickProperties),
  additionalProperties: false,
};
const tool = defineTool({
  name: 'desk',
  version: '0.1.0',
  commands: {
    open: {
      intent: 'Open Desk and record committed Echo tick artifacts when the pilot is enabled',
      effects: { reads: ['Desk Wasm bindings and module', 'terminal input'], writes: ['terminal display'], network: false, idempotent: false },
      emits: [{ ...tickType, schema: tickSchema }],
    },
    status: {
      intent: 'Check that the selected Desk engine opens and supplies its initial draft',
      effects: { reads: ['Desk Wasm bindings and module'], writes: [], network: false, idempotent: true },
      emits: [{ ...resultType, schema }],
    },
  },
  retention: { count: 50 },
  human: (record) => record.event === 'result' && 'engine' in record ? `Desk engine ready (${record.engine}).` : null,
});

const args = process.argv.slice(2);
if (args.length === 0) args.push('status');
let interactive = false;
process.exitCode = await main(tool, ['desk', ...args], async (run) => {
  if (interactive) {
    if (run.dryRun) return;
    const { runDesk } = await import('../dist/desk-terminal.js');
    await runDesk((artifact) => {
      const payload = { ...artifact, event: 'result' };
      if (!checkRecord(payload, tickPayloadSchema).ok) throw new Error('Echo returned an invalid tick artifact.');
      run.result(payload, tickType);
    });
    return;
  }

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
  stdout: {
    write(line) {
      // Bijou owns terminal stdout during an interactive run. Parley-vous retains
      // the same records in the live receipt and any configured history stream.
      if (!interactive) process.stdout.write(line);
    },
  },
  resolved(args, command) {
    if (args.length > 0) throw new Error(`desk ${command} takes no arguments.`);
    if (command === 'open') {
      if (!process.stdin.isTTY || !process.stdout.isTTY) throw new Error('desk open requires an interactive terminal.');
      interactive = true;
    }
    return { command, args, engine: engineName };
  },
});
