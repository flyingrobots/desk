import type { AgentProfile } from '../agents.js';

export function agentColor(id: string | undefined, profiles?: readonly AgentProfile[]): 'accent' | 'success' | undefined {
  if (id === undefined) return undefined;
  const profile = profiles?.find((p) => p.id === id);
  if (profile?.color !== undefined) return profile.color;
  if (id === 'codex') return 'accent';
  if (id === 'agy') return 'success';
  return undefined;
}
