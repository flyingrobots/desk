import { createHash } from 'node:crypto';
import type { AgentProfile } from './agents.js';

export type KittenColor = 'accent' | 'success';
export type KittenShape = 'trefoil' | 'cinquefoil' | 'figure8';

export interface KittenIdentity {
  readonly id: string;
  readonly transport: 'cli' | 'openai';
  readonly baseUrl: string;
  readonly model: string;
  readonly voice: string;
  readonly color: KittenColor;
  readonly shape: KittenShape;
  readonly mesh: string;
}

export function defaultKittenVoice(id: string): string {
  return id === 'agy' ? 'af_heart' : 'am_michael';
}

export function defaultKittenColor(id: string): KittenColor {
  return id === 'agy' ? 'success' : 'accent';
}

export function defaultKittenShape(id: string): KittenShape {
  if (id === 'codex') return 'trefoil';
  if (id === 'agy') return 'cinquefoil';
  return 'figure8';
}

export function kittenIdentity(profile: AgentProfile): KittenIdentity {
  return {
    id: profile.id,
    transport: profile.transport ?? 'cli',
    baseUrl: profile.baseUrl ?? '',
    model: profile.model ?? profile.models?.[0] ?? '',
    voice: profile.voice ?? defaultKittenVoice(profile.id),
    color: profile.color ?? defaultKittenColor(profile.id),
    shape: profile.shape ?? defaultKittenShape(profile.id),
    mesh: profile.mesh ?? '',
  };
}

export function kittenIdentityDigest(identity: KittenIdentity): string {
  return createHash('sha256').update(JSON.stringify(identity)).digest('hex');
}

export interface WarpKittenStore {
  read(): Promise<{ files: { path: string; revision: number; source: string }[] }>;
  transact(agent: string, ops: unknown[], invocation: string): Promise<unknown>;
}

/**
 * Persists each configured Kitten's permanent identity into the Desk Project's WARP graph.
 */
export async function syncKittensToWarp(
  profiles: readonly AgentProfile[],
  store: WarpKittenStore,
  invocation: string,
  signal?: AbortSignal,
): Promise<void> {
  if (profiles.length === 0 || signal?.aborted) return;
  const project = await store.read();
  if (signal?.aborted) return;
  const existing = new Map(project.files.map((f) => [f.path, f]));
  const ops: unknown[] = [];

  for (const profile of profiles) {
    const identity = kittenIdentity(profile);
    const digest = kittenIdentityDigest(identity);
    const path = `kittens/${identity.id}.json`;
    const payload = JSON.stringify({ ...identity, digest }, null, 2);
    const current = existing.get(path);
    if (current === undefined) {
      ops.push({ op: 'create', path, text: payload });
    } else if (current.source !== payload) {
      ops.push({ op: 'replace', path, revision: current.revision, text: payload });
    }
  }

  // Configuration belongs to Desk. Profile order cannot confer replacement authority.
  for (let offset = 0; offset < ops.length; offset += 16) {
    if (signal?.aborted) return;
    await store.transact('desk', ops.slice(offset, offset + 16), invocation);
  }
}
