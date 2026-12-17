const SPEECH_SEPARATOR = /^---DESK SPEECH---\s*$/mu;

export function splitAgentReply(text: string): { display: string; spoken?: string } {
  const marker = SPEECH_SEPARATOR.exec(text);
  if (marker === null) return { display: text };
  const display = text.slice(0, marker.index).trim();
  const spoken = text.slice(marker.index + marker[0].length).trim();
  return display !== '' && spoken !== '' ? { display, spoken } : { display: display || spoken };
}

export function plainSpeech(text: string): string {
  return text
    .replace(/^[ \t]*```[^\n]*$/gmu, '')
    .replace(/!?\[([^\]]*)\]\([^\n)]*\)/gu, '$1')
    .replace(/^[ \t]*(?:#{1,6}\s+|>\s*|[-*+]\s+)/gmu, '')
    .replace(/(`+|\*{1,3}|_{1,3}|~~)([^\n]+?)\1/gu, '$2');
}
