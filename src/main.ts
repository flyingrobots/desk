import { createRequire } from 'node:module';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { run } from '@flyingrobots/bijou-tui';
import { createDeskApp } from './desk-app.js';
import { createDeskEngine, type WasmDeskCore } from './desk-engine.js';

function hasDeskCore(module: unknown): module is { DeskCore: new () => WasmDeskCore } {
  if (typeof module !== 'object' || module === null || !('DeskCore' in module)) return false;
  if (typeof module.DeskCore !== 'function') return false;
  const prototype: unknown = module.DeskCore.prototype;
  return typeof prototype === 'object' && prototype !== null
    && 'nextEvent' in prototype && typeof prototype.nextEvent === 'function'
    && 'dispatchReplaceDraft' in prototype && typeof prototype.dispatchReplaceDraft === 'function'
    && 'free' in prototype && typeof prototype.free === 'function';
}

const require = createRequire(import.meta.url);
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
  try {
    const ctx = initDefaultContext();
    await run(createDeskApp(ctx, engine), { ctx });
  } finally {
    engine.dispose();
  }
} finally {
  core.free();
}
