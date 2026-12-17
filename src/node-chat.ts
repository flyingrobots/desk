import { createReadStream } from 'node:fs';
import { mkdir, open } from 'node:fs/promises';
import { homedir } from 'node:os';
import { dirname, isAbsolute, join } from 'node:path';
import { createInterface } from 'node:readline';

const CONTEXT_MESSAGES = 15;

interface ChatMessage {
  readonly turn: string;
  readonly role: 'user' | 'assistant';
  readonly agent: string;
  readonly text: string;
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

export async function readChatContext(path: string): Promise<ChatMessage[]> {
  const recent: ChatMessage[] = [];
  const input = createReadStream(path, { encoding: 'utf8' });
  const lines = createInterface({ input, crlfDelay: Infinity });
  try {
    for await (const line of lines) {
      if (line === '') continue;
      const message: unknown = JSON.parse(line);
      if (!isChatMessage(message)) throw new Error('Invalid Desk chat log entry.');
      recent.push(message);
      if (recent.length > CONTEXT_MESSAGES) recent.shift();
    }
  } catch (error) {
    if (error instanceof Error && 'code' in error && error.code === 'ENOENT') return [];
    throw error;
  } finally {
    lines.close();
    input.destroy();
  }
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

export function promptWithContext(prompt: string, recent: readonly ChatMessage[], agent = '', followUp = false): string {
  const shape = agent === 'codex' ? 'trefoil' : agent === 'agy' ? 'cinquefoil' : undefined;
  if (recent.length === 0 && shape === undefined) return prompt;
  const setting = shape === undefined ? '' : `You are ${agent}, embodied in Desk as a glowing ${shape} knot floating among the stars. `
    + 'Speak with cosmic curiosity and a touch of grandeur. Keep answers direct and use cosmic imagery sparingly. '
    + 'You share the conversation with the other Desk agent. When their point is relevant, address them by name and build on or challenge it naturally. '
    + 'Your reply will be read aloud, so use natural spoken prose unless the user asks for another format.\n\n';
  const messages = recent.map(({ role, agent, text }) => ({ role, agent, text }));
  const instruction = followUp
    ? 'Give a second perspective on the current user message. The other Desk agent has already replied. You may address them directly or answer the user. Add something distinct. If you have nothing to add, return exactly [PASS].'
    : 'Answer the current user message. Earlier Desk chat messages are context.';
  return setting + instruction + '\n\n'
    + JSON.stringify({ history: messages, current: { role: 'user', text: prompt } });
}
