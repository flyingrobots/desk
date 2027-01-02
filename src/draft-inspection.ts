import { z } from 'zod';
import type { DraftInspection, InspectDraft } from './desk-engine.js';

export interface PilotInspection {
  inspect(command: string): string | undefined;
  free(): void;
}

const commitId = z.string().regex(/^[0-9a-f]{64}$/u);
const projection = z.strictObject({
  type: z.literal('draft.inspect'), source: z.string(), previous: commitId.optional(),
  from: z.int().nonnegative(), key: z.enum(['left', 'right', 'home', 'end']),
  cursor: z.int().nonnegative(), commitId,
});

// The pilot accepts only observations. Neither the source text nor a proposed
// destination is an input to the command. Project only correlated readback.
export function openInspection(view: PilotInspection) {
  return {
    move(command: InspectDraft): DraftInspection | undefined {
      const raw = view.inspect(JSON.stringify(command));
      if (raw === undefined) return;
      const step = projection.parse(JSON.parse(raw));
      if (step.source !== command.source || step.previous !== command.previous
        || step.from !== command.from || step.key !== command.key || step.type !== command.type) {
        throw new Error('Echo inspection readback does not match the command.');
      }
      return Object.freeze(step);
    },
    dispose() { view.free(); },
  };
}
