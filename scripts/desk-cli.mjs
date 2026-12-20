import schema from '../schemas/desk.engine.status.v1.json' with { type: 'json' };
import tickSchema from '../schemas/desk.echo.tick.v1.json' with { type: 'json' };
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { checkRecord, defineTool, historyDays, isHistoryFailure, main, openHistory, segmentName } from '../target/desk-parley/writer.mjs';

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
      intent: 'Open Desk and record committed Echo ticks in shared history',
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

export async function deskMain(args, dir, runDesk) {
  const history = openHistory({
    dir, path: join(dir, segmentName(Date.now())), source: 'env', days: historyDays(process.env),
  });
  if (isHistoryFailure(history)) throw new Error(history.problem);
  const engineName = args[0] !== 'open' && process.env.DESK_ECHO_PILOT === '0' ? 'rust-wasm' : 'echo-wasm';
  try {
    let interactive = false;
    return await main(tool, ['desk', ...args], async (run) => {
      if (interactive) {
        if (run.dryRun) return;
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
      history,
      stdout: {
        write(line) {
          // Bijou owns terminal stdout during an interactive run. Parley-vous retains
          // the same records in the live receipt and shared history.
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
  } finally {
    history.close();
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { historyDirectory } = await import('../dist/parley-history.js');
  const { parseDeskCli } = await import('../dist/cli/parse-desk-cli.js');
  const parsed = parseDeskCli(process.argv.slice(2).length ? process.argv.slice(2) : ['status']);
  if (!parsed.ok) throw new Error(parsed.error.message);
  if (parsed.value.kind === 'help' || parsed.value.kind === 'version') {
    process.stdout.write(`${parsed.value.kind === 'help' ? parsed.value.text : parsed.value.version}\n`);
    process.exitCode = 0;
  } else {
    const args = [parsed.value.invocation.command];
    process.exitCode = await deskMain(args, historyDirectory(), async emitTick => {
      const { runDesk } = await import('../dist/desk-terminal.js');
      await runDesk(emitTick);
    });
  }
}
