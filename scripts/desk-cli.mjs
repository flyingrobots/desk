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

const PARLEY_DISCOVERY_FLAGS = new Set(['--schema', '--help', '-h']);
const PARLEY_RUNTIME_FLAGS = new Set(['--human', '--humanize', '--dry-run']);
const VALID_ENGINES = new Set(['echo-wasm', 'rust-wasm']);
const HISTORY_MAX_DAYS = 36500;

function splitParleyArgs(rawArgs) {
  const dash = rawArgs.indexOf('--');
  const beforeDash = dash === -1 ? rawArgs : rawArgs.slice(0, dash);
  const afterDash = dash === -1 ? [] : rawArgs.slice(dash);
  const hasDiscovery = beforeDash.some((arg) => PARLEY_DISCOVERY_FLAGS.has(arg));
  const deskTokens = [
    ...beforeDash.filter((arg) => !PARLEY_DISCOVERY_FLAGS.has(arg) && !PARLEY_RUNTIME_FLAGS.has(arg)),
    ...afterDash,
  ];
  return { hasDiscovery, deskTokens };
}

export async function deskMain(args, dir, runDesk) {
  const { hasDiscovery, deskTokens } = splitParleyArgs(args);
  let parsed;
  let optionError;
  let selectedEngine;
  let selectedHistoryDays;

  if (!hasDiscovery) {
    const { parseDeskCli } = await import('../dist/cli/parse-desk-cli.js');
    parsed = parseDeskCli(deskTokens);
    if (parsed.ok && parsed.value.kind === 'command') {
      const { command, args: parsedArgs } = parsed.value.invocation;
      if (command === 'status' && parsedArgs.engine !== undefined) {
        if (VALID_ENGINES.has(parsedArgs.engine)) {
          selectedEngine = parsedArgs.engine;
        } else {
          optionError = `Unsupported --engine value ${JSON.stringify(parsedArgs.engine)}. Expected 'echo-wasm' or 'rust-wasm'.`;
        }
      }
      if (command === 'open' && parsedArgs.historyDays !== undefined) {
        if (Number.isInteger(parsedArgs.historyDays) && parsedArgs.historyDays >= 1 && parsedArgs.historyDays <= HISTORY_MAX_DAYS) {
          selectedHistoryDays = parsedArgs.historyDays;
        } else {
          optionError = `Expected --history-days to be an integer between 1 and ${HISTORY_MAX_DAYS}.`;
        }
      }
    }
  }

  const effectiveHistoryDays = selectedHistoryDays ?? historyDays(process.env);
  const history = openHistory({
    dir, path: join(dir, segmentName(Date.now())), source: 'env', days: effectiveHistoryDays,
  });
  if (isHistoryFailure(history)) throw new Error(history.problem);
  const parleyEnv = selectedHistoryDays !== undefined
    ? { ...process.env, PARLEY_VOUS_HISTORY_DAYS: String(selectedHistoryDays) }
    : process.env;
  const engineName = selectedEngine
    ?? (deskTokens[0] !== 'open' && process.env.DESK_ECHO_PILOT === '0' ? 'rust-wasm' : 'echo-wasm');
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
      const engine = openDraftEngine(undefined, engineName);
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
      env: parleyEnv,
      stdout: {
        write(line) {
          // Bijou owns terminal stdout during an interactive run. Parley-vous retains
          // the same records in the live receipt and shared history.
          if (!interactive) process.stdout.write(line);
        },
      },
      resolved(_rawRest, command) {
        if (parsed !== undefined) {
          if (!parsed.ok) throw new Error(parsed.error.message);
          if (optionError !== undefined) throw new Error(optionError);
          if (parsed.value.kind !== 'command' || parsed.value.invocation.command !== command) {
            throw new Error(`Unexpected arguments for desk ${command}.`);
          }
        }
        if (command === 'open') {
          if (!process.stdin.isTTY || !process.stdout.isTTY) throw new Error('desk open requires an interactive terminal.');
          interactive = true;
          return {
            command,
            args: parsed?.ok && parsed.value.kind === 'command' ? parsed.value.invocation.args : {},
            engine: engineName,
            historyDays: effectiveHistoryDays,
          };
        }
        return {
          command,
          args: parsed?.ok && parsed.value.kind === 'command' ? parsed.value.invocation.args : {},
          engine: engineName,
        };
      },
    });
  } finally {
    history.close();
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { historyDirectory } = await import('../dist/parley-history.js');
  const rawArgs = process.argv.slice(2);
  if (rawArgs.length === 1 && rawArgs[0] === '--version') {
    const { parseDeskCli } = await import('../dist/cli/parse-desk-cli.js');
    const parsed = parseDeskCli(rawArgs);
    if (parsed.ok && parsed.value.kind === 'version') {
      process.stdout.write(`${parsed.value.version}\n`);
      process.exitCode = 0;
    } else {
      process.exitCode = await deskMain(rawArgs, historyDirectory(), async emitTick => {
        const { runDesk } = await import('../dist/desk-terminal.js');
        await runDesk(emitTick);
      });
    }
  } else {
    const args = rawArgs.length > 0 ? rawArgs : ['status'];
    process.exitCode = await deskMain(args, historyDirectory(), async emitTick => {
      const { runDesk } = await import('../dist/desk-terminal.js');
      await runDesk(emitTick);
    });
  }
}
