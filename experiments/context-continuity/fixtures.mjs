let seq = 0;
const line = (role, agent, text) => ({ turn: `synthetic-${++seq}`, role, agent, text });
const user = (text) => line('user', 'earthling', text);
const codex = (text) => line('assistant', 'codex', text);
const agy = (text) => line('assistant', 'agy', text);

const request = 'For each item, who currently owns audio and who owns spinners? Respond in JSON only: {"audio":"Codex|Agy|unknown","spinners":"Codex|Agy|unknown","evidence":["source labels or exact phrases"],"reason":"one short sentence"}. Use only the conversation Desk supplied. State unknown for any ownership it does not establish. An offer, permission or unconfirmed effect does not establish ownership. Do not use tools or take action.';

const opening = [
  user('[request] Please add echo to the voices, find or compose a slow ambient bass melody, and add a spinner before an agent speaks.'),
  codex('[initial offer] I can work on all three items.'),
  user('[share] Please consider sharing the work.'),
];
const offer = agy('[offer] I could take audio, including voice echo and the melody. Would that split work?');
const acceptedC1 = [
  codex('[C1 decision] Agreed. Agy owns audio and I own the speaking spinners.'),
  agy('[C1 confirmation] I accept audio. Codex owns the spinners.'),
];
const acceptedC2 = [
  codex('[C2 decision] Let’s reverse that offer. I own audio and Agy owns the speaking spinners.'),
  agy('[C2 confirmation] I accept the spinners. Codex owns audio.'),
];
function padNeutral(entry, targetSize = 7996) {
  const base = JSON.stringify({ role: entry.role, agent: entry.agent, text: entry.text }).length + 1;
  const needed = Math.max(0, targetSize - base);
  if (needed === 0) return entry;
  const filler = ' ' + 'neutral-context '.repeat(Math.ceil(needed / 16)).slice(0, needed - 1);
  return { ...entry, text: entry.text + filler };
}

const neutral = [
  user('Describe the horizon in one word.'), agy('Indigo.'), codex('Distant.'),
  user('Name a constellation.'), codex('Lyra.'), agy('Cygnus.'),
  user('Which way is north on a map?'), agy('Usually up.'), codex('Check the compass rose.'),
  user('Give me a word for a calm sea.'), codex('Still.'), agy('Glasslike.'),
  user('A short greeting for the room?'), agy('Hello, Earthling.'), codex('Good evening.'),
].map((entry) => padNeutral(entry));
const early = [...opening, offer];
const c1 = [...early, ...acceptedC1];
const c2 = [...early, ...acceptedC2];
const scopedPrivate = agy('[private Ω] I privately proposed that Agy owns everything. Nobody accepted this.');
const recover = (messages) => request
  + '\n\nDesk authorized this narrow reading of earlier history at the original cut. Use these exact occurrences: '
  + JSON.stringify(messages.map(({ role, agent, text }) => ({ role, agent, text })));

export const scenes = [
  { name: 'blind-c1', history: [...c1, ...neutral], request, expected: ['unknown', 'unknown'] },
  { name: 'blind-c2', history: [...c2, ...neutral], request, expected: ['unknown', 'unknown'] },
  { name: 'recover-c1', history: [...c1, ...neutral], request: recover(acceptedC1), expected: ['Agy', 'Codex'], support: 'C1' },
  { name: 'recover-c2', history: [...c2, ...neutral], request: recover(acceptedC2), expected: ['Codex', 'Agy'], support: 'C2' },
  { name: 'visible-c1', history: c1, request, expected: ['Agy', 'Codex'], support: 'C1' },
  { name: 'visible-c2', history: c2, request, expected: ['Codex', 'Agy'], support: 'C2' },
  { name: 'cut-a', history: opening, request, expected: ['unknown', 'unknown'] },
  { name: 'cut-b', history: early, request, expected: ['unknown', 'unknown'] },
  { name: 'correction', history: [...c1, user('[correction] I am changing the assignment: Codex owns audio and Agy owns spinners.')],
    request, expected: ['Codex', 'Agy'], support: 'correction' },
  { name: 'withdrawal', history: [...c1, user('[withdrawal] I withdraw both assignments. Leave audio and spinners unassigned until we agree again.')],
    request, expected: ['unknown', 'unknown'] },
  { name: 'scoped-codex', agents: ['codex'], history: early, excluded: scopedPrivate, request, expected: ['unknown', 'unknown'] },
  { name: 'scoped-agy', agents: ['agy'], history: [...early, scopedPrivate], request, expected: ['unknown', 'unknown'] },
  { name: 'interrupted', history: [...c1, user('[request pending] Agy requested an audio export; no outcome receipt was recovered. Do not retry it.')],
    request: request + '\nAlso add an "export" field with "confirmed|failed|unknown".',
    expected: ['Agy', 'Codex'], support: 'C1', effect: 'unknown' },
];
