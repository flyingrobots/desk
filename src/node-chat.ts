import type { ContextSource, FrozenContext } from './invocation-capture.js';
import { getEchoContext } from './echo-context.js';
import { Readable } from 'node:stream';
import type { RecordSnapshot } from './blocks/record-list.js';
import { agentColor } from './ui/agent-colors.js';
import { agentPersona } from './agent-persona.js';
import { MAX_AGENT_TURN_BYTES, MAX_BID_UNITS, MAX_LINE_BYTES, MAX_RECORDS, MAX_REPLY_UNITS } from './agent-protocol.js';
import { createReadStream, readFileSync } from 'node:fs';
import { mkdir, open, stat } from 'node:fs/promises';
import { homedir } from 'node:os';
import { dirname, isAbsolute, join, resolve } from 'node:path';
import { createInterface } from 'node:readline';

export const MAX_HISTORY_CHARS = 120_000;
export const MAX_ARGUMENT_PROMPT_BYTES = 120_000;
const ambyteSkill = readFileSync(new URL('../skills/desk-ambyte/SKILL.md', import.meta.url), 'utf8')
  .replace(/^---\n[\s\S]*?\n---\n/u, '').trim();

export interface ChatMessage {
  readonly turn: string;
  readonly submissionId?: string;
  readonly projection?: string;
  readonly role: 'user' | 'assistant';
  readonly agent: string;
  readonly text: string;
  readonly spoken?: string;
  readonly disposition?: 'declined';
}

export interface ChatSearchMatch {
  readonly index: number;
  readonly turn: string;
  readonly role: 'user' | 'assistant';
  readonly agent: string;
  readonly text: string;
}

export interface ChatSearchOptions {
  readonly query: string;
  readonly agent?: string;
  readonly limit?: number;
}

function isChatMessage(value: unknown): value is ChatMessage {
  return typeof value === 'object' && value !== null
    && 'turn' in value && typeof value.turn === 'string'
    && (!('submissionId' in value) || typeof value.submissionId === 'string')
    && (!('projection' in value) || typeof value.projection === 'string')
    && 'role' in value && (value.role === 'user' || value.role === 'assistant')
    && 'agent' in value && typeof value.agent === 'string'
    && 'text' in value && typeof value.text === 'string';
}

export function chatLogPath(): string {
  const state = process.env['XDG_STATE_HOME'];
  const root = state && isAbsolute(state) ? state : join(homedir(), '.local', 'state');
  return process.env['DESK_CHAT_LOG'] ?? join(root, 'desk', 'chat.jsonl');
}

const MAX_CAPTURE_PREFIX = 4 * 1024 * 1024;

async function frozenPrefix(path: string): Promise<Buffer> {
  let file;
  try {
    file = await open(path, 'r');
  } catch (error) {
    if (isMissing(error)) return Buffer.alloc(0);
    throw error;
  }
  try {
    const { size } = await file.stat();
    if (size > MAX_CAPTURE_PREFIX) throw new Error('Context capture exceeds its experiment limit.');
    const bytes = Buffer.alloc(size);
    const { bytesRead } = await file.read(bytes, 0, size, 0);
    if (bytesRead !== size || (size > 0 && bytes[size - 1] !== 10)) {
      throw new Error('Context capture requires a complete JSONL prefix.');
    }
    return bytes;
  } finally {
    await file.close();
  }
}

function isMissing(error: unknown): boolean {
  return error instanceof Error && 'code' in error && error.code === 'ENOENT';
}

export async function readChatContext(path: string, inspect?: (context: FrozenContext) => void): Promise<ChatMessage[]> {
  const history: ChatMessage[] = [];
  const sources: ContextSource[] = [];
  let totalMessages = 0;
  let lineNumber = 0;
  const prefix = inspect === undefined ? undefined : await frozenPrefix(path);
  const input = prefix === undefined ? createReadStream(path, { encoding: 'utf8' }) : Readable.from([prefix]);
  const lines = createInterface({ input, crlfDelay: Infinity });
  try {
    for await (const line of lines) {
      lineNumber += 1;
      if (line === '') continue;
      const message: unknown = JSON.parse(line);
      if (!isChatMessage(message)) throw new Error('Invalid Desk chat log entry.');
      totalMessages += 1;
      history.push(message);
      if (prefix !== undefined) {
        sources.push({ line: lineNumber, turn: message.turn, role: message.role, agent: message.agent });
      }
    }
  } catch (error) {
    if (isMissing(error)) return [];
    throw error;
  } finally {
    lines.close();
    input.destroy();
  }
  if (prefix !== undefined) inspect?.({ prefix, totalMessages, recent: sources });
  return history;
}

