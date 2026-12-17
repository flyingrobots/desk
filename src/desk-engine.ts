import { createEventBus } from '@flyingrobots/bijou-tui';

export interface DraftChanged {
  readonly type: 'draft.changed';
  readonly text: string;
  readonly revision: bigint;
  readonly basis?: string | undefined;
  readonly commitId?: string | undefined;
  readonly recovered?: true;
}

export interface DeskCommand {
  readonly type: 'draft.replace';
  readonly text: string;
  readonly basis?: string | undefined;
}

export interface DeskEngine {
  dispatch(command: DeskCommand): void;
  subscribeToDraft(handler: (event: DraftChanged) => void): { dispose(): void };
}

interface WasmDraftEvent {
  readonly text: string;
  readonly revision: bigint;
  free(): void;
}

export interface WasmDeskCore {
  dispatchReplaceDraft(text: string): void;
  nextEvent(): WasmDraftEvent | undefined;
  free(): void;
}

export function createDeskEngine(core: WasmDeskCore): DeskEngine & { dispose(): void } {
  const bus = createEventBus<DraftChanged>();
  let latest: DraftChanged | undefined;
  let draining = false;

  function drainEvents(): void {
    if (draining) return;
    draining = true;
    try {
      for (let event = core.nextEvent(); event !== undefined; event = core.nextEvent()) {
        try {
          latest = Object.freeze({ type: 'draft.changed', text: event.text, revision: event.revision });
        } finally {
          event.free();
        }
        bus.emit(latest);
      }
    } finally {
      draining = false;
    }
  }

  drainEvents();
  return {
    dispatch(command) {
      switch (command.type) {
        case 'draft.replace':
          core.dispatchReplaceDraft(command.text);
          drainEvents();
          break;
      }
    },
    subscribeToDraft(handler) {
      const subscription = bus.on((event) => {
        if (event.type === 'draft.changed') handler(event);
      });
      try {
        if (latest !== undefined) handler(latest);
      } catch (error) {
        subscription.dispose();
        throw error;
      }
      return subscription;
    },
    dispose: () => bus.dispose(),
  };
}
