import type { TickArtifactSink } from './echo-draft-engine.js';
import { StringDecoder } from 'node:string_decoder';
import type { CaptureInvocation, FrozenContext, InvocationObserver } from './invocation-capture.js';
import { plainSpeech, splitAgentReply } from './agent-reply.js';
import { createHash, randomUUID } from 'node:crypto';
import { spawn } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import { isAbsolute, join } from 'node:path';
import { appendChatMessage, chatLogPath, promptWithContext, readChatContext } from './node-chat.js';
import { openPureTools, type PureTools } from './node-pure-tools.js';
import { isToolCommand, toolRequest, TOOL_HELP } from './pure-tool-protocol.js';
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

function startAgent(profile: AgentProfile, prompt: string, emit: (event: AgentEvent) => void, observer?: InvocationObserver, boundedToolReply = false) {
  const args = profile.input === 'argument' ? [...profile.args, prompt] : profile.args;
  const ownProcessGroup = process.platform !== 'win32';
  const child = spawn(profile.command, args, { detached: ownProcessGroup, shell: false, stdio: ['pipe', 'pipe', 'pipe'] });
  let output = '';
  let live = '';
  const response: string[] = [];
  let responseBytes = 0;
  let failure: string | undefined;
  let flushTimer: ReturnType<typeof setTimeout> | undefined;
  let closed = false;
  let cancelled = false;
  let captureFailed = false;

  function terminate(signal: NodeJS.Signals): void {
    const pid = child.pid;
    if (pid === undefined) return;
    if (!ownProcessGroup) {
      if (!closed) child.kill(signal);
      return;
    }
    try { process.kill(-pid, signal); }
    catch (error) {
      if (!(error instanceof Error) || !('code' in error) || error.code !== 'ESRCH') throw error;
    }
  }

  function record(channel: 'stdout' | 'stderr', bytes: Buffer): void {
    if (observer === undefined || captureFailed) return;
    try { observer[channel](bytes); }
    catch {
      captureFailed = true;
      failure = 'Invocation capture failed.';
      terminate('SIGTERM');
      setTimeout(() => terminate('SIGKILL'), 2000).unref();
    }
  }

  function flush(): void {
    flushTimer = undefined;
    if (output !== '') {
      const text = output;
      output = '';
      emit({ type: 'agent.output', text, live });
      live = '';
    }
  }

  function append(text: string): void {
    output = (output + text).slice(-AGENT_OUTPUT_LIMIT);
    flushTimer ??= setTimeout(flush, 40);
  }

  const stdoutDecoder = new StringDecoder('utf8');
  const stderrDecoder = new StringDecoder('utf8');
  child.stdout.on('data', (bytes: Buffer) => {
    if (boundedToolReply && (responseBytes += bytes.length) > 96_000) {
      failure = 'Agent tool reply exceeded its aperture.';
      terminate('SIGKILL');
      return;
    }
    record('stdout', bytes);
    const text = stdoutDecoder.write(bytes);
    response.push(text);
    live = (live + text).slice(-AGENT_OUTPUT_LIMIT);
    append(text);
  });
  child.stderr.on('data', (bytes: Buffer) => {
    record('stderr', bytes);
    append(stderrDecoder.write(bytes));
  });
  child.on('error', (error) => { failure = error.message; });
  child.stdin.on('error', (error) => {
    if (!('code' in error) || error.code !== 'EPIPE') failure = error.message;
  });
  child.on('close', (code, signal) => {
    closed = true;
    const remaining = stdoutDecoder.end();
    response.push(remaining);
    live += remaining;
    const tail = remaining + stderrDecoder.end();
    if (tail !== '') append(tail);
    if (flushTimer !== undefined) clearTimeout(flushTimer);
    flush();
    let outcome = cancelled ? 'Stopped' : failure ?? (code === 0 ? undefined : `Agent exited with ${signal ?? code}.`);
    try { observer?.ended({ code, signal, failure: outcome }); }
    catch (error) { outcome = error instanceof Error ? error.message : 'Invocation capture failed.'; }
    emit({
      type: 'agent.ended', response: response.join(''),
      error: outcome,
    });
  });
  child.stdin.end(profile.input === 'stdin' ? prompt : undefined);
  return {
    dispose() {
      if (closed || cancelled) return;
      cancelled = true;
      terminate('SIGTERM');
      setTimeout(() => terminate('SIGKILL'), 2000).unref();
    },
  };
}

