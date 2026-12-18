import type { ContextSource, FrozenContext } from './invocation-capture.js';
import { getEchoContext } from './echo-context.js';
import { Readable } from 'node:stream';
import type { RecordSnapshot } from './blocks/record-list.js';
import { agentColor } from './ui/agent-colors.js';
import { agentPersona } from './agent-persona.js';
import { createReadStream, readFileSync } from 'node:fs';
import { mkdir, open, stat } from 'node:fs/promises';
import { homedir } from 'node:os';
import { dirname, isAbsolute, join } from 'node:path';
import { createInterface } from 'node:readline';

const CONTEXT_MESSAGES = 15;
const ambyteSkill = readFileSync(new URL('../skills/desk-ambyte/SKILL.md', import.meta.url), 'utf8')
  .replace(/^---\n[\s\S]*?\n---\n/u, '').trim();

interface ChatMessage {
  readonly turn: string;
  readonly role: 'user' | 'assistant';
  readonly agent: string;
  readonly text: string;
  readonly spoken?: string;
  readonly disposition?: 'declined';
}

function isChatMessage(value: unknown): value is ChatMessage {
  return typeof value === 'object' && value !== null
    && 'turn' in value && typeof value.turn === 'string'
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
  const recent: ChatMessage[] = [];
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
      recent.push(message);
      if (prefix !== undefined) {
        sources.push({ line: lineNumber, turn: message.turn, role: message.role, agent: message.agent });
        if (sources.length > CONTEXT_MESSAGES) sources.shift();
      }
      if (recent.length > CONTEXT_MESSAGES) recent.shift();
    }
  } catch (error) {
    if (isMissing(error)) return [];
    throw error;
  } finally {
    lines.close();
    input.destroy();
  }
  if (prefix !== undefined) inspect?.({ prefix, totalMessages, recent: sources });
  return recent;
}

export async function appendChatMessage(path: string, message: ChatMessage): Promise<void> {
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

export function promptWithContext(
  prompt: string, recent: readonly ChatMessage[], agent: string, priorTurn: string | undefined,
  required: boolean, capabilities: string,
): string {
  const partner = agent === 'codex' ? 'agy' : 'codex';
  const partnerReplied = priorTurn !== undefined && recent.some(entry => entry.turn === priorTurn
    && entry.role === 'assistant' && entry.agent === partner && entry.disposition !== 'declined');
  const echoContext = getEchoContext();
  const setting = agentPersona(agent, partnerReplied) + `${echoContext}\n\n`;
  const messages = recent.map(({ role, agent, text }) => ({ role, agent, text }));
  const task = partnerReplied
    ? `You speak second. Build on one concrete point from ${partner}’s answer. Skip steps already given. Keep the exchange brief.`
    : 'Answer the current user message. Earlier Desk chat messages are context.';
  const instruction = task + (required ? ' You were directly mentioned and should reply.'
    : ' If you have nothing to add, return exactly [PASS].');
  return setting + instruction
    + ' Count any flourish toward the requested length. Keep the spoken version equally concise.\n\n'
    + ambyteSkill + '\n\nCurrent Desk capabilities: ' + capabilities
    + '\nWhen acting, the call format overrides all conversational style instructions.'
    + '\nDesk runs each speaker separately. Answer only as replyAs, even for plural requests. Never write the other speaker’s part.\n\n'
    + JSON.stringify({ history: messages, current: { role: 'user', text: prompt }, replyAs: agent });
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
