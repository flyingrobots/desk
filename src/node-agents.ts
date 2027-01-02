import { isDeepStrictEqual } from 'node:util';
import { describeRoom, humanPostIndex, requireCurrentHuman, type BidStopError, type RoomRecord } from './room-ledger.js';
import { listenerPrompt, parseInterjection, type Listen } from './interjection.js';
import { studioReply, type StudioAction } from './studio-bridge.js';
import type { TickArtifactSink } from './echo-draft-engine.js';
import { StringDecoder } from 'node:string_decoder';
import type { CaptureInvocation, FrozenContext, InvocationObserver } from './invocation-capture.js';
import { plainSpeech, splitAgentReply } from './agent-reply.js';
import { MAX_AGENT_TURN_BYTES, parseAgentTurn } from './agent-protocol.js';
import { signReply } from './agent-persona.js';
import { createHash, randomUUID } from 'node:crypto';
import { spawn } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import { isAbsolute, join, resolve } from 'node:path';
import { appendChatMessage, assemblePromptWithContext, bidPromptWithContext, chatLogPath, deliverSubmission, MAX_ARGUMENT_PROMPT_BYTES, readChatContext, searchChatHistory } from './node-chat.js';
import { openPureTools, routeAgentTurn, type PureTools, type StructuredReply } from './node-pure-tools.js';
import { isToolCommand, object, toolRequest, TOOL_HELP } from './pure-tool-protocol.js';
import { AGENT_OUTPUT_LIMIT, parseFloorBid, type AgentBidResult, type AgentEvent, type AgentProfile, type Agents } from './agents.js';
import { RECENT_WINDOW_SIZE } from './group-chat.js';
import { syncKittensToWarp } from './kittens.js';

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function parseAgentProfiles(value: unknown): AgentProfile[] {
  if (!isObject(value) || !Array.isArray(value['agents'])) throw new Error('Expected an agents array.');
  const names = new Set<string>();
  const profiles = value['agents'].map((entry: unknown, index: number): AgentProfile => {
    if (!isObject(entry)) throw new Error(`Agent profile ${index + 1} must be an object.`);
    const { id, command, args = [], input = 'stdin', models, transport = 'cli', baseUrl, model, voice, color, shape, mesh } = entry;
    const colorValue: 'accent' | 'success' | undefined = color === 'accent' || color === 'success' ? color : undefined;
    const shapeValue: 'trefoil' | 'cinquefoil' | 'figure8' | undefined =
      shape === 'trefoil' || shape === 'cinquefoil' || shape === 'figure8' ? shape : undefined;
    const aliases: unknown = entry['pronunciationAliases'];
    if (aliases !== undefined && (!Array.isArray(aliases) || aliases.length > 12
      || aliases.some(alias => typeof alias !== 'string' || !/^[\p{L}\p{N}][\p{L}\p{N} '’-]{0,47}$/u.test(alias)))) {
      throw new Error('Pronunciation aliases must be short spoken names.');
    }
    const appearance = {
      ...(Array.isArray(aliases) ? { pronunciationAliases: aliases.map((a: string) => a.trim().replace(/ +/gu, ' ')) } : {}),
      ...(typeof voice === 'string' && voice.trim() !== '' ? { voice: voice.trim() } : {}),
      ...(colorValue !== undefined ? { color: colorValue } : {}),
      ...(shapeValue !== undefined ? { shape: shapeValue } : {}),
      ...(typeof mesh === 'string' && mesh.trim() !== '' ? { mesh: mesh.trim() } : {}),
    };
    if (id === "desk") throw new Error("The desk identity is reserved for project configuration.");
    if (typeof id !== 'string' || !/^[a-z0-9][a-z0-9_-]*$/u.test(id) || names.has(id)) {
      throw new Error(`Agent profile ${index + 1} needs a unique lowercase id.`);
    }
    if (transport === 'openai') {
      const resolvedUrl = typeof baseUrl === 'string' && baseUrl.trim() !== ''
        ? baseUrl.trim().replace(/\/+$/u, '')
        : 'http://127.0.0.1:1234/v1';
      let parsedUrl: URL;
      try {
        parsedUrl = new URL(resolvedUrl);
      } catch {
        throw new Error(`Agent ${id} needs a valid http(s) baseUrl.`);
      }
      if (parsedUrl.protocol !== 'http:' && parsedUrl.protocol !== 'https:') {
        throw new Error(`Agent ${id} needs an http or https baseUrl.`);
      }
      if (models !== undefined && (!Array.isArray(models) || models.length === 0
        || !models.every((item: unknown) => typeof item === 'string' && item.trim() !== '' && !item.includes('\0')))) {
        throw new Error(`Agent ${id} models must be non-empty model strings.`);
      }
      if (model !== undefined && (typeof model !== 'string' || model.trim() === '')) {
        throw new Error(`Agent ${id} model must be a non-empty string.`);
      }
      names.add(id);
      return {
        id,
        command: '',
        args: [],
        input: 'stdin',
        transport: 'openai',
        baseUrl: resolvedUrl,
        ...appearance,
        ...(model !== undefined ? { model: model.trim() } : {}),
        ...(models !== undefined ? { models: models.map((m) => String(m).trim()) } : {}),
      };
    }
    if (transport !== 'cli') {
      throw new Error(`Agent ${id} has unsupported transport.`);
    }
    if (typeof command !== 'string' || command.trim() === '' || command.includes('\0')
      || !Array.isArray(args) || !args.every((arg: unknown) => typeof arg === 'string' && !arg.includes('\0'))
      || (input !== 'stdin' && input !== 'argument')) {
      throw new Error(`Agent ${id} needs a command, string arguments and stdin or argument input.`);
    }
    if (models !== undefined) {
      if (!Array.isArray(models) || models.length === 0
        || !models.every((item: unknown) => typeof item === 'string' && /^[a-z0-9][a-z0-9._-]*$/iu.test(item))
        || !args.includes('{model}')) {
        throw new Error(`Agent ${id} needs model identifiers and a {model} argument.`);
      }
      names.add(id);
      return { id, command, args, input, models, ...appearance };
    }
    names.add(id);
    return { id, command, args, input, ...appearance };
  });
  const taken = new Set([...names, 'earthling', 'everyone', 'all', 'both']);
  for (const profile of profiles) {
    for (const alias of profile.pronunciationAliases ?? []) {
      if (taken.has(alias.toLowerCase())) throw new Error('Ambiguous pronunciation alias for ' + profile.id);
      taken.add(alias.toLowerCase());
    }
  }
  return profiles;
}

function startOpenAiAgent(
  profile: AgentProfile,
  prompt: string,
  emit: (event: AgentEvent) => void,
  observer?: InvocationObserver,
) {
  const controller = new AbortController();
  let cancelled = false;
  let closed = false;
  const response: string[] = [];
  let responseBytes = 0;
  let live = '';
  const baseUrl = (profile.baseUrl ?? 'http://127.0.0.1:1234/v1').replace(/\/+$/u, '');
  const model = profile.model ?? profile.models?.[0] ?? 'local-model';

  const appendDelta = (delta: string): void => {
    if (delta === '') return;
    try {
      observer?.stdout(Buffer.from(delta));
    } catch (error) {
      controller.abort();
      throw error instanceof Error ? error : new Error('Invocation capture failed.');
    }
    responseBytes += Buffer.byteLength(delta);
    if (responseBytes > MAX_AGENT_TURN_BYTES) throw new Error('LM Studio reply exceeded its limit.');
    response.push(delta);
    const lastNewline = delta.lastIndexOf('\n');
    live = (lastNewline === -1 ? live + delta : delta.slice(lastNewline + 1)).slice(-200);
    emit({ type: 'agent.output', text: delta, live });
  };

  void (async () => {
    try {
      const res = await fetch(`${baseUrl}/chat/completions`, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({
          model,
          messages: [{ role: 'user', content: prompt }],
          stream: true,
        }),
        signal: controller.signal,
      });
      if (!res.ok) {
        controller.abort();
        throw new Error(`LM Studio HTTP ${res.status}`);
      }
      const contentType = res.headers.get('content-type') ?? '';
      if (!contentType.includes('text/event-stream') || res.body === null) {
        const json: unknown = await res.json();
        const choices = isObject(json) && Array.isArray(json['choices']) ? json['choices'] : [];
        const first = isObject(choices[0]) ? choices[0] : undefined;
        if (!isObject(json) || json["error"] || (first?.["finish_reason"] != null && first["finish_reason"] !== "stop")) {
          throw new Error("LM Studio response interrupted.");
        }
        const msg = first && isObject(first['message']) ? first['message'] : undefined;
        const content = msg && typeof msg['content'] === 'string' ? msg['content'] : '';
        if (!content) throw new Error('LM Studio returned no message.');
        appendDelta(content);
      } else {
        const decoder = new StringDecoder('utf8');
        let sseBuffer = '';
        let complete = false;
        stream: for await (const rawChunk of res.body) {
          if (cancelled) break;
          sseBuffer += decoder.write(Buffer.from(rawChunk));
          let nl = sseBuffer.indexOf('\n');
          while (nl >= 0) {
            const line = sseBuffer.slice(0, nl).trim();
            sseBuffer = sseBuffer.slice(nl + 1);
            nl = sseBuffer.indexOf('\n');
            if (!line.startsWith('data:')) continue;
            const payload = line.slice(5).trim();
            if (!payload) continue;
            if (payload === '[DONE]') {
              complete = true;
              break stream;
            }
            const parsed: unknown = JSON.parse(payload);
            if (!isObject(parsed) || parsed['error']) throw new Error('LM Studio stream interrupted.');
            const choices = parsed['choices'];
            if (!Array.isArray(choices)) throw new Error('Invalid LM Studio stream.');
            const first = choices[0];
            if (!isObject(first)) continue;
            const reason = first['finish_reason'];
            if (reason != null && reason !== 'stop') throw new Error('LM Studio stream ended early.');
            const delta = first['delta'];
            if (isObject(delta) && typeof delta['content'] === 'string') appendDelta(delta['content']);
          }
          if (sseBuffer.length > 1_000_000) throw new Error('LM Studio stream frame too large.');
        }
        if (!complete || !responseBytes) throw new Error('Incomplete LM Studio stream.');
      }
      if (!cancelled) {
        closed = true;
        let outcome: string | undefined;
        try { observer?.ended({ code: 0, signal: null, failure: outcome }); }
        catch (captureError) { outcome = captureError instanceof Error ? captureError.message : 'Invocation capture failed.'; }
        emit(outcome === undefined ? { type: 'agent.ended', response: response.join('') } : { type: 'agent.ended', error: outcome });
      }
    } catch (error) {
      if (!cancelled) {
        closed = true;
        // Native JSON errors can quote a private fragment of a rejected frame.
        let outcome = error instanceof SyntaxError ? 'Invalid LM Studio stream or response.'
          : error instanceof Error ? error.message : 'LM Studio request failed.';
        try { observer?.ended({ code: 1, signal: null, failure: outcome }); }
        catch (captureError) { outcome = captureError instanceof Error ? captureError.message : 'Invocation capture failed.'; }
        emit({ type: 'agent.ended', error: outcome });
      }
    }
  })();

  return {
    dispose() {
      if (closed || cancelled) return;
      cancelled = true;
      controller.abort();
    },
  };
}

function startAgent(profile: AgentProfile, prompt: string, emit: (event: AgentEvent) => void, observer?: InvocationObserver, boundedToolReply = false) {
  if (profile.transport === 'openai') {
    return startOpenAiAgent(profile, prompt, emit, observer);
  }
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
  let stopError: BidStopError | undefined;
  let stopRequested = false;

  function requestStop(): void {
    if (stopRequested || closed) return;
    stopRequested = true;
    // Stop the dedicated CLI group while its leader is still owned. A TERM
    // can retire the leader before its helpers, leaving no safe PID for a
    // later escalation. Never schedule a signal against a retired group.
    const pid = child.pid;
    try {
      if (child.exitCode === null && child.signalCode === null && pid !== undefined && pid > 0) {
        if (ownProcessGroup) process.kill(-pid, 'SIGKILL');
        else if (!child.kill('SIGKILL')) stopError = 'signal failed';
      }
    } catch (error) {
      const code = error instanceof Error && 'code' in error ? error.code : undefined;
      if (code !== 'ESRCH') stopError = code === 'EPERM' || code === 'EACCES' ? code : 'signal failed';
    }
    // A denied stop or a helper with inherited pipes cannot keep filling
    // the abandoned response or hold the Desk event loop open.
    child.stdin.destroy();
    child.stdout.destroy();
    child.stderr.destroy();
    if (flushTimer !== undefined) clearTimeout(flushTimer);
    output = '';
    live = '';
    response.length = 0;
    if (stopError) {
      child.unref();
      process.emitWarning('Could not confirm agent stop (' + stopError + ').');
    }
  }

  function record(channel: 'stdout' | 'stderr', bytes: Buffer): void {
    if (observer === undefined || captureFailed) return;
    try { observer[channel](bytes); }
    catch {
      captureFailed = true;
      failure = 'Invocation capture failed.';
      requestStop();
    }
  }

  function flush(): void {
    flushTimer = undefined;
    if (output !== '') {
      const text = output;
      output = '';
      emit({ type: 'agent.output', text, live, replyDelta: live });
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
    if (stopRequested) return;
    // Legacy search requests may exceed the JSONL limit. Bound those separately.
    if ((responseBytes += bytes.length) > (boundedToolReply ? MAX_AGENT_TURN_BYTES : 256_000)) {
      failure = boundedToolReply ? 'Agent tool reply exceeded its aperture.' : 'Agent reply exceeded its limit.';
      requestStop();
      return;
    }
    record('stdout', bytes);
    if (stopRequested) return;
    const text = stdoutDecoder.write(bytes);
    response.push(text);
    live = (live + text).slice(-AGENT_OUTPUT_LIMIT);
    append(text);
  });
  child.stderr.on('data', (bytes: Buffer) => {
    if (stopRequested) return;
    record('stderr', bytes);
    if (!stopRequested) append(stderrDecoder.write(bytes));
  });
  child.on('error', (error) => { failure = error.message; });
  child.stdin.on('error', (error) => {
    if (!('code' in error) || error.code !== 'EPIPE') failure = error.message;
  });
  child.on('close', (code, signal) => {
    closed = true;
    const remaining = stopRequested ? '' : stdoutDecoder.end();
    response.push(remaining);
    live += remaining;
    const tail = stopRequested ? '' : remaining + stderrDecoder.end();
    if (tail !== '') append(tail);
    if (flushTimer !== undefined) clearTimeout(flushTimer);
    flush();
    let outcome = stopError ? 'Could not confirm agent stop (' + stopError + ').'
      : cancelled ? 'Stopped' : failure ?? (code === 0 ? undefined : `Agent exited with ${signal ?? code}.`);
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
      requestStop();
      return stopError;
    },
  };
}

function startChatAgent(
  path: string,
  tools: PureTools,
  capture?: CaptureInvocation,
  sessionNonce?: string,
  roster: readonly string[] = [],
): Agents['start'] {
  return (profile, prompt, emit, priorTurn, required = false) => {
    const turn = priorTurn ?? randomUUID();
    const userAlreadyRecorded = priorTurn !== undefined;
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

    async function publish({ output, spoken: narration }: { output: string; spoken: string }): Promise<void> {
      if (cancelled) return;
      const spoken = signReply(agent, narration);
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
      if (!userAlreadyRecorded) await appendChatMessage(path, { turn, role: 'user', agent, text: prompt });
      if (cancelled) return;
      const selected = recent.filter((entry) => entry.role !== 'user' || entry.turn !== turn);
      const session = await tools.chatSession(prompt, { agent, invocation }, sessionNonce);
      if (cancelled) return;
      const maxPromptBytes = profile.transport !== 'openai' && profile.input === 'argument'
        ? MAX_ARGUMENT_PROMPT_BYTES
        : undefined;
      const scope = [
        'Active speakers: ' + roster.join(', ') + '. Hand off only to an active @id or @earthling.',
        profile.transport === 'openai' ? 'This profile uses the chat API.'
          : 'This profile runs a CLI. Its own tools depend on its sandbox and are separate from Desk tools.',
        'Never infer live room state or other speakers’ intentions from source code or a demo graph.',
        session.capabilities,
      ].join('\n');
      const buildPrompt = (reservedBytes = 0) => assemblePromptWithContext(
        prompt, selected, agent, priorTurn, required, scope,
        maxPromptBytes === undefined ? undefined : Math.max(0, maxPromptBytes - reservedBytes),
      );
      const initial = buildPrompt();
      const filteredSources = context?.recent.filter((entry) => entry.role !== 'user' || entry.turn !== turn);
      const createObserver = (id: string, promptText: string, includedCount: number): InvocationObserver | undefined =>
        capture === undefined || context === undefined || filteredSources === undefined ? undefined : capture({
          id, turn, profile, prompt: Buffer.from(promptText),
          context: {
            ...context,
            recent: filteredSources.slice(Math.max(0, filteredSources.length - includedCount)),
          },
        });
      const searchNotes: {
        readonly query: string;
        readonly matches: Awaited<ReturnType<typeof searchChatHistory>>;
        readonly instruction: string;
      }[] = [];
      const formatSearchNote = (entry: {
        readonly query: string;
        readonly matches: readonly unknown[];
        readonly instruction: string;
      }): string => '\n\nDESK_CHAT_SEARCH_RESULT '
        + JSON.stringify({ query: entry.query, matches: entry.matches })
        + entry.instruction;

      const publishReply = async (
        parts: ReturnType<typeof splitAgentReply> | StructuredReply, actions: StudioAction[] = [],
      ): Promise<void> => {
        const display = signReply(agent, parts.display);
        const spoken = signReply(agent, parts.spoken ?? plainSpeech(parts.display));
        let studioActions: readonly StudioAction[] = [];
        let studioError: string | undefined;
        try {
          if (actions.length) studioActions = await session.resolveStudio(actions);
        } catch (error) {
          studioError = error instanceof Error ? error.message : 'Studio track could not load.';
        }
        if (cancelled) return;
        await recordTurn('Reply', display);
        if (cancelled) return;
        await appendChatMessage(path, { turn, role: 'assistant', agent, text: display, spoken });
        if (cancelled) return;
        if ('sentences' in parts) {
          // Show validated display only. The terminal spoken value owns narration.
          const sentences = display === parts.display ? parts.sentences : [display];
          for (const [index, sentence] of sentences.entries()) {
            if (cancelled) return;
            emit({ type: 'agent.output', text: (index ? '\n' : '') + sentence, replyDelta: '' });
          }
        }
        if (!cancelled) emit({
          type: 'agent.ended', response: display, spoken, studioActions,
          ...('subtitles' in parts ? { subtitles: parts.subtitles } : {}),
          ...(studioError === undefined ? {} : { studioError }),
        });
      };

      const runWithPrompt = (currentPrompt: string, searchRemaining: number, activeObserver?: InvocationObserver): void => {
        let heldOutput = '';
        const receive = async (event: AgentEvent): Promise<void> => {
          if (cancelled) return;
          if (event.type === 'agent.output') {
            // CLI flushes can be clipped to a suffix. Hold ambiguous chunks
            // until the complete stdout is classified, including split fences.
            if (heldOutput || event.text.length >= AGENT_OUTPUT_LIMIT || /[\[{\x60]/u.test(event.text)) {
              heldOutput = (heldOutput + event.text).slice(-AGENT_OUTPUT_LIMIT);
            } else emit(event);
            return;
          }
          if (event.error) throw new Error(event.error);
          if (!event.response?.trim()) throw new Error('Agent returned an empty reply.');
          const route = await routeAgentTurn(event.response, { publish: publishReply }, cancellation.signal);
          if (cancelled || route === 'published') return;
          const reply = route === 'pass' ? '[PASS]' : event.response.trim();
          if (reply === 'DESK_CHAT_SEARCH' || reply.startsWith('DESK_CHAT_SEARCH ')) {
            if (searchRemaining <= 0) {
              reportError(new Error('Agent exceeded the 2-search chat log limit.'));
              return;
            }
            void (async () => {
              let args: Record<string, unknown> | undefined;
              try { args = object(JSON.parse(reply.slice('DESK_CHAT_SEARCH'.length).trim())); } catch { args = undefined; }
              if (!args || 'type' in args) throw new Error('Invalid Desk chat search.');
              const query = typeof args['query'] === 'string' ? args['query'] : '';
              const agentFilter = typeof args?.['agent'] === 'string' ? args['agent'] : undefined;
              const limit = typeof args?.['limit'] === 'number' ? args['limit'] : undefined;
              const matches = await searchChatHistory(path, {
                query,
                ...(agentFilter ? { agent: agentFilter } : {}),
                ...(limit !== undefined ? { limit } : {}),
              });
              if (cancelled) return;
              progress(`Searched chat log (${matches.length} ${matches.length === 1 ? 'match' : 'matches'})…`);
              const nextRemaining = searchRemaining - 1;
              const followUpInstruction = nextRemaining > 0
                ? '\nNow answer the conversation normally without calling DESK_CHAT_SEARCH again unless needed.'
                : '\nYour chat search allowance is exhausted. Answer the conversation directly without calling DESK_CHAT_SEARCH again.';
              let followUpPrompt: string;
              let followUpIncluded = initial.includedMessages;
              if (maxPromptBytes !== undefined) {
                const minBaseBytes = Buffer.byteLength(buildPrompt(maxPromptBytes).prompt, 'utf8');
                const totalNoteBudget = Math.max(0, maxPromptBytes - minBaseBytes);
                const emptyEntry = { query, matches: [] as typeof matches, instruction: followUpInstruction };
                const serializePrior = (): string => searchNotes.map(formatSearchNote).join('');
                while (Buffer.byteLength(serializePrior() + formatSearchNote(emptyEntry), 'utf8') > totalNoteBudget) {
                  const donor = searchNotes.find((entry) => entry.matches.length > 0);
                  if (donor === undefined) break;
                  donor.matches.shift();
                }
                const priorNotes = serializePrior();
                if (Buffer.byteLength(priorNotes + formatSearchNote(emptyEntry), 'utf8') > totalNoteBudget) {
                  reportError(new Error('Chat search note exceeded the argument-transport prompt budget.'));
                  return;
                }
                const boundedMatches: typeof matches = [];
                for (let index = matches.length - 1; index >= 0; index -= 1) {
                  const candidate = matches[index];
                  if (candidate === undefined) continue;
                  const trial = [candidate, ...boundedMatches];
                  const trialNote = formatSearchNote({ query, matches: trial, instruction: followUpInstruction });
                  if (Buffer.byteLength(priorNotes + trialNote, 'utf8') > totalNoteBudget) break;
                  boundedMatches.unshift(candidate);
                }
                searchNotes.push({ query, matches: boundedMatches, instruction: followUpInstruction });
                const allNotes = serializePrior();
                const rebuilt = buildPrompt(Buffer.byteLength(allNotes, 'utf8'));
                followUpPrompt = rebuilt.prompt + allNotes;
                followUpIncluded = rebuilt.includedMessages;
              } else {
                followUpPrompt = currentPrompt + '\n\nDESK_CHAT_SEARCH_RESULT '
                  + JSON.stringify({ query, matches })
                  + followUpInstruction;
              }
              runWithPrompt(followUpPrompt, nextRemaining, createObserver(randomUUID(), followUpPrompt, followUpIncluded));
            })().catch(reportError);
            return;
          }
          if (reply.startsWith('DESK_TOOL ')) {
            void session.finish(reply, { agent, invocation }, progress, cancellation.signal).then(publish).catch(reportError);
            return;
          }
          if (reply === '[PASS]') {
            if (required) {
              reportError(new Error('The mentioned agent returned [PASS] instead of a reply.'));
              return;
            }
            void (async () => {
              await recordTurn('Pass', reply);
              if (cancelled) return;
              await appendChatMessage(path, { turn, role: 'assistant', agent, text: 'Declined to speak.', disposition: 'declined' });
              if (!cancelled) emit({ type: 'agent.ended', declined: true });
            })().catch(reportError);
            return;
          }
          if (heldOutput) emit({ type: 'agent.output', text: heldOutput, replyDelta: '' });
          const studio = event.result || event.declined
            ? { display: event.response, actions: [] } : studioReply(event.response);
          await publishReply(splitAgentReply(studio.display), studio.actions);
        };
        child = startAgent(profile, currentPrompt, event => { void receive(event).catch(reportError); }, activeObserver);
      };

      runWithPrompt(initial.prompt, 2, createObserver(invocation, initial.prompt, initial.includedMessages));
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
    void recordTurn('Invoked', prompt).then(() => {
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

async function discoverOpenAiModels(profile: AgentProfile, signal?: AbortSignal): Promise<AgentProfile> {
  if (signal?.aborted || profile.transport !== 'openai' || (profile.models !== undefined && profile.models.length > 0)) {
    return profile;
  }
  const baseUrl = (profile.baseUrl ?? 'http://127.0.0.1:1234/v1').replace(/\/+$/u, '');
  try {
    const timeoutSignal = AbortSignal.timeout(800);
    const requestSignal = signal !== undefined ? AbortSignal.any([signal, timeoutSignal]) : timeoutSignal;
    const res = await fetch(`${baseUrl}/models`, { signal: requestSignal });
    if (!res.ok) return profile;
    const json: unknown = await res.json();
    const data = isObject(json) && Array.isArray(json['data']) ? json['data'] : [];
    const models = data
      .map((item) => (isObject(item) && typeof item['id'] === 'string' ? item['id'].trim() : ''))
      .filter((id) => id !== '');
    return models.length > 0 ? { ...profile, models } : profile;
  } catch {
    return profile;
  }
}

const interject: Listen = (profile, context, signal) => new Promise(resolve => {
  if (signal.aborted) return resolve(undefined);
  const child = startAgent(profile, listenerPrompt(profile.id, context), event => {
    if (event.type !== 'agent.ended') return;
    signal.removeEventListener('abort', cancel);
    resolve(signal.aborted || event.error ? undefined : parseInterjection(event.response ?? ''));
  }, undefined, true);
  function cancel(): void {
    child.dispose();
    resolve(undefined);
  }
  signal.addEventListener('abort', cancel, { once: true });
});

export function parsePreparedBid(raw: string, id: string): AgentBidResult {
  try {
    const records = parseAgentTurn(raw, true);
    if (!records) return parseFloorBid(raw);
    const bid = records.at(-1);
    if (records.length === 1 && bid?.type === 'pass') return { pass: true, score: 0 };
    if (records.length === 1 && bid?.type === 'bid') {
      return { pass: false, score: bid.score, prepared: signReply(id, bid.reply.trim()) };
    }
  } catch { /* Malformed proposals never become speech. */ }
  return { pass: true, score: 0, error: 'Invalid prepared reply.' };
}

function bidChatAgent(path: string): NonNullable<Agents['bid']> {
  return async (profile, window, signal): Promise<AgentBidResult> => {
    if (signal?.aborted) return { pass: true, score: 0 };
    try {
      const recent = await readChatContext(path);
      if (signal?.aborted) return { pass: true, score: 0 };
      const windowTurns = new Set(window.flatMap((entry) => (entry.turnId !== undefined ? [entry.turnId] : [])));
      const live = window.map((entry) => ({
        role: entry.sender.isHuman ? ('user' as const) : ('assistant' as const),
        agent: entry.sender.id,
        text: entry.text,
        turnId: entry.turnId,
      }));
      let merged: { readonly role: 'user' | 'assistant'; readonly agent: string; readonly text: string }[];
      if (windowTurns.size === 0) {
        const prior = recent
          .filter((entry) => entry.disposition !== 'declined')
          .map((entry) => ({ role: entry.role, agent: entry.agent, text: entry.text }));
        const dedupedPrior = live.length > 0 && prior.at(-1)?.text === live[0]?.text && prior.at(-1)?.role === live[0]?.role
          ? prior.slice(0, -1)
          : prior;
        merged = [
          ...dedupedPrior,
          ...live.map(({ role, agent, text }) => ({ role, agent, text })),
        ];
      } else {
        const firstIndexByTurn = new Map<string, number>();
        const lastIndexByTurn = new Map<string, number>();
        for (let idx = 0; idx < recent.length; idx += 1) {
          const entry = recent[idx];
          if (entry === undefined) continue;
          if (!firstIndexByTurn.has(entry.turn)) firstIndexByTurn.set(entry.turn, idx);
          lastIndexByTurn.set(entry.turn, idx);
        }
        merged = [];
        let cursor = 0;
        const flushNonWindowBefore = (limitExclusive: number): void => {
          while (cursor < limitExclusive && cursor < recent.length) {
            const rec = recent[cursor];
            if (rec !== undefined && rec.disposition !== 'declined' && !windowTurns.has(rec.turn)) {
              merged.push({ role: rec.role, agent: rec.agent, text: rec.text });
            }
            cursor += 1;
          }
        };
        const firstWindowIdx = recent.findIndex((entry) => windowTurns.has(entry.turn));
        if (firstWindowIdx > 0) {
          flushNonWindowBefore(firstWindowIdx);
        }
        for (const item of live) {
          if (item.turnId !== undefined) {
            const firstIdx = firstIndexByTurn.get(item.turnId);
            if (firstIdx !== undefined) {
              flushNonWindowBefore(firstIdx);
            }
          } else if (cursor > 0) {
            flushNonWindowBefore(recent.length);
          }
          merged.push({ role: item.role, agent: item.agent, text: item.text });
          if (item.turnId !== undefined) {
            const lastIdx = lastIndexByTurn.get(item.turnId);
            if (lastIdx !== undefined && cursor <= lastIdx) {
              cursor = lastIdx + 1;
            }
          }
        }
        flushNonWindowBefore(recent.length);
      }
      const combined = merged.slice(-RECENT_WINDOW_SIZE);
      const maxPromptBytes = profile.transport !== 'openai' && profile.input === 'argument'
        ? MAX_ARGUMENT_PROMPT_BYTES
        : undefined;
      const assembled = bidPromptWithContext(combined, profile.id, maxPromptBytes);
      return await new Promise<AgentBidResult>((resolve) => {
        if (signal?.aborted) {
          resolve({ pass: true, score: 0 });
          return;
        }
        let child: ReturnType<typeof startAgent> | undefined;
        let settled = false;
        const finish = (result: AgentBidResult): void => {
          if (settled) return;
          settled = true;
          signal?.removeEventListener('abort', onAbort);
          resolve(result);
        };
        const onAbort = (): void => {
          const diagnostic = child?.dispose();
          finish(typeof diagnostic === 'string'
            ? { pass: true, score: 0, stopError: diagnostic, error: 'Could not confirm agent stop (' + diagnostic + ').' }
            : { pass: true, score: 0 });
        };
        signal?.addEventListener('abort', onAbort, { once: true });
        child = startAgent(profile, assembled, (event) => {
          if (event.type !== 'agent.ended') return;
          if (signal?.aborted) {
            finish({ pass: true, score: 0 });
            return;
          }
          if (event.error !== undefined) {
            finish({ pass: true, score: 0, error: event.error });
            return;
          }
          finish(parsePreparedBid(event.response ?? '', profile.id));
        });
      });
    } catch (error) {
      if (signal?.aborted) return { pass: true, score: 0 };
      return { pass: true, score: 0, error: error instanceof Error ? error.message : 'Bid request failed.' };
    }
  };
}

export async function openAgents(
  capture?: CaptureInvocation,
  emitTick?: TickArtifactSink,
  options?: { readonly sessionNonce?: string; readonly signal?: AbortSignal },
): Promise<Agents> {
  const tools = openPureTools(emitTick);
  const logPath = resolve(chatLogPath());
  const projection = tools.project.chatProjection(logPath);
  const start = startChatAgent(logPath, tools, capture, options?.sessionNonce);
  const bid = bidChatAgent(logPath);
  const roomSession = randomUUID();
  // Emergency interlock only. The next submission must reconcile an uncertain
  // Stop with the verified project before it can acquire any floor authority.
  type Stop = RoomRecord & { fact: Extract<RoomRecord['fact'], { kind: 'cancel' }> };
  const unconfirmedStops = new Set<Stop>();
  let stopping: Promise<void> = Promise.resolve();
  function queueStop<T>(operation: () => Promise<T>) {
    const result = stopping.then(operation);
    stopping = result.then(() => undefined, () => undefined);
    return result;
  }
  function requireConfirmedStops() {
    if (unconfirmedStops.size) throw Error('A Stop still needs reconciliation.');
  }
  async function reconcileStops() {
    for (const room of unconfirmedStops) {
      const state = await tools.project.read();
      const recovery = { ...room, fact: { ...room.fact, recovered: true as const } };
      const found = state.activity.some((row, index) => row.actor === 'desk'
        && (isDeepStrictEqual(row.room, room) || isDeepStrictEqual(row.room, recovery))
        && state.ticks[index]?.posture === 'committed' && !!state.ticks[index]?.commitId);
      if (!found) await persistRoom(recovery);
      unconfirmedStops.delete(room);
    }
  }
  const recordUserTurn: NonNullable<Agents['recordUserTurn']> = (
    prompt, agent = 'floor', turnId, submissionId = randomUUID(), mentions = [],
  ) => deliverSubmission(projection, submissionId, async () => {
    if (unconfirmedStops.size) await queueStop(reconcileStops);
    requireConfirmedStops();
    const turn = turnId ?? randomUUID();
    const fact = { kind: 'human', submissionId, agent, text: prompt, mentions: [...mentions], projection } as const;
    const room = { session: roomSession, recordedAtMs: Date.now(), turn, fact };
    let published = true;
    const state = await tools.project.change('human:local', {
      action: 'activity', name: 'turn', detail: 'Message sent', room,
    }, submissionId).catch(async () => {
      // An acknowledgement can be lost after Echo has durably published the post.
      published = false;
      return tools.project.read();
    });
    const index = humanPostIndex(state.activity, submissionId);
    const activity = state.activity[index];
    const committed = activity?.room;
    const tick = state.ticks[index];
    if (activity?.actor !== 'human:local' || !committed?.turn || !isDeepStrictEqual(committed.fact, fact)
      || (published && !isDeepStrictEqual(committed, room)) || (turnId !== undefined && committed.turn !== turnId)
      || tick?.posture !== 'committed' || !tick.commitId) {
      throw Error('Missing or conflicting human post receipt.');
    }
    try {
      await appendChatMessage(logPath, { turn: committed.turn, role: 'user', agent, text: prompt, projection, submissionId }, !published);
    } catch {
      // The context copy cannot revoke a committed human post.
      process.emitWarning('Desk could not copy the committed message to the chat log.');
    }
    return committed.turn;
  });
  const verifyHumanPost: NonNullable<Agents['verifyHumanPost']> = async (post, turn) => {
    const state = await tools.project.read();
    const index = humanPostIndex(state.activity, post.submissionId);
    const fact = state.activity[index]?.room?.fact;
    const commitId = state.ticks[index]?.commitId;
    if (!commitId || !isDeepStrictEqual(fact, { kind: 'human', ...post, projection })) {
      throw Error('Missing or conflicting human submission.');
    }
    const reference = { submissionId: post.submissionId, commitId };
    requireConfirmedStops();
    requireCurrentHuman(state, roomSession, turn, reference);
    return reference;
  };
  const verifyRoomRelease: NonNullable<Agents['verifyRoomRelease']> = async (intent, turn) => {
    const state = await tools.project.read();
    requireConfirmedStops();
    requireCurrentHuman(state, roomSession, turn, intent.human);
    const index = state.activity.findLastIndex(({ room }) => room?.session === roomSession
      && (room.fact.kind === 'prepare' || room.fact.kind === 'decision'));
    const entry = state.activity[index];
    const tick = state.ticks[index];
    if (entry?.actor !== 'desk' || entry.room?.turn !== turn || !isDeepStrictEqual(entry.room.fact, intent)
      || tick?.posture !== 'committed' || !tick.commitId) throw Error('Missing or stale floor release.');
  };
  const abandonRecordedTurn: NonNullable<Agents['abandonRecordedTurn']> = () => {};
  const toolShelf = () => tools.shelf();
  async function persistRoom(room: RoomRecord) {
    const detail = describeRoom(room.fact).map(row => row.text).join(' · ');
    const state = await tools.project.change('desk', { action: 'activity', name: 'floor', detail, room }, roomSession);
    const committed = state.activity.at(-1);
    const tick = state.ticks.at(-1);
    if (committed?.actor !== 'desk' || !committed.room || !isDeepStrictEqual(committed.room, room)
      || tick?.posture !== 'committed' || !tick.commitId) throw Error('Missing room ledger receipt.');
    return committed.room.fact;
  }
  const recordRoom: NonNullable<Agents['recordRoom']> = async (fact, turn) => {
    const basis = { session: roomSession, recordedAtMs: Date.now(), ...(turn ? { turn } : {}) };
    if (fact.kind === 'prepare' || fact.kind === 'decision') requireConfirmedStops();
    if (fact.kind !== 'cancel') return persistRoom({ ...basis, fact });
    const stop = { ...basis, fact };
    unconfirmedStops.add(stop);
    return queueStop(async () => {
      const committed = await persistRoom(stop);
      unconfirmedStops.delete(stop);
      return committed;
    });
  };
  const xdg = process.env['XDG_CONFIG_HOME'];
  const root = xdg && isAbsolute(xdg) ? xdg : join(homedir(), '.config');
  const configured = process.env['DESK_AGENTS_CONFIG'];
  const path = configured ?? join(root, 'desk', 'agents.json');
  try {
    const config: unknown = JSON.parse(await readFile(path, 'utf8'));
    const profiles = await Promise.all(parseAgentProfiles(config).map((profile) => discoverOpenAiModels(profile, options?.signal)));
    const rawDefaultAgent = isObject(config) ? config['defaultAgent'] : undefined;
    let validDefaultAgent: string | undefined;
    let staleDefaultWarning: string | undefined;
    if (rawDefaultAgent !== undefined) {
      if (typeof rawDefaultAgent === 'string' && profiles.some(({ id }) => id === rawDefaultAgent)) {
        validDefaultAgent = rawDefaultAgent;
      } else {
        staleDefaultWarning = 'Agent configuration: defaultAgent must name a configured profile; ignoring stale defaultAgent.';
      }
    }
    const agents: Agents = {
      profiles, recordRoom, verifyHumanPost, verifyRoomRelease,
      interject,
      recordPrepared: (turn, agent, text) => appendChatMessage(logPath, { turn, agent, role: 'assistant', text, spoken: plainSpeech(text) }),
      recordInterjection: (turn, agent, text) => appendChatMessage(logPath, { turn, agent, role: 'assistant', text }),
      start: startChatAgent(logPath, tools, capture, options?.sessionNonce, profiles.map(profile => profile.id)),
      bid,
      recordUserTurn,
      abandonRecordedTurn,
      project: tools.project,
      toolShelf,
      ...(validDefaultAgent !== undefined ? { defaultAgent: validDefaultAgent } : {}),
      ...(staleDefaultWarning !== undefined ? { configError: staleDefaultWarning } : {}),
    };
    if (options?.signal?.aborted) return agents;
    try {
      await syncKittensToWarp(profiles, tools.project, randomUUID(), options?.signal);
      return agents;
    } catch (error) {
      // A missing file evaluator limits identity persistence and project files.
      // Keep ordinary chat usable and report the degraded capability in Settings.
      if (isObject(error) && error['code'] === 'ENOENT' && typeof error['path'] === 'string'
          && error['path'].endsWith('/files/std-files')) {
        return { ...agents, kittenSyncWarning: 'Kitten sync unavailable. Install std-files for project files.' };
      }
      const syncWarning = 'Kitten sync failed. ' + (error instanceof Error ? error.message : 'Project unavailable.');
      return {
        ...agents,
        configError: staleDefaultWarning !== undefined ? `${staleDefaultWarning} ${syncWarning}` : syncWarning,
      };
    }
  } catch (error) {
    if (configured === undefined && isObject(error) && error['code'] === 'ENOENT') return { profiles: [], start, bid, recordRoom, recordUserTurn, abandonRecordedTurn, project: tools.project, toolShelf };
    return { profiles: [], start, bid, recordRoom, recordUserTurn, abandonRecordedTurn, project: tools.project, toolShelf, configError: `Agent configuration: ${error instanceof Error ? error.message : 'unavailable'}` };
  }
}
