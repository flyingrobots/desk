import { createRequire } from 'node:module';
import { createDeskEngine, type DeskEngine, type WasmDeskCore } from './desk-engine.js';
import { openEchoDraftEngine, type TickArtifactSink } from './echo-draft-engine.js';

function hasDeskCore(module: unknown): module is { DeskCore: new () => WasmDeskCore } {
  if (typeof module !== 'object' || module === null || !('DeskCore' in module)) return false;
  if (typeof module.DeskCore !== 'function') return false;
  const prototype: unknown = module.DeskCore.prototype;
  return typeof prototype === 'object' && prototype !== null
    && 'nextEvent' in prototype && typeof prototype.nextEvent === 'function'
    && 'dispatchReplaceDraft' in prototype && typeof prototype.dispatchReplaceDraft === 'function'
    && 'submitPrompt' in prototype && typeof prototype.submitPrompt === 'function'
    && 'free' in prototype && typeof prototype.free === 'function';
}

export type DraftEngineKind = 'echo-wasm' | 'rust-wasm';

const require = createRequire(import.meta.url);
export function openDraftEngine(
  emitTick?: TickArtifactSink,
  engineKind?: DraftEngineKind,
): DeskEngine & { dispose(): void } {
  const useEcho = emitTick !== undefined
    || (engineKind !== undefined ? engineKind === 'echo-wasm' : process.env['DESK_ECHO_PILOT'] !== '0');
  if (useEcho) {
    let bindings: unknown;
    try {
      bindings = require('../target/desk-echo/index.cjs');
    } catch (error) {
      throw new Error('Could not load the Echo draft pilot. Run npm run build:echo-pilot.', { cause: error });
    }
    const publications = process.env['DESK_ECHO_DROP_FIRST'] === '1' ? 'drop-first' : 'normal';
    return openEchoDraftEngine(bindings, publications, emitTick, true);
  }

  let bindings: unknown;
  try {
    bindings = require('../target/desk-wasm/desk_core.js');
  } catch (error) {
    throw new Error('Could not load the Desk engine. Run npm run build:wasm to build it.', { cause: error });
  }
  if (!hasDeskCore(bindings)) throw new Error('The Desk engine has incompatible bindings.');

  const core = new bindings.DeskCore();
  try {
    const engine = createDeskEngine(core);
    return {
      ...engine,
      dispose() {
        try {
          engine.dispose();
        } finally {
          core.free();
        }
      },
    };
  } catch (error) {
    core.free();
    throw error;
  }
}
