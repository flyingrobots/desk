import { createEventBus } from '@flyingrobots/bijou-tui';
import type { DeskEngine, DraftChanged } from './desk-engine.js';

interface PilotReading {
  readonly text: string;
  readonly basis: string;
  readonly revision: bigint;
  readonly commitId?: string;
  free(): void;
}

interface PilotDraft {
  read(): PilotReading;
  replace(basis: string, text: string): PilotReading;
  tickArtifact(index: number): unknown;
  submitPrompt(text: string): string | undefined;
  free(): void;
}

export type TickArtifactSink = (artifact: unknown) => void;

export function openEchoDraftEngine(
  module: unknown,
  publications: 'normal' | 'drop-first' = 'normal',
  emitTick?: TickArtifactSink,
  continuous = false,
): DeskEngine & { dispose(): void } {
  if (!hasPilotDraft(module)) throw new Error('The Echo draft pilot bindings are incompatible.');
  const { PilotDraft } = module;
  let pilot = new PilotDraft();
  let revisionBase = 0n;
  const bus = createEventBus<DraftChanged>();
  let latest: DraftChanged;
  let tickIndex = 0;
  let dropNext = publications === 'drop-first';

  try {
    latest = takeReading(pilot.read());
  } catch (error) {
    bus.dispose();
    pilot.free();
    throw error;
  }

  return {
    dispatch(command) {
      if (command.type === 'prompt.submit') {
        const text = pilot.submitPrompt(command.text);
        return text === undefined ? undefined : { type: 'prompt.submitted', text };
      }
      if (command.basis === undefined) throw new Error('An Echo edit requires an observed basis.');
      let basis = command.basis;
      // Leave one attempt for a clear. A nonempty replacement can start
      // a new Echo session without inventing a synthetic edit for the old text.
      const local = latest.revision > 0n && latest.commitId === undefined;
      const rotate = local ? Buffer.byteLength(command.text) <= 256 * 1024 : latest.revision - revisionBase >= 255n;
      if (continuous && rotate && command.text && command.text !== latest.text) {
        if (basis !== latest.basis) throw new Error('Stale Echo draft basis.');
        const replacement = new PilotDraft();
        const initial = takeReading(replacement.read());
        if (initial.basis === undefined) {
          replacement.free();
          throw new Error('Missing initial Echo draft basis.');
        }
        pilot.free();
        pilot = replacement;
        revisionBase = latest.revision;
        tickIndex = 0;
        basis = initial.basis;
      }
      try {
        let next = takeReading(pilot.replace(basis, command.text));
        if (next.revision + revisionBase === latest.revision) return;
        if (dropNext) {
          dropNext = false;
          // Simulate a known publication gap. A fresh read repairs delivery.
          next = Object.freeze({ ...takeReading(pilot.read()), recovered: true });
        }
        latest = Object.freeze({ ...next, revision: next.revision + revisionBase });
        bus.emit(latest);
      } finally {
        // Export committed evidence even if draft readback or publication fails.
        if (emitTick !== undefined) {
          const artifact = pilot.tickArtifact(tickIndex);
          if (artifact !== undefined) {
            tickIndex += 1;
            emitTick(artifact);
          }
        }
      }
      return undefined;
    },
    subscribeToDraft(handler) {
      const subscription = bus.on((event) => {
        if (event.type === 'draft.changed') handler(event);
      });
      try {
        handler(latest);
      } catch (error) {
        subscription.dispose();
        throw error;
      }
      return subscription;
    },
    dispose() {
      bus.dispose();
      pilot.free();
    },
  };
}

function takeReading(reading: PilotReading): DraftChanged {
  try {
    return Object.freeze({
      type: 'draft.changed',
      text: reading.text,
      revision: reading.revision,
      basis: reading.basis,
      commitId: reading.commitId,
    });
  } finally {
    reading.free();
  }
}

function hasPilotDraft(module: unknown): module is { PilotDraft: new () => PilotDraft } {
  if (typeof module !== 'object' || module === null || !('PilotDraft' in module)) return false;
  if (typeof module.PilotDraft !== 'function') return false;
  const prototype: unknown = module.PilotDraft.prototype;
  return typeof prototype === 'object' && prototype !== null
    && 'read' in prototype && typeof prototype.read === 'function'
    && 'replace' in prototype && typeof prototype.replace === 'function'
    && 'tickArtifact' in prototype && typeof prototype.tickArtifact === 'function'
    && 'submitPrompt' in prototype && typeof prototype.submitPrompt === 'function'
    && 'free' in prototype && typeof prototype.free === 'function';
}
