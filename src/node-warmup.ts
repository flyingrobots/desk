import type { Agents } from './agents.js';
import type { RoomFact, Warmup } from './room-ledger.js';
import type { Speech } from './speech.js';

async function primeLocal(endpoint: string, model: string, signal: AbortSignal): Promise<void> {
  const response = await fetch(endpoint + '/chat/completions', {
    method: 'POST', redirect: 'error', headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ model, messages: [{ role: 'user', content: 'Hi' }], stream: false, max_tokens: 1 }),
    signal: AbortSignal.any([signal, AbortSignal.timeout(300_000)]),
  });
  if (!response.ok) {
    await response.body?.cancel();
    throw new Error('Local inference unavailable');
  }
  const value: unknown = await response.json();
  if (!value || typeof value !== 'object' || 'error' in value || !('choices' in value)
    || !Array.isArray(value.choices) || !value.choices.length) throw new Error('Missing local inference result');
}

// Live boot only. Replay consumes the recorded outcomes without invoking a provider.
// Subscribers entering from the title see the latest committed state per probe.
export function warmRoom(agents: Agents, speech: Speech, signal: AbortSignal) {
  const listeners = new Set<(fact: RoomFact) => void>();
  const latest = new Map<string, Warmup>();
  async function publish(fact: Warmup) {
    const committed = await agents.recordRoom?.(fact);
    if (committed?.kind !== 'warmup' || committed.id !== fact.id || committed.state !== fact.state) {
      throw new Error('Missing startup receipt');
    }
    latest.set(committed.id, committed);
    for (const receive of listeners) receive(committed);
  }

  async function run(id: string, effect: () => Promise<void>) {
    if (signal.aborted) return;
    await publish({ kind: 'warmup', id, state: 'warming' });
    if (signal.aborted) return;
    const start = performance.now();
    let state: Warmup['state'] = 'ready';
    try { await effect(); } catch { state = 'failed'; }
    if (!signal.aborted) await publish({ kind: 'warmup', id, state, elapsedMs: Math.round(performance.now() - start) });
  }

  const tasks: Promise<void>[] = [];
  const warm = speech.warm?.bind(speech);
  if (agents.profiles.length && warm && speech.engines.includes('Kokoro')) {
    const first = agents.profiles.find(p => p.id === agents.defaultAgent) ?? agents.profiles[0];
    const voice = first?.voice ?? (first?.id === 'agy' ? 'af_heart' : 'am_michael');
    tasks.push(run('Kokoro', () => warm('Kokoro', signal, voice)));
  }
  const seen = new Set<string>();
  for (const profile of agents.profiles) {
    if (profile.transport !== 'openai') continue;
    const url = new URL(profile.baseUrl ?? 'http://127.0.0.1:1234/v1');
    if (!['127.0.0.1', '[::1]', 'localhost'].includes(url.hostname) || url.username || url.password) continue;
    const endpoint = url.href.replace(/\/+$/u, '');
    const model = profile.model ?? profile.models?.[0] ?? 'local-model';
    const key = JSON.stringify([endpoint, model]);
    if (seen.has(key)) continue;
    seen.add(key);
    tasks.push(run(profile.id, () => primeLocal(endpoint, model, signal)));
  }

  return {
    ...agents, warmed: Promise.allSettled(tasks),
    subscribeWarmup(receive: (fact: RoomFact) => void) {
      latest.forEach(fact => receive(fact));
      listeners.add(receive);
      return () => { listeners.delete(receive); };
    },
  };
}
