import type { AgentProfile } from './agents.js';

export interface ContextSource {
  readonly line: number;
  readonly turn: string;
  readonly role: 'user' | 'assistant';
  readonly agent: string;
}

export interface FrozenContext {
  readonly prefix: Buffer;
  readonly totalMessages: number;
  readonly recent: readonly ContextSource[];
}

export interface InvocationAttempt {
  readonly id: string;
  readonly turn: string;
  readonly profile: AgentProfile;
  readonly prompt: Buffer;
  readonly context: FrozenContext;
}

export interface InvocationObserver {
  stdout(bytes: Buffer): void;
  stderr(bytes: Buffer): void;
  ended(result: { code: number | null; signal: NodeJS.Signals | null; failure?: string | undefined }): void;
}

/** Explicit, host-owned instrumentation. Desk has no recorder unless one is injected. */
export type CaptureInvocation = (attempt: InvocationAttempt) => InvocationObserver;
