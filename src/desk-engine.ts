import { createEventBus } from '@flyingrobots/bijou-tui';

export interface DraftChanged {
  readonly type: 'draft.changed';
  readonly text: string;
  readonly revision: bigint;
  readonly basis?: string | undefined;
  readonly commitId?: string | undefined;
  readonly recovered?: true;
}

export interface PromptSubmitted {
  readonly type: 'prompt.submitted';
  readonly commitId?: string;
  readonly basis?: string;
  readonly text: string;
}

export type DeskCommand =
  | { readonly type: 'draft.replace'; readonly text: string; readonly basis?: string | undefined }
  | {
    readonly type: 'prompt.submit';
    readonly text: string;
    readonly basis?: string | undefined;
    /** Set false for queued messages, even if the live draft has identical text. */
    readonly clearDraft?: boolean;
    /** Exact leading address removed during routing, checked against the active draft. */
    readonly addressPrefix?: string;
  };

export interface InspectDraft {
  readonly type: 'draft.inspect';
  readonly source: string;
  readonly previous?: string | undefined;
  readonly from: number;
  readonly key: 'left' | 'right' | 'home' | 'end';
}

export interface DraftInspection extends InspectDraft {
  readonly cursor: number;
  readonly commitId: string;
}

export interface DeskEngine {
  /** Read-only recovery has a separate view graph and no room authority. */
  inspect?(command: InspectDraft): DraftInspection | undefined;
  /** The engine can no longer confirm edits or submissions in this session. */
  readonly unavailable?: boolean;
  dispatch(command: DeskCommand): PromptSubmitted | undefined;
  subscribeToDraft(handler: (event: DraftChanged) => void): { dispose(): void };
}

interface WasmDraftEvent {
  readonly text: string;
  readonly revision: bigint;
  free(): void;
}

export interface WasmDeskCore {
  dispatchReplaceDraft(text: string): void;
  submitPrompt(text: string): string | undefined;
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
          return undefined;
        case 'prompt.submit': {
          const text = core.submitPrompt(command.text);
          return text === undefined ? undefined : { type: 'prompt.submitted', text };
        }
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
