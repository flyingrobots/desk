import { openInspection, type PilotInspection } from './draft-inspection.js';
import { createEventBus } from '@flyingrobots/bijou-tui';
import type { DeskEngine, DraftChanged } from './desk-engine.js';
import { DeskEchoTickSchema } from './generated/cli/cli.zod.js';

// The Parley writer adds its envelope after validating the committed payload.
const tickPayload = DeskEchoTickSchema.omit({
  event: true, _schema: true, t: true, seq: true, run: true, session: true, producer: true,
});

interface PilotReading {
  readonly text: string;
  readonly basis: string;
  readonly revision: bigint;
  readonly commitId?: string;
  free(): void;
}

interface PilotDraft {
  openInspection(basis: string): PilotInspection | undefined;
  read(): PilotReading;
  replace(basis: string, text: string): PilotReading;
  tickArtifact(index: number): unknown;
  submitPrompt(basis: string, text: string, clearDraft: boolean): PilotReading | undefined;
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
  // A rotating edit opens a new session before its receipt can be checked.
  // Keep the last confirmed session available only as an inspection source.
  let retained: PilotDraft | undefined;
  function releaseRetained() {
    retained?.free();
    retained = undefined;
  }
  let revisionBase = 0n;
  const bus = createEventBus<DraftChanged>();
  let latest: DraftChanged;
  let tickIndex = 0;
  let stopped = false;
  let publishing = false;
  let disposed = false;
  let inspection: ReturnType<typeof openInspection> | undefined;
  let dropNext = publications === 'drop-first';

  try {
    latest = takeReading(pilot.read());
  } catch (error) {
    bus.dispose();
    pilot.free();
    throw error;
  }

  function publishTick(basis: string, expected?: DraftChanged) {
    stopped = true;
    const raw = pilot.tickArtifact(tickIndex);
    if (raw === undefined && expected?.commitId === undefined) {
      stopped = false;
      return;
    }
    const tick = tickPayload.parse(raw);
    if (expected && (tick.commitId !== expected.commitId
      || tick.worldlineTickAfter !== String(expected.revision)
      || tick.basisTickBefore !== String(tickIndex)
      || !basis.endsWith(':' + tick.basisTickBefore + ':' + tick.basisDigestBefore)
      || !expected.basis?.endsWith(':' + tick.worldlineTickAfter + ':' + tick.basisDigestAfter))) {
      throw new Error('Echo receipt and draft basis disagree.');
    }
    tickIndex += 1;
    emitTick?.(tick);
    stopped = false;
  }

  return {
    get unavailable() { return stopped; },
    inspect(command) {
      if (!stopped || publishing || disposed || !latest.basis) return;
      if (!inspection) {
        const view = (retained ?? pilot).openInspection(latest.basis);
        if (!view) return;
        inspection = openInspection(view);
      }
      return inspection.move(command);
    },
    dispatch(command) {
      if (stopped) throw new Error('Echo pilot stopped.');
      const submit = command.type === 'prompt.submit';
      if (submit && (!command.text.isWellFormed() || command.text.trim() === '')) return;
      let basis = command.basis ?? (submit ? latest.basis : undefined);
      if (basis === undefined) throw new Error('An Echo edit requires an observed basis.');
      if (basis !== latest.basis) throw new Error('Echo pilot refused a stale or foreign draft basis.');
      // Leave one attempt for submission or a clear. A nonempty replacement can start
      // a new Echo session without inventing a synthetic edit for the old text.
      const local = latest.revision > 0n && latest.commitId === undefined;
      const rotate = local ? Buffer.byteLength(command.text) <= 256 * 1024 : latest.revision - revisionBase >= 255n;
      if (!submit && continuous && rotate && command.text && command.text !== latest.text) {
        const replacement = new PilotDraft();
        const initial = takeReading(replacement.read());
        if (initial.basis === undefined) {
          replacement.free();
          throw new Error('Missing initial Echo draft basis.');
        }
        retained = pilot;
        pilot = replacement;
        revisionBase = latest.revision;
        tickIndex = 0;
        basis = initial.basis;
      }
      let next: DraftChanged | undefined;
      let failed = false;
      try {
        const reading = submit
          ? pilot.submitPrompt(basis, command.text, command.clearDraft ?? command.text === latest.text)
          : pilot.replace(basis, command.text);
        if (!reading) return;
        next = takeReading(reading);
        if (next.revision + revisionBase === latest.revision) {
          next = undefined;
          return;
        }
        if (dropNext) {
          dropNext = false;
          next = Object.freeze({ ...takeReading(pilot.read()), recovered: true });
        }
      } catch (error) {
        failed = true;
        throw error;
      } finally {
        // A tick may survive a failed readback. Export that evidence, but
        // never let successful delivery reopen a potentially stopped pilot.
        publishing = true;
        try {
          publishTick(basis, next);
        } finally {
          publishing = false;
          if (failed || disposed) stopped = true;
        }
      }
      const accepted = Object.freeze({
        ...next, revision: next.revision + revisionBase,
        ...(submit && next.commitId && next.text === command.text ? { submittedFrom: basis } : {}),
      });
      latest = accepted;
      releaseRetained();
      bus.emit(accepted);
      if (!submit) return;
      if (!accepted.commitId || !accepted.basis) throw new Error('Missing Echo submission receipt.');
      return { type: 'prompt.submitted', text: command.text, commitId: accepted.commitId, basis: accepted.basis };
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
      if (disposed) return;
      disposed = true;
      stopped = true;
      inspection?.dispose();
      releaseRetained();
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
    && 'openInspection' in prototype && typeof prototype.openInspection === 'function'
    && 'submitPrompt' in prototype && typeof prototype.submitPrompt === 'function'
    && 'free' in prototype && typeof prototype.free === 'function';
}