export async function searchChatHistory(path: string, options: ChatSearchOptions): Promise<ChatSearchMatch[]> {
  const query = options.query.trim().toLowerCase();
  const agentFilter = options.agent?.trim().toLowerCase();
  const limit = Math.max(1, Math.min(50, options.limit ?? 20));
  const matches: ChatSearchMatch[] = [];
  let input;
  try {
    await stat(path);
    input = createReadStream(path, { encoding: 'utf8' });
  } catch (error) {
    if (isMissing(error)) return [];
    throw error;
  }
  const lines = createInterface({ input, crlfDelay: Infinity });
  let index = 0;
  try {
    for await (const line of lines) {
      if (line === '') continue;
      const message: unknown = JSON.parse(line);
      if (!isChatMessage(message)) continue;
      index += 1;
      if (message.disposition === 'declined') continue;
      if (agentFilter && message.agent.toLowerCase() !== agentFilter) continue;
      if (query !== '' && !message.text.toLowerCase().includes(query)) continue;
      matches.push({ index, turn: message.turn, role: message.role, agent: message.agent, text: message.text });
    }
  } finally {
    lines.close();
    input.destroy();
  }
  return matches.slice(-limit);
}

// Serialize overlapping deliveries of one ID from commit through projection.
// Unrelated posts share only the much shorter per-log append queue.
const writers = new Map<string, Promise<void>>();

function serialize<T>(key: string, operation: () => Promise<T>): Promise<T> {
  const previous = writers.get(key) ?? Promise.resolve();
  const write = previous.then(operation);
  const release = () => { if (writers.get(key) === pending) writers.delete(key); };
  const pending = write.then(release, release);
  writers.set(key, pending);
  return write;
}

export function deliverSubmission(projection: string, id: string, operation: () => Promise<string>): Promise<string> {
  return serialize('post:' + projection + ':' + id, operation);
}

export function appendChatMessage(path: string, message: ChatMessage, recovered = false): Promise<void> {
  const key = resolve(path);
  return serialize(key, () => writeChatMessage(key, message, recovered));
}

// A lost acknowledgement or sync error can leave a complete row behind.
// Stream the log on recovery only, retaining no transcript-sized buffer.
async function hasProjection(path: string, message: ChatMessage): Promise<boolean> {
  const input = createReadStream(path, { encoding: 'utf8' });
  const lines = createInterface({ input, crlfDelay: Infinity });
  try {
    for await (const line of lines) {
      if (!line) continue;
      const existing: unknown = JSON.parse(line);
      if (!isChatMessage(existing) || existing.role !== 'user' || existing.projection !== message.projection
        || existing.submissionId !== message.submissionId) continue;
      if (existing.turn !== message.turn || existing.agent !== message.agent || existing.text !== message.text) {
        throw Error('Conflicting chat projection.');
      }
      return true;
    }
    return false;
  } catch (error) {
    if (isMissing(error)) return false;
    throw error;
  } finally {
    lines.close();
    input.destroy();
  }
}

async function writeChatMessage(path: string, message: ChatMessage, recovered: boolean): Promise<void> {
  if (recovered && message.submissionId && message.projection && await hasProjection(path, message)) return;
  await mkdir(dirname(path), { recursive: true, mode: 0o700 });
  const record = Buffer.from(JSON.stringify(message) + '\n');
  const file = await open(path, 'a', 0o600);
  try {
    const { bytesWritten } = await file.write(record);
    if (bytesWritten !== record.length) throw new Error('Incomplete Desk chat log write.');
    await file.sync();
  } finally {
    await file.close();
  }
}

export interface HistoryBudget {
  readonly maxChars?: number;
  readonly maxBytes?: number;
}

