import type { Collaboration } from './project.js';
export const TOOL_NAME = /^[a-z][a-z0-9-]{0,31}$/u;
export const TOOL_TIMINGS = ['immediate', 'before_reply', 'after_reply'] as const;
export const RELEASE_HASH = /^[a-f0-9]{64}$/u;
export const BYTE_HEX = /^(?:[a-fA-F0-9]{2}){0,16384}$/u;

export type ToolRequest =
  | { readonly kind: 'create'; readonly name: string; readonly goal: string }
  | { readonly kind: 'use'; readonly goal: string };

export function toolRequest(prompt: string): ToolRequest | undefined {
  const create = /^\/tool create ([a-z][a-z0-9-]{0,31})\s+(\S[\s\S]*)$/u.exec(prompt);
  if (create?.[1] !== undefined && create[2] !== undefined) {
    return { kind: 'create', name: create[1], goal: create[2] };
  }
  const use = /^\/tool use\s+(\S[\s\S]*)$/u.exec(prompt);
  return use?.[1] === undefined ? undefined : { kind: 'use', goal: use[1] };
}

export function isToolCommand(prompt: string): boolean {
  return /^\/tools?(?:\s|$)/u.test(prompt);
}

export const TOOL_HELP = 'Ask an agent to solve a problem in chat. F6 lists shared tools. Optional commands: @agent /tool create <name> <goal> or @agent /tool use <request>.';

export function object(value: unknown): Record<string, unknown> | undefined {
  return typeof value === 'object' && value !== null && !Array.isArray(value) ? value as Record<string, unknown> : undefined;
}

export type AgentToolCall = Collaboration
  | { action: 'publish'; name: string; revision: number; target: string; summary: string; input?: unknown }
  | { action: 'use'; name: string; input: unknown }
  | { action: 'create'; name: string; summary: string; source: string; input?: unknown }
  | { action: 'use'; name: string; bytesHex: string }
  | { action: 'create'; name: string; summary: string; expression: string; bytesHex?: string };

export function parseToolCall(text: string): AgentToolCall {
  const invalid = new Error('Invalid Desk tool call. Expected one structured tool or project action.');
  if (text.length > 96_000) throw invalid;
  let request: Record<string, unknown> | undefined;
  try { request = object(JSON.parse(text)); } catch { throw invalid; }
  if (!request) throw invalid;
  const { action, name, bytesHex, summary, expression, source, input } = request;
  const fields = Object.keys(request).length;
  if (typeof name !== 'string' || !TOOL_NAME.test(name)) throw invalid;
  const { revision, target, line, text: comment } = request;
  if (typeof revision === 'number' && Number.isSafeInteger(revision) && revision > 0) {
    if (action === 'fork' && fields === 4 && typeof target === 'string' && TOOL_NAME.test(target)) return { action, name, revision, target };
    if (action === 'edit' && fields === 4 && typeof source === 'string') return { action, name, revision, source };
    if (action === 'comment' && fields === 5 && typeof line === 'number' && typeof comment === 'string') {
      return { action, name, revision, line, text: comment };
    }
    if (action === 'publish' && fields === (input === undefined ? 5 : 6) && typeof target === 'string'
      && TOOL_NAME.test(target) && typeof summary === 'string') return { action, name, revision, target, summary, input };
  }
  if (action === 'use' && fields === 3 && input !== undefined) return { action, name, input };
  if (action === 'create' && typeof source === 'string' && typeof summary === 'string'
    && fields === (input === undefined ? 4 : 5)) {
    return { action, name, summary, source, ...(input === undefined ? {} : { input }) };
  }
  if (bytesHex !== undefined && (typeof bytesHex !== 'string' || !BYTE_HEX.test(bytesHex))) throw invalid;
  if (action === 'use' && fields === 3 && bytesHex !== undefined) return { action, name, bytesHex };
  if (action !== 'create' || fields !== (bytesHex === undefined ? 4 : 5)
    || typeof summary !== 'string' || typeof expression !== 'string') throw invalid;
  return { action, name, summary, expression, ...(bytesHex === undefined ? {} : { bytesHex }) };
}

/** Keep the agent-authored expression in the fixed pure byte-predicate scaffold. */
export function authorSource(expression: string): string {
  const predicate = expression.trim();
  const tokens = predicate.match(/isUtf8|bytes|true|false|&&|\|\||==|!=|!|\(|\)| /gu);
  if (predicate.length === 0 || predicate.length > 512 || tokens?.join('') !== predicate) {
    throw new Error('Ambyte predicate must use the advertised byte-test expression syntax.');
  }
  return `package jedit.text.replace_range@1;
use lawpack jedit.text@1 digest "sha256:f385072314ea57af5b66cad9eb4119b51e456df2050ea0c9a6302c7693212dc1" as text;
fn predicate(bytes: Bytes<max=1048576>) -> Bool {
  return if (${predicate}) then true else false;
}
type Input = { bytes: Bytes<max=1048576>, };
type Output = { valid: Bool, };
intent replaceRange(input: Input) returns Output
 profile text.replaceRange basis none budget <= text.replaceRangeBudget {
 let valid = predicate(input.bytes);
 return { valid };
}
`;
}
