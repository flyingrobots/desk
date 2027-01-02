import { z } from 'zod';
import { parseWireJson } from './agent-wire-json.js';
import { studioReply, type StudioReply } from './studio-bridge.js';
import { TOOL_NAME, TOOL_TIMINGS } from './pure-tool-protocol.js';

export const MAX_AGENT_TURN_BYTES = 96_000;
export const MAX_LINE_BYTES = 16_384;
export const MAX_RECORDS = 64;
export const MAX_REPLY_UNITS = 8192;
export const MAX_BID_UNITS = 4096;
// A single JSONL record, including a possible CRLF. Budget for a
// byte-level tokenizer and leave room for per-token SSE envelopes on the wire.
const bidBytes = MAX_LINE_BYTES + 2;
export const BID_LIMITS = Object.freeze({
  version: 1,
  maxPromptBytes: 120_000,
  maxOutputBytes: bidBytes,
  maxTokens: bidBytes,
  maxWireBytes: bidBytes * 512,
});
export type BidLimits = typeof BID_LIMITS;

export function validBidLimits(limits: BidLimits | undefined): boolean {
  return limits?.version === BID_LIMITS.version && limits.maxPromptBytes === BID_LIMITS.maxPromptBytes
    && limits.maxOutputBytes === BID_LIMITS.maxOutputBytes && limits.maxTokens === BID_LIMITS.maxTokens
    && limits.maxWireBytes === BID_LIMITS.maxWireBytes;
}

const text = (max: number) => z.string().max(max).regex(/\S/u);
const actor = z.string().regex(/^[a-z0-9][a-z0-9_-]{0,63}$/u);
const id = z.string().regex(/^[a-zA-Z0-9._:-]{1,128}$/u);
const ids = z.array(id).min(1).max(32);
const query = z.strictObject({ agent: actor.optional(), contains: text(256).optional() })
  .refine(value => value.agent !== undefined || value.contains !== undefined);
const context = z.literal('context');
const directive = z.union([
  z.strictObject({
    type: z.literal('reply'), display: text(MAX_REPLY_UNITS),
    spoken: text(MAX_REPLY_UNITS).optional(), subtitles: text(MAX_REPLY_UNITS).optional(),
  }),
  z.strictObject({ type: z.literal('bid'), score: z.int().min(1).max(10), reply: text(MAX_BID_UNITS) }),
  z.strictObject({ type: z.literal('pass') }),
  z.strictObject({ type: z.literal('tool'), name: z.string().regex(TOOL_NAME), args: z.record(z.string(), z.unknown()), when: z.enum(TOOL_TIMINGS) }),
  z.strictObject({ type: z.literal('handoff'), to: actor, reason: text(512) }),
  z.strictObject({ type: z.literal('message'), to: actor, body: text(4096) }),
  z.strictObject({ type: context, lookback: z.int().min(0).max(256).optional(), query: query.optional() })
    .refine(value => value.lookback !== undefined || value.query !== undefined),
  z.strictObject({ type: context, op: z.literal('eject'), ids, label: text(256) }),
  z.strictObject({ type: context, op: z.literal('fetch'), handle: id, purpose: text(512) }),
  z.strictObject({ type: context, op: z.literal('pin'), ids, turns: z.int().min(1).max(32) }),
]);

export type AgentDirective = z.infer<typeof directive>;
export type TimedTool = Extract<AgentDirective, { type: 'tool' }>;

export function invalidTurn(): Error {
  return new Error('Invalid Desk JSONL turn.');
}

function parseLine(line: string, preparation: boolean): AgentDirective {
  let value: unknown;
  try { value = parseWireJson(line); } catch { throw invalidTurn(); }
  // The old bid prompt requested {"score":0} or {"score":9,"reply":"..."}.
  if (preparation && value !== null && typeof value === 'object' && !('type' in value) && 'score' in value) {
    value = value.score === 0 && Object.keys(value).length === 1 ? { type: 'pass' } : { type: 'bid', ...value };
  }
  const result = directive.safeParse(value);
  if (!result.success) throw invalidTurn();
  return result.data;
}

const frameStart = /^(?:\{|\[\s*\{|\x60{3}jsonl?\b)/iu;

// A legacy conversation can include a final Studio fence or ordinary JSON
// data. A second line that is a directive or broken JSON is never prose.
function framed(raw: string, legacy: StudioReply): boolean {
  if (!/^[ \t]*(?:\{|\[\s*\{|\x60{3}jsonl?\b)/imu.test(raw)) return false;
  if (/^\s*DESK_/u.test(raw)) return true;
  const { display, rejectedTaggedBatch } = legacy;
  if (rejectedTaggedBatch) return true;
  for (const line of display.split(/\r?\n/u)) {
    if (!frameStart.test(line.trimStart())) continue;
    if (!line.trimStart().startsWith('{')) return true;
    try {
      const data: unknown = JSON.parse(line);
      if (data !== null && typeof data === 'object' && ('type' in data || 'score' in data)) return true;
    } catch { return true; }
  }
  return false;
}

// Once framed, a reply cannot return to legacy controls on a bad line.
export type AgentTurn =
  | { readonly kind: 'legacy'; readonly reply: StudioReply }
  | { readonly kind: 'structured'; readonly records: readonly AgentDirective[] };

export function readAgentTurn(raw: string, preparation = false): AgentTurn {
  if (!frameStart.test(raw.trimStart())) {
    const legacy = studioReply(raw);
    if (!framed(raw, legacy)) return { kind: 'legacy', reply: legacy };
  }
  if (Buffer.byteLength(raw) > MAX_AGENT_TURN_BYTES) throw invalidTurn();
  const lines = raw.split(/\r?\n/u).filter(line => line.trim());
  if (/^\x60{3}(?:jsonl?)?$/iu.test(lines[0]?.trim() ?? '')) {
    lines.shift();
    if (lines.pop()?.trim() !== '```') throw invalidTurn();
  }
  if (lines.length === 0 || lines.length > MAX_RECORDS) throw invalidTurn();
  const records: AgentDirective[] = [];
  let replied = false;
  for (const line of lines) {
    if (Buffer.byteLength(line) > MAX_LINE_BYTES) throw invalidTurn();
    const record = parseLine(line, preparation);
    if (record.type === 'reply') replied = true;
    if ((record.type === 'bid' || record.type === 'pass') && (replied || records.length !== lines.length - 1)) {
      throw invalidTurn();
    }
    records.push(record);
  }
  return { kind: 'structured', records };
}

export function parseAgentTurn(raw: string, preparation = false): readonly AgentDirective[] | undefined {
  const turn = readAgentTurn(raw, preparation);
  return turn.kind === 'structured' ? turn.records : undefined;
}
