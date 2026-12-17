/** Translate extended keyboard encodings that Bijou's raw parser does not yet recognize. */
export function normalizeDeskKeys(raw: string): string {
  return raw.replace(/\x1b\[(?:(27);(\d+);(\d+)~|(\d+)(?:;(\d+))?u)/gu,
    (sequence, xterm: string | undefined, xtermMods: string | undefined, xtermCode: string | undefined,
      kittyCode: string | undefined, kittyMods: string | undefined) => {
      const code = Number(xterm ? xtermCode : kittyCode);
      const modifiers = Number((xterm ? xtermMods : kittyMods) ?? 1);
      if (code === 13 && modifiers === 2) return '\x0f'; // Bijou decodes this as Ctrl+O.
      if (code === 13 && modifiers === 1) return '\r';
      if (code === 27 && modifiers === 1) return '\x1b';
      if (code === 127 && modifiers === 1) return '\x7f';
      if (code === 9 && modifiers === 1) return '\t';
      if (modifiers === 5 && code >= 97 && code <= 122) return String.fromCharCode(code - 96);
      if (code >= 32 && code <= 126 && (modifiers === 1 || modifiers === 2)) {
        const character = String.fromCharCode(code);
        return modifiers === 2 ? character.toUpperCase() : character;
      }
      return sequence;
    });
}
