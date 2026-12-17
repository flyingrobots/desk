/** Translate extended keyboard encodings that Bijou's raw parser does not yet recognize. */
export function normalizeDeskKeys(raw: string): string {
  return raw.replace(/\x1b\[(?:(27);(\d+);(\d+)~|(\d+)(?:;(\d+))?u)/gu,
    (sequence, xterm: string | undefined, xtermMods: string | undefined, xtermCode: string | undefined,
      kittyCode: string | undefined, kittyMods: string | undefined) => {
      const code = Number(xterm ? xtermCode : kittyCode);
      const modifiers = Number((xterm ? xtermMods : kittyMods) ?? 1);
      if (code === 96 && modifiers === 2) return '~';
      if (code === 13 && modifiers === 2) return '\x0f'; // Bijou decodes this as Ctrl+O.
      if (code === 13 && modifiers === 1) return '\r';
      if (code === 27 && modifiers === 1) return '\x1b';
      if (code === 127 && modifiers === 1) return '\x7f';
      if (code === 9 && modifiers === 1) return '\t';
      if (code === 9 && modifiers === 2) return '\x1b[Z';
      if (modifiers === 5 && code >= 97 && code <= 122) return String.fromCharCode(code - 96);
      if (code >= 32 && code <= 126 && (modifiers === 1 || modifiers === 2)) {
        const character = String.fromCharCode(code);
        return modifiers === 2 ? character.toUpperCase() : character;
      }
      return sequence;
    });
}

/** Keep an incomplete SGR mouse report until the terminal supplies its final byte. */
export function createDeskInputNormalizer(): (raw: string) => string {
  let pending = '';
  return (raw) => {
    const input = pending + raw;
    // A lone Escape must still reach Desk immediately. Buffer only after the SGR mouse prefix.
    const partial = /\x1b\[<[\d;]{0,31}$/u.exec(input);
    pending = partial?.[0] ?? '';
    return normalizeDeskKeys(partial === null ? input : input.slice(0, partial.index));
  };
}

const PASTE_START = '\x1b[200~';
const PASTE_END = '\x1b[201~';

export type ReadPaste = (paste: (text: string) => void) => { dispose(): void };

/** Route bracketed paste around the key parser, including packets split across reads. */
export function createDeskPasteReader(key: (text: string) => void, paste: (text: string) => void) {
  let pending = '';
  let pasted: string[] | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;

  function emitPaste(text: string): void {
    paste(text.replace(/\r\n?/gu, '\n').replace(/[\p{Cc}\p{Bidi_Control}]/gu,
      (character) => character === '\n' || character === '\t' ? character : ''));
  }

  function write(raw: string): void {
    if (timer !== undefined) clearTimeout(timer);
    timer = undefined;
    let data = pending + raw;
    pending = '';
    while (data !== '') {
      const marker = pasted === undefined ? PASTE_START : PASTE_END;
      const boundary = data.indexOf(marker);
      if (boundary >= 0) {
        const text = data.slice(0, boundary);
        if (pasted === undefined) {
          if (text !== '') key(text);
          pasted = [];
        } else {
          emitPaste(pasted.join('') + text);
          pasted = undefined;
        }
        data = data.slice(boundary + marker.length);
        continue;
      }
      let split = data.length;
      const escape = data.lastIndexOf('\x1b');
      if (escape >= 0 && marker.startsWith(data.slice(escape))) {
        pending = data.slice(escape);
        split = escape;
        if (pasted === undefined) {
          timer = setTimeout(() => {
            const text = pending;
            pending = '';
            timer = undefined;
            if (text !== '') key(text);
          }, 18);
        }
      }
      const text = data.slice(0, split);
      if (pasted !== undefined) pasted.push(text);
      else if (/[\r\n]/u.test(text) && /[^\s]/u.test(text) && !/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f-\u009f]/u.test(text)) emitPaste(text);
      else if (text !== '') key(text);
      return;
    }
  }

  return {
    write,
    dispose() {
      if (timer !== undefined) clearTimeout(timer);
      pending = '';
      pasted = undefined;
    },
  };
}
