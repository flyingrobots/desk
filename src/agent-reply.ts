import { speechPrefix } from './studio-bridge.js';

const SPEECH_SEPARATOR = /^---DESK SPEECH---\s*$/mu;

export function splitAgentReply(text: string): { display: string; spoken?: string } {
  const marker = SPEECH_SEPARATOR.exec(text);
  if (marker === null) return { display: text };
  const display = text.slice(0, marker.index).trim();
  const spoken = text.slice(marker.index + marker[0].length).trim();
  return display !== '' && spoken !== '' ? { display, spoken } : { display: display || spoken };
}

export function plainSpeech(text: string): string {
  return speechPrefix(text)
    .replace(/^[ \t]*```[^\n]*$/gmu, '')
    .replace(/!?\[([^\]]*)\]\([^\n)]*\)/gu, '$1')
    .replace(/^[ \t]*(?:#{1,6}\s+|>\s*|[-*+]\s+)/gmu, '')
    .replace(/(`+|\*{1,3}|_{1,3}|~~)([^\n]+?)\1/gu, '$2');
}

// Only the conversational prefix can be presented before final validation.
export function previewReply(raw: string): string {
  const text = raw.trimStart();
  const controls = ['DESK_', '[PASS]', '<think>'];
  if (controls.some(token => token.startsWith(text) || text.startsWith(token))) return '';
  return speechPrefix(text).split(/^[ \t]*---DESK SPEECH---/mu, 1)[0]?.trimEnd() ?? '';
}

export class SentenceQueue {
  private tail = Promise.resolve();
  private queued = '';
  private length = 0;
  private failed = false;

  constructor(
    readonly id: number,
    readonly signal: AbortSignal,
    private readonly speak: (text: string, fraction: (progress: number) => number) => Promise<void>,
  ) {}

  append(display: string, final = false): void {
    this.length = display.length;
    if (!display.startsWith(this.queued)) return;
    const start = this.queued.length;
    const rest = display.slice(start);
    const part = final ? rest : /^[\s\S]*[.!?…。！？]["”’)*_\x60]*(?=\s|$)/u.exec(rest)?.[0];
    if (!part) return;
    // Keep offsets in display text so Markdown removal cannot shift later sentences.
    this.queued += part;
    const text = plainSpeech(part).trim();
    if (!text) return;
    this.tail = this.tail.then(async () => {
      if (this.signal.aborted || this.failed) return;
      try {
        await this.speak(text, progress => (start + progress * part.length) / Math.max(1, this.length));
      } catch {
        if (!this.signal.aborted) this.failed = true;
      }
    });
  }

  finish(display: string, spoken?: string): Promise<void> {
    if (this.signal.aborted) return Promise.resolve();
    if (!this.queued) {
      const words = plainSpeech(spoken ?? display).trim();
      return words ? this.speak(words, progress => progress) : Promise.resolve();
    }
    this.append(speechPrefix(display), true);
    return this.tail.then(() => {
      if (this.failed) throw new Error('Speech playback failed');
    });
  }
}
