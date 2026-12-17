import { plainSpeech, splitAgentReply } from './agent-reply.js';
import { randomUUID } from 'node:crypto';
import { spawn } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import { isAbsolute, join } from 'node:path';
import { appendChatMessage, chatLogPath, promptWithContext, readChatContext } from './node-chat.js';
import { AGENT_OUTPUT_LIMIT, type AgentEvent, type AgentProfile, type Agents } from './agents.js';

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function parseAgentProfiles(value: unknown): AgentProfile[] {
  if (!isObject(value) || !Array.isArray(value['agents'])) throw new Error('Expected an agents array.');
  const names = new Set<string>();
  return value['agents'].map((entry: unknown, index: number) => {
    if (!isObject(entry)) throw new Error(`Agent profile ${index + 1} must be an object.`);
    const { id, command, args = [], input = 'stdin', models } = entry;
    if (typeof id !== 'string' || !/^[a-z0-9][a-z0-9_-]*$/u.test(id) || names.has(id)) {
      throw new Error(`Agent profile ${index + 1} needs a unique lowercase id.`);
    }
    if (typeof command !== 'string' || command.trim() === '' || command.includes('\0')
      || !Array.isArray(args) || !args.every((arg: unknown) => typeof arg === 'string' && !arg.includes('\0'))
      || (input !== 'stdin' && input !== 'argument')) {
      throw new Error(`Agent ${id} needs a command, string arguments and stdin or argument input.`);
    }
    if (models !== undefined) {
      if (!Array.isArray(models) || models.length === 0
        || !models.every((model: unknown) => typeof model === 'string' && /^[a-z0-9][a-z0-9._-]*$/iu.test(model))
        || !args.includes('{model}')) {
        throw new Error(`Agent ${id} needs model identifiers and a {model} argument.`);
      }
      names.add(id);
      return { id, command, args, input, models };
    }
    names.add(id);
    return { id, command, args, input };
  });
}

function startAgent(profile: AgentProfile, prompt: string, emit: (event: AgentEvent) => void) {
  const args = profile.input === 'argument' ? [...profile.args, prompt] : profile.args;
  const ownProcessGroup = process.platform !== 'win32';
  const child = spawn(profile.command, args, { detached: ownProcessGroup, shell: false, stdio: ['pipe', 'pipe', 'pipe'] });
  let output = '';
  const response: string[] = [];
  let failure: string | undefined;
  let flushTimer: ReturnType<typeof setTimeout> | undefined;
  let closed = false;
  let cancelled = false;

  function flush(): void {
    flushTimer = undefined;
    if (output !== '') {
      const text = output;
      output = '';
      emit({ type: 'agent.output', text });
    }
  }

  function append(text: string): void {
    output = (output + text).slice(-AGENT_OUTPUT_LIMIT);
    flushTimer ??= setTimeout(flush, 40);
  }

  child.stdout.setEncoding('utf8').on('data', (text: string) => {
    response.push(text);
    append(text);
  });
  child.stderr.setEncoding('utf8').on('data', append);
  child.on('error', (error) => { failure = error.message; });
  child.stdin.on('error', (error) => {
    if (!('code' in error) || error.code !== 'EPIPE') failure = error.message;
  });
  child.on('close', (code, signal) => {
    closed = true;
    if (flushTimer !== undefined) clearTimeout(flushTimer);
    flush();
    emit({
      type: 'agent.ended', response: response.join(''),
      error: cancelled ? 'Stopped' : failure ?? (code === 0 ? undefined : `Agent exited with ${signal ?? code}.`),
    });
  });
  child.stdin.end(profile.input === 'stdin' ? prompt : undefined);
  return {
    dispose() {
      if (closed || cancelled) return;
      cancelled = true;
      if (child.pid === undefined) return;
      const pid = child.pid;
      function terminate(signal: NodeJS.Signals): void {
        if (!ownProcessGroup) {
          if (!closed) child.kill(signal);
          return;
        }
        try { process.kill(-pid, signal); }
        catch (error) {
          if (!(error instanceof Error) || !('code' in error) || error.code !== 'ESRCH') throw error;
        }
      }
      terminate('SIGTERM');
      setTimeout(() => terminate('SIGKILL'), 2000).unref();
    },
  };
}

function startChatAgent(path: string): Agents['start'] {
  return (profile, prompt, emit, priorTurn, required = false) => {
    const turn = priorTurn ?? randomUUID();
    const agent = profile.id;
    let child: ReturnType<typeof startAgent> | undefined;
    let cancelled = false;

    async function launch(): Promise<void> {
      const recent = await readChatContext(path);
      if (cancelled) return;
      if (priorTurn === undefined) await appendChatMessage(path, { turn, role: 'user', agent, text: prompt });
      if (cancelled) return;
      child = startAgent(profile, promptWithContext(prompt, recent.filter((entry) => entry.role !== 'user' || entry.turn !== priorTurn), agent, priorTurn !== undefined, required), (event) => {
        if (event.type !== 'agent.ended' || event.error !== undefined || !event.response?.trim()) {
          emit(event);
          return;
        }
        if (event.response.trim() === '[PASS]') {
          if (required) {
            emit({ type: 'agent.ended', error: 'The mentioned agent returned [PASS] instead of a reply.' });
            return;
          }
          void appendChatMessage(path, { turn, role: 'assistant', agent, text: 'Declined to speak.', disposition: 'declined' })
            .then(() => emit({ type: 'agent.ended', declined: true }), reportError);
          return;
        }
        const { display, spoken } = splitAgentReply(event.response);
        const rendered = spoken ?? plainSpeech(display);
        void appendChatMessage(path, { turn, role: 'assistant', agent, text: display, spoken: rendered })
          .then(() => emit({ ...event, response: display, spoken: rendered }), reportError);
      });
    }

    function reportError(error: unknown): void {
      if (cancelled && child === undefined) return;
      emit({ type: 'agent.ended', error: error instanceof Error ? error.message : 'Desk chat failed.' });
    }

    void launch().catch(reportError);
    return {
      turnId: turn,
      dispose() {
        if (cancelled) return;
        cancelled = true;
        if (child === undefined) emit({ type: 'agent.ended', error: 'Stopped' });
        else child.dispose();
      },
    };
  };
}

export async function openAgents(): Promise<Agents> {
  const start = startChatAgent(chatLogPath());
  const xdg = process.env['XDG_CONFIG_HOME'];
  const root = xdg && isAbsolute(xdg) ? xdg : join(homedir(), '.config');
  const configured = process.env['DESK_AGENTS_CONFIG'];
  const path = configured ?? join(root, 'desk', 'agents.json');
  try {
    const config: unknown = JSON.parse(await readFile(path, 'utf8'));
    const profiles = parseAgentProfiles(config);
    const defaultAgent = isObject(config) ? config['defaultAgent'] : undefined;
    if (defaultAgent === undefined) return { profiles, start };
    if (typeof defaultAgent !== 'string' || !profiles.some(({ id }) => id === defaultAgent)) {
      throw new Error('defaultAgent must name a configured profile.');
    }
    return { profiles, defaultAgent, start };
  } catch (error) {
    if (configured === undefined && isObject(error) && error['code'] === 'ENOENT') return { profiles: [], start };
    return { profiles: [], start, configError: `Agent configuration: ${error instanceof Error ? error.message : 'unavailable'}` };
  }
}
