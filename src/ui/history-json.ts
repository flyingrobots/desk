export interface JsonLine {
  readonly depth: number;
  readonly text: string;
}

/** Format a validated JSON line without re-encoding its numbers or string escapes. */
export function prettyHistoryJson(source: string): JsonLine[] {
  const lines: JsonLine[] = [];
  let depth = 0;
  let lineDepth = 0;
  let text = '';
  let previous = '';
  function flush(): void {
    if (text !== '') lines.push({ depth: lineDepth, text });
    text = '';
  }

  for (const [token] of source.matchAll(/"(?:[^"\\]|\\[\s\S])*"|[{}\[\],:]|[^\s{}\[\],:"]+/gu)) {
    const previousOpened = previous === '{' || previous === '[';
    if (token === '}' || token === ']') {
      if (!previousOpened) flush();
      depth -= 1;
    } else if (previousOpened) {
      flush();
    }
    if (text === '') lineDepth = depth;
    text += token === ':' ? ': ' : token;
    if (token === '{' || token === '[') depth += 1;
    if (token === ',') flush();
    previous = token;
  }
  flush();
  return lines;
}

/** Slice only the visible portion of a line and keep indentation outside retained text. */
export function historyJsonLine(line: JsonLine, offset: number, width: number): string {
  const indent = line.depth * 2;
  const start = Math.max(0, offset - indent);
  const character = line.text.charCodeAt(start);
  const aligned = character >= 0xdc00 && character <= 0xdfff ? start - 1 : start;
  return ' '.repeat(Math.min(width, Math.max(0, indent - offset))) + line.text.slice(aligned, aligned + width);
}
