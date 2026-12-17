const MAX_CHUNK = 150;

export function speechChunks(text: string): string[] {
  const chunks: string[] = [];
  for (const { segment } of new Intl.Segmenter(undefined, { granularity: 'sentence' }).segment(text)) {
    let chunk = '';
    for (const word of segment.trim().split(/\s+/u)) {
      if (chunk !== '' && chunk.length + word.length + 1 > MAX_CHUNK) {
        chunks.push(chunk);
        chunk = '';
      }
      if (word !== '') chunk = chunk === '' ? word : chunk + ' ' + word;
    }
    if (chunk !== '') chunks.push(chunk);
  }
  return chunks;
}
