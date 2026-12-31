export const recognizers = ['Parakeet', 'Whisper'] as const;
export type Recognizer = typeof recognizers[number];
export type Progress = { phase: 'loading' | 'opening' | 'transcribing' } | { phase: 'listening'; level: number };
export type DictationEvent = Progress | { text: string; paused?: boolean } | { error: string };

export interface Dictation {
  start(model: Recognizer, receive: (event: DictationEvent) => void, autoSend: boolean): void;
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