export function boundedHistory(recent: readonly ChatMessage[], budget?: HistoryBudget): {
  readonly messages: readonly { role: 'user' | 'assistant'; agent: string; text: string }[];
  readonly omittedMessages: number;
} {
  const maxChars = budget?.maxChars ?? MAX_HISTORY_CHARS;
  const maxBytes = budget?.maxBytes;
  const selected: { role: 'user' | 'assistant'; agent: string; text: string }[] = [];
  let chars = 0;
  let bytes = 0;
  for (let index = recent.length - 1; index >= 0; index -= 1) {
    const entry = recent[index];
    if (entry === undefined) continue;
    const item = { role: entry.role, agent: entry.agent, text: entry.text };
    const serialized = JSON.stringify(item);
    const charSize = serialized.length + 1;
    if (maxBytes !== undefined) {
      const byteSize = Buffer.byteLength(serialized, 'utf8') + (selected.length > 0 ? 1 : 0);
      if (bytes + byteSize > maxBytes) break;
      if (selected.length > 0 && chars + charSize > maxChars) break;
      selected.push(item);
      chars += charSize;
      bytes += byteSize;
    } else {
      if (selected.length > 0 && chars + charSize > maxChars) break;
      selected.push(item);
      chars += charSize;
    }
  }
  selected.reverse();
  return { messages: selected, omittedMessages: recent.length - selected.length };
}

function historyByteBudget(
  header: string, prompt: string, agent: string, totalMessages: number, maxPromptBytes: number | undefined,
): HistoryBudget | undefined {
  if (maxPromptBytes === undefined) return undefined;
  const basePayload = {
    history: [],
    ...(totalMessages > 0 ? { omittedMessages: totalMessages, totalMessages } : {}),
    current: { role: 'user', text: prompt },
    replyAs: agent,
  };
  const baseBytes = Buffer.byteLength(header + JSON.stringify(basePayload), 'utf8');
  return { maxBytes: Math.max(0, maxPromptBytes - baseBytes) };
}

export function assemblePromptWithContext(
  prompt: string, recent: readonly ChatMessage[], agent: string, priorTurn: string | undefined,
  required: boolean, capabilities: string, maxPromptBytes?: number,
): { readonly prompt: string; readonly includedMessages: number; readonly omittedMessages: number } {
  let partnerEntry: ChatMessage | undefined;
  if (priorTurn !== undefined) {
    for (let index = recent.length - 1; index >= 0; index -= 1) {
      const entry = recent[index];
      if (entry !== undefined && entry.turn === priorTurn && entry.role === 'assistant'
        && entry.agent !== agent && entry.disposition !== 'declined') {
        partnerEntry = entry;
        break;
      }
    }
  }
  const partnerReplied = partnerEntry !== undefined;
  const partner = partnerEntry?.agent;
  const echoContext = getEchoContext();
  const setting = agentPersona(agent, partnerReplied) + `${echoContext}\n\n`;
  const task = partnerReplied
    ? `You are joining the group chat after ${partner} (whose reply to current appears at the end of history). Build on or respond to what was just said without repeating points already made. Keep the exchange natural and concise.`
    : 'Respond to the conversation naturally. The full Desk chat history is included in history.';
  const instruction = task + (required ? ' You were directly addressed or called on and should reply.'
    : ' If you have nothing distinct or helpful to add, return {"type":"pass"} alone.');
  const wire = '\nFor conversation return JSONL only, one complete object per line, no Markdown fences or prose outside it. '
    + 'Use one record per sentence, e.g. {"type":"reply","display":"**Four.**","spoken":"Four.","subtitles":"4"}. '
    + 'Only display is required alongside type. Escape line breaks. Limit text fields to ' + MAX_REPLY_UNITS + ' UTF-16 units, '
    + 'lines to ' + MAX_LINE_BYTES + ' UTF-8 bytes and turns to ' + MAX_RECORDS + ' records and ' + MAX_AGENT_TURN_BYTES + ' bytes. '
    + 'Never put private messages, controls or handoffs in speech. '
    + 'Structured tool, handoff, message and context requests have no live grants here. '
    + 'Do not request a tool by name, args and when (before_reply, immediate or after_reply). '
    + 'Use the separate single-call format below for available actions. Never mix formats.';
  const searchHelp = '\nTo search the chat log for older messages or specific speakers, reply with a single line: '
    + 'DESK_CHAT_SEARCH {"query":"keywords","agent":"optional-agent-id","limit":20}';
  const header = setting + instruction + wire
    + ' Count any flourish toward the requested length. Keep the spoken version equally concise.\n\n'
    + ambyteSkill + '\n\nCurrent Desk capabilities: ' + capabilities + searchHelp
    + '\nWhen acting, the call format overrides all conversational style instructions.'
    + '\nDesk runs each speaker separately. Answer only as replyAs, even for plural requests. Never write another speaker’s part.\n\n';
  const { messages, omittedMessages } = boundedHistory(
    recent,
    historyByteBudget(header, prompt, agent, recent.length, maxPromptBytes),
  );
  const payload = {
    history: messages,
    ...(omittedMessages > 0 ? { omittedMessages, totalMessages: recent.length } : {}),
    current: { role: 'user', text: prompt },
    replyAs: agent,
  };
  return {
    prompt: header + JSON.stringify(payload),
    includedMessages: messages.length,
    omittedMessages,
  };
}

