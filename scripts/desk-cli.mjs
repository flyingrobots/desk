import schema from '../schemas/desk.engine.status.v1.json' with { type: 'json' };
import tickSchema from '../schemas/desk.echo.tick.v1.json' with { type: 'json' };
import { pathToFileURL } from 'node:url';
import { defineTool, main } from 'parley-vous/write';

const resultType = { id: 'desk.engine.status', version: '1.0.0' };
const tickType = { id: 'desk.echo.tick', version: '1.0.0' };
const HEX64 = /^[0-9a-f]{64}$/u;
const UINT_STR = /^(0|[1-9][0-9]{0,19})$/u;
const TICK_KEYS = new Set([
  'event',
  'posture',
  'commitId',
  'stateRootBefore',
  'stateRootAfter',
  'worldlineTickAfter',
  'basisDigestBefore',
  'basisDigestAfter',
  'basisTickBefore',
  'startByte',
  'endByte',
  'insertedBytes',
]);

function isNonNegativeSafeInt(value) {
  return typeof value === 'number' && Number.isSafeInteger(value) && value >= 0;
}

function isValidTickPayload(payload) {
  if (typeof payload !== 'object' || payload === null || Array.isArray(payload)) return false;
  const keys = Object.keys(payload);
  if (keys.length !== TICK_KEYS.size || keys.some((key) => !TICK_KEYS.has(key))) return false;
  return payload.event === 'result'
    && payload.posture === 'committed'
    && typeof payload.commitId === 'string' && HEX64.test(payload.commitId)
    && typeof payload.stateRootBefore === 'string' && HEX64.test(payload.stateRootBefore)
    && typeof payload.stateRootAfter === 'string' && HEX64.test(payload.stateRootAfter)
    && typeof payload.worldlineTickAfter === 'string' && UINT_STR.test(payload.worldlineTickAfter)
    && typeof payload.basisDigestBefore === 'string' && HEX64.test(payload.basisDigestBefore)
    && typeof payload.basisDigestAfter === 'string' && HEX64.test(payload.basisDigestAfter)
    && typeof payload.basisTickBefore === 'string' && UINT_STR.test(payload.basisTickBefore)
    && isNonNegativeSafeInt(payload.startByte)
    && isNonNegativeSafeInt(payload.endByte)
    && isNonNegativeSafeInt(payload.insertedBytes);
}
const tool = defineTool({
  name: 'desk',
  version: '0.1.0',
  commands: {
    open: {
      intent: 'Open Desk and record committed Echo ticks in shared history (options: --history-days <1..36500>)',
      effects: { reads: ['Desk Wasm bindings and module', 'terminal input'], writes: ['terminal display'], network: false, idempotent: false },
      emits: [{ ...tickType, schema: tickSchema }],
    },
    status: {
      intent: 'Check that the selected Desk engine opens and supplies its initial draft (options: --engine <echo-wasm|rust-wasm>)',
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
const DEFAULT_HISTORY_DAYS = 14;
const HISTORY_MAX_DAYS = 36500;

function parseEnvHistoryDays(env) {
  const raw = env.PARLEY_VOUS_HISTORY_DAYS?.trim();
  if (!raw || !/^[1-9][0-9]*$/u.test(raw)) return DEFAULT_HISTORY_DAYS;
  const parsed = Number(raw);
  return Number.isSafeInteger(parsed) && parsed >= 1 && parsed <= HISTORY_MAX_DAYS
    ? parsed
    : DEFAULT_HISTORY_DAYS;
}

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

export async function deskMain(args, dir, runDesk, openEngine) {
  return runCommand(args, dir, runDesk, openEngine, 'terminal');
}

// A native window owns its input channel. Keep the CLI's TTY requirement
// and share the open command's history, tick validation and error handling.
export async function deskWindowMain(dir, runDesk) {
  return runCommand(['open'], dir, runDesk, undefined, 'window');
}

async function runCommand(args, dir, runDesk, openEngine, presentation) {
  const { hasDiscovery, deskTokens } = splitParleyArgs(args);
  let parsed;
  let optionError;
  let selectedEngine;
  let selectedHistoryDays;

  if (!hasDiscovery) {
    const { parseDeskCli } = await import('../dist/cli/parse-desk-cli.js');
    parsed = parseDeskCli(deskTokens);
    if (parsed.ok && parsed.value.kind === 'version' && !args.includes('--')) {
      process.stdout.write(`${parsed.value.version}\n`);
      return 0;
    }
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

  const effectiveHistoryDays = selectedHistoryDays ?? parseEnvHistoryDays(process.env);
  const parleyEnv = {
    ...process.env,
    PARLEY_VOUS_HISTORY: dir,
    ...(selectedHistoryDays !== undefined ? { PARLEY_VOUS_HISTORY_DAYS: String(selectedHistoryDays) } : {}),
  };
  const engineName = selectedEngine
    ?? (deskTokens[0] !== 'open' && process.env.DESK_ECHO_PILOT === '0' ? 'rust-wasm' : 'echo-wasm');
  let interactive = false;
  let suppressStderr = false;
  return await main(tool, ['desk', ...args], async (run) => {
    if (interactive) {
      if (run.dryRun) return;
      try {
        await runDesk((artifact) => {
          const payload = { ...artifact, event: 'result' };
          if (!isValidTickPayload(payload)) throw new Error('Echo returned an invalid tick artifact.');
          run.result(payload, tickType);
        });
      } catch (error) {
        // Bijou tears down the alternate screen in runDesk's finally block (or fails
        // before opening it), so restore stderr for parley-vous's uncaught.exception record.
        suppressStderr = false;
        throw error;
      }
      return;
    }

    const open = openEngine ?? (await import('../dist/open-draft-engine.js')).openDraftEngine;
    const engine = open(undefined, engineName);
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
    env: parleyEnv,
    stdout: {
      write(line) {
        // Bijou owns terminal stdout during an interactive run. Parley-vous retains
        // the same records in the live receipt and shared history.
        if (!interactive) process.stdout.write(line);
      },
    },
    stderr: {
      write(line) {
        if (!suppressStderr) process.stderr.write(line);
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
        if (presentation === 'terminal' && (!process.stdin.isTTY || !process.stdout.isTTY)) throw new Error('desk open requires an interactive terminal.');
        interactive = true;
        suppressStderr = true;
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
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { historyDirectory } = await import('../dist/parley-history.js');
  const rawArgs = process.argv.slice(2);
  const args = rawArgs.length > 0 ? rawArgs : ['status'];
  process.exitCode = await deskMain(args, historyDirectory(), async emitTick => {
    const { runDesk } = await import('../dist/desk-terminal.js');
    await runDesk(emitTick);
  });
}
