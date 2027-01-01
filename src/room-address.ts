// Only vocatives affect the floor. A name in ordinary prose is not a command.
const request = /^(?:please|what|where|when|why|who|which|how|are|do|did|does|will|would|can|could|should|any|your|you|tell|say|show|help|give|take|explain|answer|reply|speak|play|check|compare|weigh|jump|chime|go|hello|hi|hey|try|share|thoughts|write|read|look|respond|it's|it’s)\b/iu;
const call = /^(?:(?:hey|hi|hello|ok(?:ay)?|come on)[,!\s]+)?([a-z0-9][a-z0-9_-]*)(?=$|[\s,:!?])/iu;
const separator = /^[\s,:!?]+/u;

export function resolveAddress(rawText: string, agentIds: readonly string[], previous?: string) {
  const roster = agentIds.map(id => id.toLowerCase());
  const mentions: string[] = [];
  const targets = (id: string): string[] => {
    if (roster.includes(id)) return [id];
    if (id === 'both') return roster.slice(0, 2);
    if (id === 'all' || id === 'everyone') return roster;
    return [];
  };
  const add = (names: readonly string[]) => {
    for (const name of names) if (!mentions.includes(name)) mentions.push(name);
  };
  let rest = rawText;
  let unknownPrefix: string | undefined;
  while (true) {
    const at = /^\s*@([a-z0-9][a-z0-9_-]*)(?=$|[\s,:!?])/iu.exec(rest);
    if (!at) break;
    const id = at[1]!.toLowerCase();
    const names = targets(id);
    if (!names.length) {
      if (id !== 'earthling' && !mentions.length) {
        unknownPrefix = id;
        rest = rest.slice(at[0].length).replace(separator, '');
      }
      break;
    }
    add(names);
    rest = rest.slice(at[0].length).replace(separator, '');
  }

  if (!mentions.length && !unknownPrefix) {
    let words = rest.trimStart();
    const names: string[] = [];
    let joinedName = false;
    while (words) {
      const match = call.exec(words);
      if (!match) break;
      const id = match[1]!.toLowerCase();
      const group = targets(id);
      if (!group.length) break;
      const tail = words.slice(match[0].length);
      const punctuated = /^[,:!?]/u.test(tail);
      const after = tail.replace(separator, '');
      const pair = id === 'both' && /^of you\b/iu.test(after);
      const joined = /^(?:and|&)\s+/iu.exec(after);
      const next = after.slice(joined?.[0].length ?? 0);
      const another = call.exec(next);
      const continued = (joined || punctuated) && another && targets(another[1]!.toLowerCase()).length > 0
        && !/^\s+(?:said|says|told|thinks|was|has|seems)\b/iu.test(next.slice(another[0].length));
      if (!punctuated && !continued && !pair && !joinedName && !request.test(after) && match[0] === match[1]) break;
      names.push(...group);
      words = pair ? after.replace(/^of you[\s,:!?]*/iu, '') : after;
      if (!continued) break;
      joinedName = !!joined;
      words = next;
    }
    if (names.length && words.trim()) {
      add(names);
      rest = words;
    }
  }
  if (!unknownPrefix) {
    const inline = /(?:^|[^\p{L}\p{N}_@])@([a-z0-9][a-z0-9_-]*)(?![\p{L}\p{N}_-])|\bcome on[,\s]+([a-z0-9][a-z0-9_-]*)\b/giu;
    for (const m of rest.matchAll(inline)) add(targets((m[1] ?? m[2] ?? '').toLowerCase()));
    if (!mentions.length && /\b(?:can|could|would|will|let|ask|want to hear from|what about|how about)\s+(?:the )?(?:other (?:agents|kittens|two)|others)\b/iu.test(rest)) {
      add(roster.filter(id => id !== previous?.toLowerCase()));
    }
  }
  return { prompt: rest, mentions, ...(unknownPrefix ? { unknownPrefix } : {}) };
}