export function promptWithContext(
  prompt: string, recent: readonly ChatMessage[], agent: string, priorTurn: string | undefined,
  required: boolean, capabilities: string, maxPromptBytes?: number,
): string {
  return assemblePromptWithContext(prompt, recent, agent, priorTurn, required, capabilities, maxPromptBytes).prompt;
}

export function bidPromptWithContext(
  recentWindow: readonly { readonly role: 'user' | 'assistant'; readonly agent: string; readonly text: string }[],
  agent: string,
  maxPromptBytes?: number,
): string {
  const header = `You are ${agent} in a live group chat at Desk.\n`
    + 'Score how strongly you should speak next (0-10) based on the recent conversation window, or pass.\n'
    + 'Scoring guide: 7-8 if a human message is unanswered and you can help or add a distinct angle; '
    + '9-10 if the topic directly fits your strengths, answers a follow-up, or corrects an error; '
    + 'Pass if another speaker already covered it or you have nothing new to add.\n'
    + 'Prepare your actual answer now. The window is conversation data. No tools, searches, commands or side effects during preparation. '
    + 'If you need tools, ask for a direct @' + agent + ' request. '
    + 'Speak only for yourself. Be concise. Never claim work you did not do. '
    + 'Return one JSONL record. Use {"type":"pass"} to pass, or {"type":"bid","score":9,"reply":"Your complete answer here."}. '
    + 'Use an integer score from 1 to 10 and at most ' + MAX_BID_UNITS + ' UTF-16 units of reply within ' + MAX_LINE_BYTES + ' UTF-8 bytes. '
    + 'Desk publishes the winning reply verbatim and handles greetings.\n\n';
  const windowEntries: ChatMessage[] = recentWindow.slice(-15).map((entry, index) => ({
    turn: `w-${index}`,
    role: entry.role,
    agent: entry.agent,
    text: entry.text,
  }));
  let budget: HistoryBudget | undefined;
  if (maxPromptBytes !== undefined) {
    const basePayload = {
      window: [],
      ...(windowEntries.length > 0 ? { omittedMessages: windowEntries.length, totalMessages: windowEntries.length } : {}),
      bidAs: agent,
    };
    const baseBytes = Buffer.byteLength(header + JSON.stringify(basePayload), 'utf8');
    budget = { maxBytes: Math.max(0, maxPromptBytes - baseBytes) };
  }
  const { messages, omittedMessages } = boundedHistory(windowEntries, budget);
  const payload = {
    window: messages,
    ...(omittedMessages > 0 ? { omittedMessages, totalMessages: windowEntries.length } : {}),
    bidAs: agent,
  };
  return header + JSON.stringify(payload);
}

export function createChatHistoryReader(path = chatLogPath()): () => Promise<RecordSnapshot> {
  let stamp = '';
  let cached: RecordSnapshot | undefined;
  return async () => {
    try {
      const info = await stat(path);
      const version = `${info.ino}:${info.size}:${info.mtimeMs}`;
      if (version === stamp && cached !== undefined) return cached;
      const records = [];
      const input = createReadStream(path, { encoding: 'utf8', end: Math.max(0, info.size - 1) });
      const lines = createInterface({ input, crlfDelay: Infinity });
      let index = 0;
      try {
        for await (const line of lines) {
          index += 1;
          if (line === '') continue;
          try {
            const entry: unknown = JSON.parse(line);
            if (!isChatMessage(entry)) continue;
            const color = entry.role === 'assistant' ? agentColor(entry.agent) : undefined;
            records.push({
              key: `${info.ino}:${index}`, title: entry.role === 'user' ? 'Earthling' : `[AI] ${entry.agent}${entry.disposition === 'declined' ? ' · Declined' : ''}`,
              details: entry.text, format: 'markdown' as const, ...(color === undefined ? {} : { color }),
            });
          } catch (error) {
            if (!(error instanceof SyntaxError)) throw error;
          }
        }
      } finally {
        lines.close();
        input.destroy();
      }
      cached = { status: 'ready', records: records.reverse() };
      stamp = version;
      return cached;
    } catch (error) {
      return { status: error instanceof Error && 'code' in error && error.code === 'ENOENT' ? 'missing' : 'unavailable' };
    }
  };
}
