import { segmentGraphemes } from '@flyingrobots/bijou';
import type { DeskEngine, DraftChanged, DraftInspection, InspectDraft } from './desk-engine.js';

// Inputs and positions are UTF-16 offsets into one immutable draft. Only the
// inspection worldline advances. Its atoms contain no copy of the draft text.
export function inspectPosition(
  text: string, from: number, key: InspectDraft['key'], initial = false,
): number | undefined {
  if (!Number.isSafeInteger(from) || from < 0 || from > text.length) return;
  let start = 0;
  let left = 0;
  let right = text.length;
  for (const part of segmentGraphemes(text)) {
    if (start >= from) {
      right = start + part.length;
      break;
    }
    left = start;
    start += part.length;
  }
  if (start !== from) {
    // Inserting before a combining mark can join the two sides of the
    // original cursor. Only the observed editor offset may be interior.
    const splitsSurrogatePair = (text.codePointAt(from - 1) ?? 0) > 0xffff;
    if (!initial || splitsSurrogatePair) return;
    right = start;
    from = left;
  }
  switch (key) {
    case 'left': return left;
    case 'right': return right;
    case 'home': return text.slice(0, from).lastIndexOf('\n') + 1;
    case 'end': {
      const end = text.indexOf('\n', from);
      if (end < 0) return text.length;
      return end > 0 && text[end - 1] === '\r' ? end - 1 : end;
    }
  }
}

export function openInspection(source: DraftChanged, view: DeskEngine & { dispose(): void }) {
  let cut: DraftChanged;
  const subscription = view.subscribeToDraft(event => { cut = event; });
  let latest: DraftInspection | undefined;
  return {
    move(command: InspectDraft): DraftInspection | undefined {
      const { type, source: basis, previous, from, key } = command;
      if (type !== 'draft.inspect' || !basis || basis !== source.basis || previous !== latest?.commitId
        || (latest && latest.cursor !== from) || view.unavailable) return;
      const cursor = inspectPosition(source.text, from, key, latest === undefined);
      if (cursor === undefined) return;
      const step = { type, source: basis, previous, from, key, cursor };
      const text = JSON.stringify({ version: 1, actor: 'human:local', ...step });
      const before = cut;
      view.dispatch({ type: 'draft.replace', text, basis: before.basis });
      if (cut === before || !cut.commitId || cut.text !== text || !cut.basis) return;
      latest = Object.freeze({ ...step, commitId: cut.commitId });
      return latest;
    },
    dispose() {
      subscription.dispose();
      view.dispose();
    },
  };
}
