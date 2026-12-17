import { spawn } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import { isAbsolute, join } from 'node:path';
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
  const child = spawn(profile.command, args, { shell: false, stdio: ['pipe', 'pipe', 'pipe'] });
  let output = '';
  let response = '';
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
    response = (response + text).slice(0, AGENT_OUTPUT_LIMIT);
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
      type: 'agent.ended', response,
      error: cancelled ? 'Stopped' : failure ?? (code === 0 ? undefined : `Agent exited with ${signal ?? code}.`),
    });
  });
  child.stdin.end(profile.input === 'stdin' ? prompt : undefined);
  return {
    dispose() {
      if (closed || cancelled) return;
      cancelled = true;
      child.kill('SIGTERM');
      setTimeout(() => {
        if (!closed && child.exitCode === null && child.signalCode === null) child.kill('SIGKILL');
      }, 2000).unref();
    },
  };
}

export async function openAgents(): Promise<Agents> {
  const xdg = process.env['XDG_CONFIG_HOME'];
  const root = xdg && isAbsolute(xdg) ? xdg : join(homedir(), '.config');
  const configured = process.env['DESK_AGENTS_CONFIG'];
  const path = configured ?? join(root, 'desk', 'agents.json');
  try {
    const config: unknown = JSON.parse(await readFile(path, 'utf8'));
    const profiles = parseAgentProfiles(config);
    const defaultAgent = isObject(config) ? config['defaultAgent'] : undefined;
    if (defaultAgent === undefined) return { profiles, start: startAgent };
    if (typeof defaultAgent !== 'string' || !profiles.some(({ id }) => id === defaultAgent)) {
      throw new Error('defaultAgent must name a configured profile.');
    }
    return { profiles, defaultAgent, start: startAgent };
  } catch (error) {
    if (configured === undefined && isObject(error) && error['code'] === 'ENOENT') return { profiles: [], start: startAgent };
    return { profiles: [], start: startAgent, configError: `Agent configuration: ${error instanceof Error ? error.message : 'unavailable'}` };
  }
}