function startChatAgent(path: string, tools: PureTools, capture?: CaptureInvocation): Agents['start'] {
  return (profile, prompt, emit, priorTurn, required = false) => {
    const turn = priorTurn ?? randomUUID();
    const agent = profile.id;
    let child: ReturnType<typeof startAgent> | undefined;
    let cancelled = false;
    const cancellation = new AbortController();
    const invocation = randomUUID();

    function recordTurn(label: string, text: string) {
      const digest = createHash('sha256').update(text).digest('hex');
      return tools.project.change(agent, { action: 'activity', name: 'turn',
        detail: label + ' ' + turn + ' · sha256 ' + digest }, invocation);
    }

    function progress(text: string): void {
      if (!cancelled) emit({ type: 'agent.output', text, replace: true, toolProgress: true });
    }

    async function publish({ output, spoken }: { output: string; spoken: string }): Promise<void> {
      if (cancelled) return;
      await recordTurn('Tool reply', output);
      if (cancelled) return;
      await appendChatMessage(path, { turn, role: 'assistant', agent, text: output, spoken });
      if (cancelled) return;
      emit({ type: 'agent.output', text: output, replace: true });
      emit({ type: 'agent.ended', response: spoken, spoken, result: true });
    }

    async function launchTool(): Promise<void> {
      const request = toolRequest(prompt);
      if (request === undefined) throw new Error(TOOL_HELP);
      const tool = await tools.authorize(request, { agent, invocation }, progress, cancellation.signal);
      if (cancelled) return;
      await appendChatMessage(path, { turn, role: 'user', agent, text: prompt });
      if (cancelled) return;
      progress(request.kind === 'create' ? 'Authoring Ambyte source…' : 'Discovering a retained tool…');
      const observer = capture?.({
        id: invocation, turn, profile, prompt: Buffer.from(tool.prompt),
        context: { prefix: Buffer.alloc(0), totalMessages: 0, recent: [] },
      });
      child = startAgent(profile, tool.prompt, (event) => {
        if (cancelled) return;
        if (event.type !== 'agent.ended') { emit(event); return; }
        if (event.error !== undefined) { reportError(new Error(event.error)); return; }
        void tool.finish(event.response?.trim() ?? '').then(publish).catch(reportError);
      }, observer, true);
    }

    async function launch(): Promise<void> {
      let context: FrozenContext | undefined;
      const recent = await readChatContext(path, capture === undefined ? undefined : (value) => { context = value; });
      if (cancelled) return;
      if (priorTurn === undefined) await appendChatMessage(path, { turn, role: 'user', agent, text: prompt });
      if (cancelled) return;
      const selected = recent.filter((entry) => entry.role !== 'user' || entry.turn !== priorTurn);
      const session = await tools.chatSession(prompt, { agent, invocation });
      if (cancelled) return;
      const assembled = promptWithContext(prompt, selected, agent, priorTurn, required, session.capabilities);
      const observer = capture === undefined || context === undefined ? undefined : capture({
        id: invocation, turn, profile, prompt: Buffer.from(assembled),
        context: { ...context, recent: context.recent.filter((entry) => entry.role !== 'user' || entry.turn !== priorTurn) },
      });
      child = startAgent(profile, assembled, (event) => {
        if (cancelled) return;
        if (event.type === 'agent.ended' && event.error) { reportError(new Error(event.error)); return; }
        if (event.type !== 'agent.ended' || !event.response?.trim()) {
          emit(event);
          return;
        }
        const reply = event.response.trim();
        if (reply.startsWith('DESK_TOOL ')) {
          void session.finish(reply, { agent, invocation }, progress, cancellation.signal).then(publish).catch(reportError);
          return;
        }
        if (reply === '[PASS]') {
          if (required) {
            emit({ type: 'agent.ended', error: 'The mentioned agent returned [PASS] instead of a reply.' });
            return;
          }
          void recordTurn('Pass', reply).then(() => appendChatMessage(path, { turn, role: 'assistant', agent, text: 'Declined to speak.', disposition: 'declined' }))
            .then(() => emit({ type: 'agent.ended', declined: true }), reportError);
          return;
        }
        const { display, spoken } = splitAgentReply(event.response);
        const rendered = spoken ?? plainSpeech(display);
        void recordTurn('Reply', display).then(() => appendChatMessage(path, { turn, role: 'assistant', agent, text: display, spoken: rendered }))
          .then(() => emit({ ...event, response: display, spoken: rendered }), reportError);
      }, observer);
    }

    function reportError(error: unknown): void {
      if (cancelled) return;
      const detail = error instanceof Error ? error.message : 'Desk chat failed.';
      void recordTurn('Failed', detail).then(
        () => emit({ type: 'agent.ended', error: detail }),
        () => emit({ type: 'agent.ended', error: 'Project recording failed. ' + detail }),
      );
    }

    const toolMode = isToolCommand(prompt);
    void recordTurn(priorTurn ? 'Joined' : 'Started', prompt).then(() => {
      if (!cancelled) return toolMode ? launchTool() : launch();
      return undefined;
    }).catch(reportError);
    return {
      turnId: turn,
      dispose() {
        if (cancelled) return;
        cancelled = true;
        cancellation.abort();
        void recordTurn('Stopped', prompt).catch(() => progress('Stop recording failed.'));
        emit({ type: 'agent.ended', error: 'Stopped' });
        child?.dispose();
      },
    };
  };
}

export async function openAgents(capture?: CaptureInvocation, emitTick?: TickArtifactSink): Promise<Agents> {
  const tools = openPureTools(emitTick);
  const start = startChatAgent(chatLogPath(), tools, capture);
  const toolShelf = () => tools.shelf();
  const xdg = process.env['XDG_CONFIG_HOME'];
  const root = xdg && isAbsolute(xdg) ? xdg : join(homedir(), '.config');
  const configured = process.env['DESK_AGENTS_CONFIG'];
  const path = configured ?? join(root, 'desk', 'agents.json');
  try {
    const config: unknown = JSON.parse(await readFile(path, 'utf8'));
    const profiles = parseAgentProfiles(config);
    const defaultAgent = isObject(config) ? config['defaultAgent'] : undefined;
    if (defaultAgent === undefined) return { profiles, start, project: tools.project, toolShelf };
    if (typeof defaultAgent !== 'string' || !profiles.some(({ id }) => id === defaultAgent)) {
      throw new Error('defaultAgent must name a configured profile.');
    }
    return { profiles, defaultAgent, start, project: tools.project, toolShelf };
  } catch (error) {
    if (configured === undefined && isObject(error) && error['code'] === 'ENOENT') return { profiles: [], start, project: tools.project, toolShelf };
    return { profiles: [], start, project: tools.project, toolShelf, configError: `Agent configuration: ${error instanceof Error ? error.message : 'unavailable'}` };
  }
}
