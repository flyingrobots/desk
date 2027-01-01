import type { AgentProfile } from './agents.js';
import { resolveAddress } from './room-address.js';

export const recognizers = ['Parakeet', 'Whisper'] as const;
export type Recognizer = typeof recognizers[number];
export type Progress = { phase: 'loading' | 'opening' | 'transcribing' } | { phase: 'listening'; level: number };
export type DictationEvent = Progress | { text: string; paused?: boolean } | { error: string };

export interface Dictation {
  start(model: Recognizer, receive: (event: DictationEvent) => void, autoSend: boolean, names?: readonly string[]): void;
  finish(): void;
  cancel(): void;
}

export function microphoneLabel(name: Recognizer, state: Progress): string {
  switch (state.phase) {
    case 'loading': return 'Starting ' + name + '… · Esc cancel';
    case 'opening': return 'Opening microphone on the Desk host… · Esc cancel';
    case 'transcribing': return name + ' transcribing… · Esc cancel';
    case 'listening': {
      const bars = Math.round(Math.sqrt(state.level) * 10);
      return '● MIC ' + '▰'.repeat(bars) + '▱'.repeat(10 - bars) + '  Ctrl+D finish · Esc cancel';
    }
  }
}

export function insertSpeech(text: string, cursor: number, words: string): string {
  const left = text.slice(0, cursor);
  const right = text.slice(cursor);
  const before = /[\p{L}\p{N}.,!?]$/u.test(left) && !/^[.,!?]/u.test(words) ? ' ' : '';
  const after = /^[\p{L}\p{N}]/u.test(right) ? ' ' : '';
  return before + words + after;
}

// Keep free-form dictation verbatim. Only repair the name in a direct address.
export function resolveSpokenAddress(text: string, profiles: readonly AgentProfile[]): string {
  const ids = profiles.map(profile => profile.id);
  const aliases = profiles.flatMap(p => (p.pronunciationAliases ?? []).map(alias => ({ alias: alias.toLowerCase(), id: p.id })));
  if (ids.includes('grok') && !ids.includes('groc') && !aliases.some(a => a.alias === 'groc')) {
    aliases.push({ alias: 'groc', id: 'grok' });
  }
  const greeting = /^(?:(?:hey|hi|hello|ok(?:ay)?|come on)[,!\s]+)?/iu.exec(text)?.[0] ?? '';
  const words = text.slice(greeting.length);
  for (const { alias, id } of aliases.sort((a, b) => b.alias.length - a.alias.length)) {
    if (words.slice(0, alias.length).toLowerCase() !== alias) continue;
    const tail = words.slice(alias.length);
    if (!/^[\s,:!?]/u.test(tail)) continue;
    const repaired = greeting + id + tail;
    if (resolveAddress(repaired, ids).mentions[0] === id) return repaired;
  }
  return text;
}
