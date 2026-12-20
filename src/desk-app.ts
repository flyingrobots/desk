import { ProjectEditor, type OpenEditor, type EditorEvent } from './ui/project-editor.js';
import type { Collaboration, ProjectState } from './project.js';
import { avatarButtons, drawProject, initialProject, paintButtons, projectRows, type ProjectPanel } from './ui/project-drawer.js';
import { isToolCommand, TOOL_HELP } from './pure-tool-protocol.js';
import type { ReadPaste } from './ui/terminal-keys.js';
import { plainSpeech } from './agent-reply.js';
import { createRecordListBlock, type RecordSnapshot } from './blocks/record-list.js';
import { chatDrawerSize, paintChatControl } from './ui/chat-drawer.js';
import { agentColor } from './ui/agent-colors.js';
import { REACTION_SECONDS } from './ui/agent-faces.js';
import type { Speech } from './speech.js';
import { sanitizePlainTerminalText, stringToSurface, type BijouContext } from '@flyingrobots/bijou';
import {
  createInputStack, createNotificationState, isKeyMsg, isMouseMsg, isPulseMsg, isResizeMsg,
  notificationsNeedTick, pushNotification, quit, renderNotificationStack, tickNotifications,
  type App, type Cmd, type CommandPaletteState, type KeyMsg, type NotificationState,
} from '@flyingrobots/bijou-tui';
import {
  AGENT_OUTPUT_LIMIT, FLOOR_MODE_INFO, mentionedSpeaker, nextFloorMode, routePrompt,
  type AgentEvent, type AgentProfile, type AgentRun, type Agents, type FloorMode,
} from './agents.js';
import type { AmbientPort } from './node-ambient.js';
import { parseStudioActions, type StudioAction } from './studio-bridge.js';
import { drawAgentOutput, scrollAgentOutput } from './ui/agent-output.js';
import { editDraft } from './blocks/text-entry.js';
import type { HistorySnapshot, ReadHistory } from './parley-history.js';
import type { DeskEngine, DraftChanged, PromptSubmitted } from './desk-engine.js';
import { createWorkspaceSurface, lowerWorkspace, splitDraft } from './ui/bijou-workspace.js';
import { drawDebugPalette, openDebugPalette, updateDebugPalette, type DeskView } from './ui/debug-palette.js';
import { drawThemePlayground, scrollThemePlayground } from './ui/theme-playground.js';
import {
  controls, mixerLayout, studioBodyLayout, drawSynthStudioDrawer, initialSynthStudio, slideSynthStudio, type SynthStudioState,
} from './ui/synth-studio-drawer.js';
import {
  createHistoryRenderer, historyKey, historyMouse, historyWidths, initialHistoryPanel, resizeHistory,
  slideHistory, updateHistory, type HistoryPanel,
} from './ui/history-panel.js';
import { drawMeshFlyby } from './ui/bunny-flyby.js';
import { drawPromptFlash, PROMPT_FLASH_SECONDS, readingSeconds } from './ui/prompt-flash.js';
import {
  drawSettings, initialSettings, moveSettings, selectSettingsRow, settingsContext,
  selectedSetting, settingsKey, settingsWidths, slideSettings, type SettingsPanel,
} from './ui/settings.js';
import { drawerProgress, drawerVisibleWidth } from './ui/drawer-motion.js';
import { arrivingKnotDistance, drawKittenStage, drawKnotPair, hitTestKittenSlot, KNOT_ARRIVAL_SECONDS, knotPairInset, type BrailleMesh } from './ui/torus-knot.js';
import { paintStarfield, STARFIELD_FRAME_SECONDS } from './ui/starfield.js';
import { cycleView, dismissView, focusView, initialViewFocus, type ViewFocus } from './ui/view-focus.js';

const SPEECH_START_IMPULSE = 12;
const MAX_OPEN_FLOOR_REPLIES = 6;

type SpeechEvent = { type: 'speech.caption'; id: number; text: string }
  | { type: 'speech.level'; id: number; level: number | null; progress?: number | undefined } | { type: 'speech.done'; id: number; error?: string } | { type: 'speech.setup'; service?: Speech };
type Message = EditorEvent | { type: 'studio.track_ended'; error?: string | undefined; restoreAmbient?: boolean | undefined; restoreTrackName?: string | undefined } | { type: 'studio.ambient_ended'; error: string } | { type: 'project.snapshot'; saving?: boolean; state?: ProjectState; error?: string } | { type: 'terminal.paste'; text: string } | { type: 'chat.snapshot'; snapshot: RecordSnapshot } | SpeechEvent | DraftChanged | PromptSubmitted | AgentEvent | { type: 'history.snapshot'; snapshot: HistorySnapshot } | { type: 'floor.bid.done'; round: number; hands: readonly string[]; failures?: readonly { readonly id: string; readonly error: string }[] } | { type: 'floor.parallel.ended'; round: number; id: string; event: Extract<AgentEvent, { type: 'agent.ended' }> };
type InputAction = KeyMsg | 'open-editor' | 'close-editor' | 'studio' | 'jim';

interface Model {
  columns: number;
  rows: number;
  text: string;
  basis?: string | undefined;
  cursor: number;
  editorLayer: number | undefined;
  settings: SettingsPanel;
  project: ProjectPanel;
  fps?: number | undefined;
  agentRun?: AgentRun | undefined;
  agentOffset: number;
  agentTurn: number;
  reactionAge?: number | undefined;
  agentNotice?: string | undefined;
  view: DeskView;
  palette: CommandPaletteState | undefined;
  themeScroll: number;
  starTime: number;
  speechRotation: readonly [number, number];
  spinImpulse: readonly [number, number];
  queuedMessages: readonly { text: string; selected?: string | undefined }[];
  speechLevel?: number | null | undefined;
  knotArrivalTime: number;
  history: HistoryPanel;
  chat: HistoryPanel;
  studio: SynthStudioState;
  focus: ViewFocus;
  cursorTime: number;
  composerProgress: number;
  floorMode: FloorMode;
  raisedHands: readonly string[];
  notifications: NotificationState<Message>;
  notificationTime: number;
  flash?: { text: string; age: number; reply?: true; parallel?: true; speechId?: number; voice?: string; caption?: string; progress?: number | undefined; duration?: number } | undefined;
}

function drawerLayout(columns: number, settings: SettingsPanel, history: HistoryPanel, project: ProjectPanel) {
  const left = settingsWidths(columns, settings.progress);
  const full = Math.min(78, Math.floor(columns * 0.46));
  const visible = drawerVisibleWidth(full, project.progress);
  const inset = left.visible + visible;
  const right = historyWidths(columns, history.progress);
  const rightLimit = Math.max(0, columns - inset - Math.max(1, Math.floor(columns / 4)));
  const historyWidth = Math.min(right.visible, rightLimit);
  return {
    settings: left,
    history: { full: Math.min(right.full, rightLimit), visible: historyWidth },
    workspace: columns - inset - historyWidth, inset, project: { full, visible },
  };
}

export function createCosmosRuntime(
  ctx: BijouContext, engine: DeskEngine, readHistory: ReadHistory = async () => ({ status: 'missing' }),
  agents?: Agents, flybys: readonly BrailleMesh[] = [], speech?: Speech, bunnySeed = 0, readChat: () => Promise<RecordSnapshot> = async () => ({ status: 'missing' }), readPaste?: ReadPaste, ambient?: AmbientPort, openJim?: OpenEditor,
): App<Model, Message> {
  let editor: ProjectEditor | undefined;
  let beforeJim = initialViewFocus.active;
  const renderWorkspace = lowerWorkspace();
  let activeContext = settingsContext(ctx, initialSettings.light);
  let fpsElapsed = 0;
  let renderedFrames = 0;
  let pendingStarTime = 0;
  let speechService = speech;
  let speechLifetime = new AbortController();
  let activeGeneration = 0;
  let nextSpeechId = 0;
  let activeAgent: ReturnType<Agents['start']> | undefined;
  let nextSpeaker: string | undefined;
  let followUp: { profile: AgentProfile; prompt: string; priorTurn?: string; required?: boolean } | undefined;
  let exchange: { prompt: string; first: string; priorTurn?: string; replies: number; spoken: Set<string>; declined: Set<string>; solo?: boolean } | undefined;
  let earthlingNext = false;
  let bidRound = 0;
  let bidHandles: { dispose(): void }[] = [];
  let parallelRound = 0;
  const parallelHandles = new Map<string, { dispose(): void }>();
  let parallelQueue: { readonly id: string; readonly event: Extract<AgentEvent, { type: 'agent.ended' }> }[] = [];
  const buttonAgents = agents?.profiles.length ? agents.profiles.slice(0, 3).map(p => p.id) : undefined;
  const codex = agents?.profiles.find(({ id }) => id === 'codex');
  const agy = agents?.profiles.find(({ id }) => id === 'agy');
  const local = agents?.profiles.find(profile => profile.id === 'local' && profile.transport === 'openai');
  // Keep other configured endpoints out of automatic conversation routing.
  const rotation = [codex, agy, local].flatMap(profile => profile ? [profile.id] : []);

  function configuredAgent(profile: AgentProfile, settings: SettingsPanel): AgentProfile {
    const selected = settings.modelChoices?.get(profile.id) ?? profile.model ?? profile.models?.[0];
    return selected === undefined ? profile : {
      ...profile, model: selected, args: profile.args.map((arg) => arg === '{model}' ? selected : arg),
    };
  }

  function warmSpeech(engine: string | undefined): void {
    if (engine !== undefined) void speechService?.warm?.(engine, speechLifetime.signal).catch(() => undefined);
  }

  function launchAgent(profile: AgentProfile, prompt: string, emit: (event: AgentEvent) => void, priorTurn?: string, required = false): AgentEvent | undefined {
    try {
      const generation = ++activeGeneration;
      activeAgent = agents?.start(profile, prompt, (event) => {
        if (generation === activeGeneration) emit(event);
      }, priorTurn, required);
      return undefined;
    } catch (error) {
      return { type: 'agent.ended', error: error instanceof Error ? error.message : 'Agent could not start.' };
    }
  }

  function clearFloorState(): void {
    bidRound += 1;
    for (const handle of bidHandles) handle.dispose();
    bidHandles = [];
    parallelRound += 1;
    for (const handle of parallelHandles.values()) handle.dispose();
    parallelHandles.clear();
    parallelQueue = [];
  }

  function stopActiveWork(model: Model): [Model, Cmd<Message>[]] {
    const busy = model.agentRun?.running || model.flash?.speechId !== undefined
      || followUp !== undefined || model.queuedMessages.length > 0
      || model.raisedHands.length > 0 || bidHandles.length > 0 || parallelHandles.size > 0 || parallelQueue.length > 0;
    if (!busy) return [model, []];
    activeGeneration += 1;
    clearFloorState();
    followUp = undefined;
    exchange = undefined;
    earthlingNext = false;
    activeAgent?.dispose();
    activeAgent = undefined;
    speechLifetime.abort();
    speechLifetime = new AbortController();
    return [{
      ...model, queuedMessages: [], raisedHands: [], flash: undefined, speechLevel: undefined, reactionAge: 0,
      agentRun: model.agentRun === undefined ? undefined : { ...model.agentRun, running: false, error: 'Stopped' },
    }, []];
  }

  function startBidCmd(
    candidates: readonly AgentProfile[],
    settings: SettingsPanel,
    prompt: string,
    priorTurn: string | undefined,
  ): Cmd<Message> {
    const round = ++bidRound;
    for (const handle of bidHandles) handle.dispose();
    bidHandles = [];
    return (emit) => {
      if (agents?.bid === undefined) {
        emit({ type: 'floor.bid.done', round, hands: candidates.map(p => p.id) });
        return undefined;
      }
      const handles = candidates.map((profile) => agents.bid!(configuredAgent(profile, settings), prompt, priorTurn));
      bidHandles = handles;
      void Promise.all(handles.map(async (handle, index) => {
        const id = candidates[index]?.id;
        try {
          const result = await handle.promise;
          return { id, result };
        } catch (error) {
          return { id, result: { hand: false, error: error instanceof Error ? error.message : 'Bid request failed.' } };
        }
      })).then((entries) => {
        if (round !== bidRound) return;
        bidHandles = [];
        const hands: string[] = [];
        const failures: { readonly id: string; readonly error: string }[] = [];
        for (const { id, result } of entries) {
          if (id === undefined) continue;
          if (result.error !== undefined) failures.push({ id, error: result.error });
          else if (result.hand) hands.push(id);
        }
        emit({ type: 'floor.bid.done', round, hands, ...(failures.length > 0 ? { failures } : {}) });
      });
      return undefined;
    };
  }

  function callOnSpeaker(model: Model, id: string, required = false): [Model, Cmd<Message>[]] {
    const profile = agents?.profiles.find((candidate) => candidate.id === id);
    if (profile === undefined || exchange === undefined || model.agentRun?.running) return [model, []];
    if (exchange.replies >= MAX_OPEN_FLOOR_REPLIES) {
      exchange = undefined;
      return [{ ...model, raisedHands: [] }, []];
    }
    const currentExchange = exchange;
    if (currentExchange.first === '') currentExchange.first = id;
    const raisedHands = model.raisedHands.filter((hand) => hand !== id);
    if (model.flash?.speechId !== undefined) {
      speechLifetime.abort();
      speechLifetime = new AbortController();
    }
    const launch: Cmd<Message> = (emit) => launchAgent(
      configuredAgent(profile, model.settings),
      currentExchange.prompt,
      (event) => {
        if (event.type === 'agent.ended' && currentExchange.priorTurn === undefined && activeAgent?.turnId !== undefined) {
          currentExchange.priorTurn = activeAgent.turnId;
        }
        emit(event);
      },
      currentExchange.priorTurn,
      required,
    );
    return [{
      ...model, view: 'workspace', flash: undefined, speechLevel: undefined,
      raisedHands, agentOffset: 0, agentNotice: undefined,
      agentTurn: model.agentTurn + 1, reactionAge: undefined,
      agentRun: { id, output: '', running: true },
    }, [launch]];
  }
  const renderHistory = createHistoryRenderer();
  const renderChat = createRecordListBlock({
    title: 'Chat log', list: 'Messages', empty: 'No messages yet', missing: 'No messages yet',
    unavailable: 'Chat log could not be read', loading: 'Reading chat log…',
  });
  let latestDraft: DraftChanged | undefined;
  let chatPollTime = 0;
  let chatReadPending = false;

  function refreshChat(commands: Cmd<Message>[]): void {
    if (chatReadPending) return;
    chatReadPending = true;
    chatPollTime = 0;
    commands.push(async () => {
      try { return { type: 'chat.snapshot', snapshot: await readChat() }; }
      catch { return { type: 'chat.snapshot', snapshot: { status: 'unavailable' } }; }
    });
  }

  function toggleChat(model: Model): [Model, Cmd<Message>[]] {
    if (chatDrawerSize(model.rows, 1).height === 0) return [model, []];
    const open = !model.chat.open;
    const commands: Cmd<Message>[] = [];
    if (open) refreshChat(commands);
    const focus = open ? focusView(model.focus, 'chat') : dismissView(model.focus, 'chat');
    return [{ ...model, view: 'workspace', focus, chat: { ...model.chat, open } }, commands];
  }

  function refreshProject(change?: Collaboration): Cmd<Message> {
    return async () => {
      try {
        const project = agents?.project;
        if (!project) return { type: 'project.snapshot', saving: !!change, error: 'No project connected.' };
        const state = await (change ? project.contribute(change) : project.read());
        return { type: 'project.snapshot', saving: !!change, state };
      } catch (error) {
        return { type: 'project.snapshot', saving: !!change, error: error instanceof Error ? error.message : 'Project unavailable' };
      }
    };
  }

  function toggleProject(model: Model, agent: string): [Model, Cmd<Message>[]] {
    const open = !model.project.open || model.project.agent !== agent;
    const project = { ...model.project, open, agent, tab: 'live' as const, offset: 0 };
    return [{ ...model, project }, open ? [refreshProject()] : []];
  }

  function openEditor(model: Model): Model {
    const editorLayer = model.editorLayer ?? input.push({
      handle: (key) => key.key === 'escape' && !key.ctrl && !key.alt ? 'close-editor' : key,
    }, { name: 'text-entry' });
    return { ...model, editorLayer, cursorTime: 0, focus: focusView(model.focus, 'main') };
  }
  let historyPollTime = 0;
  let historyReadPending = false;
  function refreshHistory(commands: Cmd<Message>[]): void {
    if (historyReadPending) return;
    historyReadPending = true;
    historyPollTime = 0;
    commands.push(async () => {
      try {
        return { type: 'history.snapshot', snapshot: await readHistory() };
      } catch {
        return { type: 'history.snapshot', snapshot: { status: 'unavailable' } };
      }
    });
  }
  function clearCustomTrack(
    studio: SynthStudioState,
    activeTrackName = initialSynthStudio.spec.activeTrackName,
  ): SynthStudioState {
    return {
      ...studio,
      customTrackPlaying: false,
      looping: false,
      patches: undefined,
      spec: { ...studio.spec, activeTrackName },
    };
  }
  function applySettings(model: Model, settings: SettingsPanel): Model {
    if (settings === model.settings) return model;
    if (settings.agent !== model.settings.agent) nextSpeaker = undefined;
    if (settings.speechEngine !== model.settings.speechEngine) {
      warmSpeech(settings.speechEngine);
      settings = { ...settings, speechStatus: undefined };
    }
    let studio = model.studio;
    if (settings.ambientMusic !== model.settings.ambientMusic) {
      if (settings.ambientMusic) {
        ambient?.start();
        if (studio.mix) ambient?.setParams(studio.mix);
      } else {
        ambient?.stop();
      }
      if (studio.customTrackPlaying) {
        studio = clearCustomTrack(studio);
      }
    }
    if (settings.light !== model.settings.light) activeContext = settingsContext(ctx, settings.light);
    const focus = settings.open ? model.focus : dismissView(model.focus, 'settings');
    if (settings.fpsVisible === model.settings.fpsVisible) return { ...model, settings, studio, focus };
    fpsElapsed = 0;
    renderedFrames = 0;
    return { ...model, settings, studio, focus, fps: settings.fpsVisible ? 0 : undefined };
  }
  function togglePlayback(model: Model): Model {
    if (model.studio.customTrackPlaying) {
      ambient?.stopTrack?.();
      return { ...model, studio: clearCustomTrack(model.studio) };
    }
    if (model.settings.ambientMusic === undefined) return model;
    return applySettings(model, { ...model.settings, ambientMusic: !model.settings.ambientMusic });
  }

  function adjustMixer(model: Model, index: number, value: number): Model {
    const control = controls[index];
    if (!control) return model;
    const params = { [control.field]: Math.max(0, Math.min(1, Math.round(value * 100) / 100)) };
    ambient?.setParams(params);
    return { ...model, studio: { ...model.studio, mixer: index, mix: { ...model.studio.mix, ...params } } };
  }

  const input = createInputStack<KeyMsg, InputAction>();
  input.push({
    handle(msg) {
      if (msg.ctrl || msg.alt || msg.shift) return undefined;
      if (msg.key === 'i') return 'open-editor';
      return undefined;
    },
  }, { name: 'workspace' });

  function openTools(model: Model, clearDraft = false): [Model, Cmd<Message>[]] {
    if (model.agentRun?.running) return [model, []];
    if (clearDraft && model.editorLayer !== undefined) input.remove(model.editorLayer);
    const commands: Cmd<Message>[] = [(emit) => {
      if (clearDraft) engine.dispatch({ type: 'draft.replace', text: '', basis: model.basis });
      void (agents?.toolShelf?.() ?? Promise.resolve(TOOL_HELP)).then((output) => {
        emit({ type: 'agent.output', text: output, replace: true });
        emit({ type: 'agent.ended' });
      }, (error: unknown) => emit({ type: 'agent.ended', error: error instanceof Error ? error.message : 'Tool shelf unavailable.' }));
      return undefined;
    }];
    return [{
      ...model, view: 'agent-output', agentOffset: 0, agentNotice: undefined,
      editorLayer: clearDraft ? undefined : model.editorLayer, focus: focusView(model.focus, 'main'),
      agentRun: { id: 'Desk tools', output: '', running: true, tool: 'shelf' },
    }, commands];
  }

  function submitPrompt(model: Model, text: string, selected: string | undefined, clearDraft: boolean): [Model, Cmd<Message>[]] {
    clearFloorState();
    followUp = undefined;
    exchange = undefined;
    const { id: prefix, prompt } = routePrompt(text, undefined);
    if (prefix === undefined && prompt.trim() === '/tools') return openTools(model, clearDraft);
    const tools = isToolCommand(prompt);
    const mention = tools ? undefined : mentionedSpeaker(text);
    const addressed = prefix ?? (mention === 'earthling' ? undefined : mention);
    earthlingNext = false;
    const both = !tools && addressed === 'both' && codex !== undefined && agy !== undefined;
    const openFloor = !tools && addressed === undefined && selected !== undefined
      && model.floorMode !== 'rotation' && (agents?.profiles.length ?? 0) > 0;
    const rotate = !tools && addressed === undefined && model.floorMode === 'rotation'
      && selected !== undefined && rotation.length > 1 && rotation.includes(selected);

    if (openFloor && agents !== undefined) {
      if (prompt.trim() === '') {
        return [{ ...model, view: 'agent-output', agentNotice: 'Enter a prompt for the agent.' }, []];
      }
      if (clearDraft && model.editorLayer !== undefined) input.remove(model.editorLayer);
      const profiles = agents.profiles;
      const baseModel: Model = {
        ...model, view: 'workspace', flash: undefined, raisedHands: [],
        editorLayer: clearDraft ? undefined : model.editorLayer,
        focus: clearDraft && model.chat.open ? focusView(model.focus, 'chat') : model.focus,
        agentOffset: 0, agentNotice: undefined, reactionAge: undefined,
      };
      if (model.floorMode === 'parallel') {
        const round = ++parallelRound;
        const cmd: Cmd<Message> = (emit) => {
          const submitted = engine.dispatch({ type: 'prompt.submit', text: prompt });
          if (submitted === undefined) return { type: 'agent.ended', error: 'Rust declined the prompt.' };
          if (clearDraft) engine.dispatch({ type: 'draft.replace', text: '', basis: model.basis });
          exchange = { prompt: submitted.text, first: profiles[0]?.id ?? '', replies: 0, spoken: new Set(), declined: new Set() };
          let sharedTurn: string | undefined;
          for (const profile of profiles) {
            let finished = false;
            try {
              const handle = agents.start(configuredAgent(profile, model.settings), submitted.text, (event) => {
                if (round !== parallelRound) return;
                if (event.type === 'agent.ended') {
                  finished = true;
                  parallelHandles.delete(profile.id);
                  emit({ type: 'floor.parallel.ended', round, id: profile.id, event });
                }
              }, sharedTurn, false);
              sharedTurn ??= handle.turnId;
              if (sharedTurn !== undefined && exchange !== undefined) exchange.priorTurn ??= sharedTurn;
              if (!finished && round === parallelRound) parallelHandles.set(profile.id, handle);
            } catch (error) {
              emit({
                type: 'floor.parallel.ended',
                round,
                id: profile.id,
                event: { type: 'agent.ended', error: error instanceof Error ? error.message : 'Agent could not start.' },
              });
            }
          }
          return undefined;
        };
        return [baseModel, [cmd]];
      }
      const bidCmd: Cmd<Message> = (emit, capabilities) => {
        const submitted = engine.dispatch({ type: 'prompt.submit', text: prompt });
        if (submitted === undefined) return { type: 'agent.ended', error: 'Rust declined the prompt.' };
        if (clearDraft) engine.dispatch({ type: 'draft.replace', text: '', basis: model.basis });
        const currentExchange: NonNullable<typeof exchange> = { prompt: submitted.text, first: '', replies: 0, spoken: new Set(), declined: new Set() };
        exchange = currentExchange;
        if (agents.recordUserTurn !== undefined) {
          const round = ++bidRound;
          let cancelled = false;
          bidHandles = [{ dispose() { cancelled = true; } }];
          void agents.recordUserTurn(submitted.text).then(
            (turnId) => {
              if (cancelled || round !== bidRound || exchange !== currentExchange) return;
              currentExchange.priorTurn = turnId;
              startBidCmd(profiles, model.settings, submitted.text, turnId)(emit, capabilities);
            },
            () => {
              if (cancelled || round !== bidRound || exchange !== currentExchange) return;
              startBidCmd(profiles, model.settings, submitted.text, undefined)(emit, capabilities);
            },
          );
          return undefined;
        }
        return startBidCmd(profiles, model.settings, submitted.text, undefined)(emit, capabilities);
      };
      return [baseModel, [bidCmd]];
    }

    const id = rotate ? nextSpeaker ?? selected : both ? (selected === agy.id ? agy.id : codex.id) : addressed ?? selected;
    if (id === undefined && tools) {
      return [{ ...model, view: 'agent-output', agentNotice: `Choose a configured agent. ${TOOL_HELP}` }, []];
    }
    if (id === undefined) {
      return [{ ...model, view: 'workspace', raisedHands: [] }, [() => {
        const submitted = engine.dispatch({ type: 'prompt.submit', text: prompt });
        if (submitted !== undefined && clearDraft) engine.dispatch({ type: 'draft.replace', text: '', basis: model.basis });
        return submitted;
      }]];
    }
    const profile = agents?.profiles.find((candidate) => candidate.id === id);
    const notice = model.agentRun?.running ? 'An agent is already running.'
      : profile === undefined ? `Unknown agent: @${id}` : prompt.trim() === '' ? 'Enter a prompt for the agent.' : undefined;
    if (notice !== undefined || profile === undefined || agents === undefined) {
      return [{ ...model, view: 'agent-output', agentNotice: notice }, []];
    }
    if (clearDraft && model.editorLayer !== undefined) input.remove(model.editorLayer);
    const launch: Cmd<Message> = (emit) => {
      try {
        const submitted = engine.dispatch({ type: 'prompt.submit', text: prompt });
        if (submitted === undefined) return { type: 'agent.ended', error: 'Rust declined the prompt.' };
        if (clearDraft) engine.dispatch({ type: 'draft.replace', text: '', basis: model.basis });
        const required = addressed !== undefined;
        const result = launchAgent(configuredAgent(profile, model.settings), submitted.text, emit, undefined, required);
        const priorTurn = activeAgent?.turnId;
        exchange = {
          prompt: submitted.text, first: id, replies: 0, spoken: new Set(), declined: new Set(),
          solo: model.floorMode === 'rotation' || tools || both || addressed !== undefined,
          ...(priorTurn === undefined ? {} : { priorTurn }),
        };
        const other = id === 'agy' ? codex : agy;
        if (rotate && activeAgent !== undefined) nextSpeaker = rotation[(rotation.indexOf(id) + 1) % rotation.length];
        if (both && other !== undefined && activeAgent !== undefined) {
          followUp = {
            profile: configuredAgent(other, model.settings), prompt: submitted.text, required,
            ...(priorTurn === undefined ? {} : { priorTurn }),
          };
        }
        return result;
      } catch (error) {
        return { type: 'agent.ended', error: error instanceof Error ? error.message : 'Agent could not start.' };
      }
    };
    return [{
      ...model, view: tools ? 'agent-output' : 'workspace', flash: undefined, raisedHands: [], editorLayer: clearDraft ? undefined : model.editorLayer,
      focus: tools ? focusView(model.focus, 'main') : clearDraft && model.chat.open ? focusView(model.focus, 'chat') : model.focus,
      agentOffset: 0, agentNotice: undefined,
      agentTurn: model.agentTurn + 1, reactionAge: undefined,
      agentRun: { id, output: '', running: true, ...(tools ? { tool: 'agent' as const } : {}) },
    }, [launch]];
  }

  function presentReply(
    model: Model,
    speakerId: string,
    msg: Extract<AgentEvent, { type: 'agent.ended' }>,
    toolRun = false,
    parallel = false,
  ): [Model, Cmd<Message>[]] {
    const response = msg.error === undefined
      ? sanitizePlainTerminalText(msg.response ?? '', { preserveNewlines: true }).trim()
      : '';
    const flash = response !== '' ? {
      text: `[AI] ${speakerId}\n${response}`,
      reply: true as const,
      ...(parallel ? { parallel: true as const } : {}),
      age: 0,
      duration: readingSeconds(response),
    } : undefined;
    const engineName = model.settings.speechEngine;
    const service = speechService;
    const speechId = ++nextSpeechId;
    const commands: Cmd<Message>[] = [];
    if (flash !== undefined && engineName !== undefined && service !== undefined) {
      commands.push((emit) => {
        void service.speak(`desk-${speakerId}`, plainSpeech(msg.spoken ?? response), engineName, speechLifetime.signal,
          (level, progress) => emit({ type: 'speech.level', id: speechId, level, progress }),
          (text) => emit({ type: 'speech.caption', id: speechId, text }),
          agents?.profiles.find(profile => profile.id === speakerId)?.voice,
        ).then(
          () => emit({ type: 'speech.done', id: speechId }),
          () => emit({ type: 'speech.done', id: speechId, error: `${engineName} playback failed · F2 to change voice` }),
        );
        return undefined;
      });
    }
    if (model.project.open) commands.push(refreshProject());
    const studioActions = !msg.result && !msg.declined && msg.error === undefined
      ? msg.studioActions ?? parseStudioActions(msg.response ?? '') : [];
    let nextStudio = model.studio;
    let nextSettings = model.settings;
    let pendingTrack: {
      readonly action: Extract<StudioAction, { type: 'synth.play' }>;
      overrideTrackName?: string;
      overrideVisible?: boolean;
    } | undefined;
    for (const action of studioActions) {
      switch (action.type) {
        case 'synth.stop':
          pendingTrack = undefined;
          ambient?.stopTrack?.();
          if (nextStudio.customTrackPlaying) nextStudio = clearCustomTrack(nextStudio);
          break;
        case 'ambient.stop':
          pendingTrack = undefined;
          ambient?.stop();
          if (nextSettings.ambientMusic !== undefined) nextSettings = { ...nextSettings, ambientMusic: false };
          if (nextStudio.customTrackPlaying) nextStudio = clearCustomTrack(nextStudio);
          break;
        case 'ambient.start':
          pendingTrack = undefined;
          ambient?.start();
          if (nextStudio.mix) ambient?.setParams(nextStudio.mix);
          if (nextSettings.ambientMusic !== undefined) nextSettings = { ...nextSettings, ambientMusic: true };
          if (nextStudio.customTrackPlaying) nextStudio = clearCustomTrack(nextStudio);
          break;
        case 'ambient.set':
          ambient?.setParams(action.params);
          nextStudio = { ...nextStudio, mix: { ...nextStudio.mix, ...action.params } };
          break;
        case 'studio.enter':
          nextStudio = {
            ...nextStudio,
            spec: {
              ...nextStudio.spec,
              visible: true,
              ...(action.title !== undefined ? { title: action.title } : {}),
              ...(action.activeTrackName !== undefined ? { activeTrackName: action.activeTrackName } : {}),
            },
          };
          if (pendingTrack) {
            pendingTrack.overrideVisible = true;
            if (action.activeTrackName !== undefined) pendingTrack.overrideTrackName = action.activeTrackName;
          }
          break;
        case 'studio.exit':
          nextStudio = { ...nextStudio, spec: { ...nextStudio.spec, visible: false } };
          if (pendingTrack) pendingTrack.overrideVisible = false;
          break;
        case 'studio.configure':
          nextStudio = { ...nextStudio, spec: { ...nextStudio.spec, ...action.spec } };
          if (pendingTrack) {
            if (action.spec.visible !== undefined) pendingTrack.overrideVisible = action.spec.visible;
            if (action.spec.activeTrackName !== undefined) pendingTrack.overrideTrackName = action.spec.activeTrackName;
          }
          break;
        case 'synth.play': {
          pendingTrack = { action };
          break;
        }
      }
    }
    if (pendingTrack) {
      const { action: { track }, overrideTrackName, overrideVisible } = pendingTrack;
      const previousAmbient = nextSettings.ambientMusic;
      const previousTrackName = nextStudio.spec.activeTrackName;
      if (ambient?.playTrack) {
        if (nextSettings.ambientMusic !== undefined) nextSettings = { ...nextSettings, ambientMusic: false };
        nextStudio = {
          ...nextStudio,
          customTrackPlaying: true,
          looping: track.loop ?? false,
          composing: false,
          patches: track.patches.map(({ waveform, cutoffHz }) => ({ waveform, cutoffHz })),
          spec: {
            ...nextStudio.spec,
            visible: overrideVisible ?? true,
            activeTrackName: overrideTrackName ?? track.name ?? `@${speakerId} · Track`,
          },
        };
      }
      commands.push(emit => {
        if (!ambient?.playTrack) {
          emit({ type: 'studio.track_ended', error: 'Studio playback unavailable', restoreTrackName: previousTrackName });
        } else {
          let returned = false;
          let startedResult: boolean | void;
          let syncEnded: { error: string | undefined; detail: { readonly ambientStopped?: boolean } | undefined } | undefined;
          let emitted = false;
          const finish = (error?: string, detail?: { readonly ambientStopped?: boolean }): void => {
            if (emitted) return;
            emitted = true;
            const ambientStopped = detail?.ambientStopped ?? (startedResult !== false);
            emit({
              type: 'studio.track_ended',
              error,
              ...(ambientStopped ? {} : { restoreAmbient: previousAmbient, restoreTrackName: previousTrackName }),
            });
          };
          startedResult = ambient.playTrack(track, (error, detail) => {
            if (!returned) {
              syncEnded = { error, detail };
              return;
            }
            finish(error, detail);
          });
          returned = true;
          if (syncEnded !== undefined) {
            finish(syncEnded.error, syncEnded.detail);
          } else if (startedResult === false) {
            finish('Studio playback unavailable', { ambientStopped: false });
          }
        }
        return undefined;
      });
    }
    const streams = new Map(model.project.streams);
    if (msg.error) streams.set(speakerId, ((streams.get(speakerId) ?? '') + '\n' + msg.error).slice(-AGENT_OUTPUT_LIMIT));
    const notifications = msg.studioError === undefined ? model.notifications : pushNotification(model.notifications, {
      title: 'Studio playback failed',
      message: msg.studioError,
      variant: 'TOAST',
      tone: 'ERROR',
      durationMs: 6000,
      placement: 'UPPER_RIGHT',
    }, model.notificationTime);
    const view = msg.error !== undefined && !model.project.open && model.view === 'workspace' ? 'agent-output' : model.view;
    return [{
      ...model, view, settings: nextSettings, studio: nextStudio, notifications,
      focus: !nextStudio.spec.visible ? dismissView(model.focus, 'studio')
        : !model.studio.spec.visible && model.focus.active === 'main' && model.editorLayer === undefined && view === 'workspace'
          ? focusView(model.focus, 'studio') : model.focus,
      project: { ...model.project, streams },
      flash: flash === undefined ? model.flash : { ...flash, ...(commands.length && engineName ? { speechId, voice: engineName } : {}) },
      reactionAge: toolRun || msg.error !== undefined || (flash && !commands.length) ? 0 : undefined,
      agentRun: {
        id: speakerId,
        output: model.agentRun?.id === speakerId ? model.agentRun.output : '',
        running: false,
        ...(model.agentRun?.id === speakerId && model.agentRun.tool !== undefined ? { tool: model.agentRun.tool } : {}),
        error: msg.error,
      },
    }, commands];
  }

  const app: App<Model, Message> = {
    init: () => {
      warmSpeech(speech?.engines[0]);
      if (ambient?.available) ambient.start();
      return [{
        columns: ctx.runtime.columns, rows: ctx.runtime.rows, text: '', cursor: 0,
        editorLayer: undefined, settings: {
          ...initialSettings,
          ...(ambient?.available ? { ambientMusic: true } : {}),
          ...(speech === undefined ? {} : {
            speechEngines: speech.engines, speechEngine: speech.engines[0],
            speechSetup: speech.canInstallKokoro,
          }),
          agentNames: agents?.profiles.map(({ id }) => id) ?? [], agentConfigError: agents?.configError,
          agent: agents?.defaultAgent,
          modelChoices: new Map(agents?.profiles.flatMap(p => p.model ? [[p.id, p.model]] : [])),
          agentModels: new Map(agents?.profiles.flatMap(({ id, models }) => models === undefined ? [] : [[id, models]])),
        }, agentTurn: -1, agentOffset: 0, view: 'workspace', palette: undefined, themeScroll: 0, starTime: 0, speechRotation: [0, 0], spinImpulse: [0, 0], queuedMessages: [], knotArrivalTime: 0,
        project: initialProject, history: initialHistoryPanel, chat: initialHistoryPanel, studio: initialSynthStudio, focus: initialViewFocus, cursorTime: 0, composerProgress: 0,
        floorMode: 'bid', raisedHands: [], notifications: createNotificationState(), notificationTime: 0,
      }, [(emit) => engine.subscribeToDraft(event => {
        latestDraft = event;
        emit(event);
      }), (emit) => readPaste?.((text) => emit({ type: 'terminal.paste', text })), (emit) => ambient?.onEnded?.((error) => emit({ type: 'studio.ambient_ended', error })), () => ({ dispose: () => { editor?.dispose(); clearFloorState(); activeAgent?.dispose(); speechLifetime.abort(); ambient?.stop(); } })]];
    },
    update: (msg, model) => {
      // A burst of input can precede delivery of queued draft.changed events.
      // Read the engine's accepted text and basis together, even in that gap.
      if (latestDraft && (model.text !== latestDraft.text || model.basis !== latestDraft.basis)) {
        model = { ...model, text: latestDraft.text, basis: latestDraft.basis,
          cursor: Math.min(model.cursor, latestDraft.text.length) };
      }
      if (msg.type === 'jim.changed') return [{ ...model }, []];
      if (isKeyMsg(msg) && msg.ctrl && msg.key === 'c') return [model, [quit()]];
      if (isKeyMsg(msg) && msg.ctrl && msg.key === 'x') return stopActiveWork(model);
      if (editor && model.focus.active === 'jim') {
        if (isKeyMsg(msg) && input.dispatch(msg) === 'jim') {
          const result = editor.key(msg, model.columns, model.rows);
          if (result === 'close') {
            editor.dispose();
            editor = undefined;
            const restored = dismissView(model.focus, 'jim');
            const focus = restored.stack.includes(beforeJim) ? focusView(restored, beforeJim) : restored;
            return [{ ...model, focus }, model.project.open ? [refreshProject()] : []];
          }
          return [{ ...model }, result ? [result] : []];
        }
        if (msg.type === 'terminal.paste') {
          editor.pasteNotice();
          return [{ ...model }, []];
        }
        if (isMouseMsg(msg)) return [model, []];
        if (isResizeMsg(msg)) editor.resize(msg.columns, msg.rows);
        if (isPulseMsg(msg)) editor.pulse(msg.dt);
      }
      if (isPulseMsg(msg)) {
        const commands: Cmd<Message>[] = [];
        const chat = slideHistory(model.chat, msg.dt);
        if (chat.open) {
          chatPollTime += msg.dt;
          if (chatPollTime >= 0.75) refreshChat(commands);
        }
        const history = slideHistory(model.history, msg.dt);
        if (history.open) {
          historyPollTime += msg.dt;
          if (historyPollTime >= 0.75) refreshHistory(commands);
        }
        const settings = slideSettings(model.settings, msg.dt);
        const studio = slideSynthStudio(model.studio, msg.dt);
        let next = history === model.history && chat === model.chat && settings === model.settings && studio === model.studio ? model : { ...model, chat, history, settings, studio };
        if (notificationsNeedTick(next.notifications)) {
          const notificationTime = next.notificationTime + Math.max(1, Math.round(msg.dt * 1000));
          next = { ...next, notificationTime, notifications: tickNotifications(next.notifications, notificationTime) };
        }
        if (model.fps !== undefined) {
          fpsElapsed += msg.dt;
          if (fpsElapsed >= 0.5) {
            next = { ...next, fps: Math.round(renderedFrames / fpsElapsed) };
            fpsElapsed = 0;
            renderedFrames = 0;
          }
        }
        if (model.reactionAge !== undefined) {
          const age = model.reactionAge + msg.dt;
          next = { ...next, reactionAge: age < REACTION_SECONDS ? age : undefined };
        }
        if (model.flash !== undefined) {
          const age = model.flash.age + msg.dt;
          const expires = model.flash.speechId === undefined && age >= (model.flash.duration ?? PROMPT_FLASH_SECONDS);
          next = { ...next, flash: expires ? undefined : { ...model.flash, age } };
        }
        if (followUp !== undefined && next.flash === undefined && !next.agentRun?.running) {
          const { profile, prompt, priorTurn, required } = followUp;
          followUp = undefined;
          commands.push((emit) => launchAgent(profile, prompt, emit, priorTurn, required));
          next = { ...next, view: 'workspace', agentTurn: next.agentTurn + 1, reactionAge: undefined,
            agentRun: { id: profile.id, output: '', running: true } };
        } else if (next.floorMode === 'parallel' && parallelQueue.length > 0 && next.flash === undefined && !next.agentRun?.running) {
          const item = parallelQueue.shift()!;
          const [presented, presentCmds] = presentReply(
            { ...next, raisedHands: next.raisedHands.filter(id => id !== item.id) },
            item.id,
            item.event,
            false,
            true,
          );
          next = presented;
          commands.push(...presentCmds);
        } else if (next.floorMode === 'bid' && !earthlingNext && next.raisedHands.length > 0 && next.flash === undefined && !next.agentRun?.running && bidHandles.length === 0 && exchange !== undefined) {
          if (exchange.replies >= MAX_OPEN_FLOOR_REPLIES) {
            next = { ...next, raisedHands: [] };
            exchange = undefined;
          } else {
            const [called, callCmds] = callOnSpeaker(next, next.raisedHands[0]!, false);
            next = called;
            commands.push(...callCmds);
          }
        }
        const queued = next.queuedMessages[0];
        const pendingBidReply = next.floorMode === 'bid' && !earthlingNext && next.raisedHands.length > 0
          && exchange !== undefined && exchange.replies < MAX_OPEN_FLOOR_REPLIES;
        if (queued !== undefined && followUp === undefined && !pendingBidReply && !next.flash?.parallel && next.flash?.speechId === undefined && !next.agentRun?.running
          && bidHandles.length === 0 && parallelHandles.size === 0 && parallelQueue.length === 0) {
          const [updated, launches] = submitPrompt({ ...next, queuedMessages: next.queuedMessages.slice(1) },
            queued.text, queued.selected, false);
          next = updated;
          commands.push(...launches);
        }
        const progress = drawerProgress(next.project.open, next.project.progress, msg.dt);
        if (progress !== next.project.progress) next = { ...next, project: { ...next.project, progress } };
        const composerProgress = drawerProgress(model.editorLayer !== undefined, model.composerProgress, msg.dt);
        if (composerProgress !== model.composerProgress) next = { ...next, composerProgress };
        const appearance = model.settings.cursor;
        if (model.focus.active === 'main' && model.editorLayer !== undefined && appearance.blinkRate > 0) {
          next = { ...next, cursorTime: model.cursorTime + msg.dt };
        }
        if (next.view !== 'workspace') return [next, commands];
        if (model.knotArrivalTime < KNOT_ARRIVAL_SECONDS) {
          next = { ...next, knotArrivalTime: Math.min(KNOT_ARRIVAL_SECONDS, model.knotArrivalTime + msg.dt) };
        }
        pendingStarTime += Math.min(msg.dt, 0.12);
        if (pendingStarTime < STARFIELD_FRAME_SECONDS) return [next, commands];
        const pendingFrame = pendingStarTime;
        const starTime = model.starTime + pendingFrame;
        pendingStarTime = 0;
        const [left, right] = next.speechRotation;
        const boost = next.speechLevel === undefined ? 0 : (next.speechLevel ?? 0.45) * pendingFrame * 3;
        const decay = Math.exp(-2.8 * pendingFrame);
        const [leftImpulse, rightImpulse] = next.spinImpulse;
        const impulseStep = (1 - decay) / 2.8;
        const agySpeaking = next.agentRun?.id === 'agy';
        return [{
          ...next, starTime,
          spinImpulse: [leftImpulse * decay, rightImpulse * decay],
          speechRotation: [left + leftImpulse * impulseStep + (agySpeaking ? 0 : boost),
            right + rightImpulse * impulseStep + (agySpeaking ? boost : 0)],
        }, commands];
      }
      if (isResizeMsg(msg)) {
        const { workspace } = drawerLayout(msg.columns, model.settings, model.history, model.project);
        const themeScroll = scrollThemePlayground(activeContext, workspace, msg.rows, model.themeScroll);
        return [{
          ...model, columns: msg.columns, rows: msg.rows, themeScroll,
          history: resizeHistory(model.history, msg.rows),
          chat: resizeHistory(model.chat, chatDrawerSize(msg.rows, 1).list),
        }, []];
      }
      if (msg.type === 'speech.caption' || msg.type === 'speech.level' || msg.type === 'speech.done') {
        const flash = model.flash;
        if (flash === undefined || flash.speechId !== msg.id) return [model, []];
        if (msg.type === 'speech.caption') {
          const impulse = flash.caption === undefined ? SPEECH_START_IMPULSE : 0;
          const [left, right] = model.spinImpulse;
          return [{
            ...model, spinImpulse: model.agentRun?.id === 'agy' ? [left, right + impulse] : [left + impulse, right],
            reactionAge: flash.caption === undefined && !model.agentRun?.tool ? 0 : model.reactionAge,
            flash: { ...flash, caption: msg.text, progress: undefined, age: 0 },
          }, []];
        }
        if (msg.type === 'speech.level') {
          return [{ ...model, speechLevel: msg.level, flash: { ...flash, progress: msg.progress } }, []];
        }
        const text = flash.text;
        return [{
          ...model, speechLevel: undefined,
          flash: { text, reply: true, age: 0, duration: msg.error === undefined ? PROMPT_FLASH_SECONDS : readingSeconds(text),
            ...(msg.error === undefined ? { progress: 1 } : {}) },
          settings: { ...model.settings, speechStatus: msg.error },
        }, []];
      }
      if (msg.type === 'speech.setup') {
        if (msg.service !== undefined) speechService = msg.service;
        const engines = speechService?.engines ?? [];
        return [applySettings(model, {
          ...model.settings, speechEngines: engines,
          speechEngine: msg.service === undefined ? model.settings.speechEngine : 'Kokoro',
          speechSetup: speechService?.canInstallKokoro ?? false,
          speechStatus: msg.service === undefined ? 'Kokoro setup incomplete.' : undefined,
        }), []];
      }
      if (msg.type === 'project.snapshot') {
        if (msg.saving) {
          const project = { ...model.project, saving: false, notice: msg.error };
          if (!msg.state) return [{ ...model, project }, []];
          if (model.editorLayer !== undefined) input.remove(model.editorLayer);
          const tab = project.compose?.action === 'comment' ? 'source' : 'files';
          return [{ ...model, editorLayer: undefined,
            project: { ...project, state: msg.state, open: true, compose: undefined, tab, offset: tab === 'files' ? 0 : project.offset },
          }, [() => {
            engine.dispatch({ type: 'draft.replace', text: '', basis: model.basis });
            return undefined;
          }]];
        }
        if (msg.state && msg.state.ticks.length < (model.project.state?.ticks.length ?? 0)) return [model, []];
        const project = { ...model.project, notice: msg.error ?? (model.project.compose ? model.project.notice : undefined), ...(msg.state ? { state: msg.state } : {}) };
        return [{ ...model, project }, []];
      }
      if (msg.type === 'floor.bid.done') {
        if (msg.round !== bidRound || exchange === undefined) return [model, []];
        const failures = msg.failures ?? [];
        let notifications = model.notifications;
        let failedModel = model;
        if (failures.length > 0) {
          const streams = new Map(model.project.streams);
          for (const failure of failures) {
            streams.set(failure.id, ((streams.get(failure.id) ?? '') + '\n' + failure.error).slice(-AGENT_OUTPUT_LIMIT));
            notifications = pushNotification(notifications, {
              title: `${failure.id} failed`,
              message: failure.error,
              variant: 'TOAST',
              tone: 'ERROR',
              durationMs: 5000,
              placement: 'UPPER_RIGHT',
            }, model.notificationTime);
          }
          failedModel = { ...model, notifications, project: { ...model.project, streams } };
        }
        if (msg.hands.length === 0 || exchange.replies >= MAX_OPEN_FLOOR_REPLIES) {
          const priorReplies = exchange.replies;
          exchange = undefined;
          const lastFailure = failures.at(-1);
          if (lastFailure !== undefined && msg.hands.length === 0 && priorReplies === 0) {
            const view = !failedModel.project.open && failedModel.view === 'workspace' ? 'agent-output' : failedModel.view;
            return [{
              ...failedModel,
              view,
              raisedHands: [],
              reactionAge: 0,
              agentRun: { id: lastFailure.id, output: '', running: false, error: lastFailure.error },
            }, []];
          }
          return [{ ...failedModel, raisedHands: [] }, []];
        }
        const nextModel = { ...failedModel, raisedHands: msg.hands };
        if (model.floorMode === 'bid' && !model.agentRun?.running && model.flash === undefined) {
          return callOnSpeaker(nextModel, msg.hands[0]!, false);
        }
        return [nextModel, []];
      }
      if (msg.type === 'floor.parallel.ended') {
        if (msg.round !== parallelRound) return [model, []];
        if (msg.event.error !== undefined) {
          const notifications = pushNotification(model.notifications, {
            title: `${msg.id} failed`,
            message: msg.event.error,
            variant: 'TOAST',
            tone: 'ERROR',
            durationMs: 5000,
            placement: 'UPPER_RIGHT',
          }, model.notificationTime);
          if (parallelHandles.size === 0 && parallelQueue.length === 0 && model.flash === undefined && !model.agentRun?.running && (exchange?.replies ?? 0) === 0) {
            return presentReply({ ...model, notifications }, msg.id, msg.event);
          }
          const streams = new Map(model.project.streams);
          streams.set(msg.id, ((streams.get(msg.id) ?? '') + '\n' + msg.event.error).slice(-AGENT_OUTPUT_LIMIT));
          return [{ ...model, project: { ...model.project, streams }, notifications }, []];
        }
        if (msg.event.declined || !msg.event.response?.trim()) {
          return [model, []];
        }
        if (exchange !== undefined) {
          exchange.replies += 1;
          exchange.spoken.add(msg.id);
        }
        if (model.flash === undefined && !model.agentRun?.running && parallelQueue.length === 0) {
          return presentReply(model, msg.id, msg.event, false, true);
        }
        parallelQueue.push({ id: msg.id, event: msg.event });
        const raisedHands = model.raisedHands.includes(msg.id) ? model.raisedHands : [...model.raisedHands, msg.id];
        return [{ ...model, raisedHands }, []];
      }
      if (msg.type === 'agent.output' || msg.type === 'agent.ended') {
        const run = model.agentRun;
        if (!run?.running) return [model, []];
        if (msg.type === 'agent.output') {
          const output = (msg.replace ? msg.text : run.output + msg.text).slice(-AGENT_OUTPUT_LIMIT);
          const streams = new Map(model.project.streams);
          const prior = streams.get(run.id) ?? '';
          streams.set(run.id, (prior + (msg.replace ? '\n' : '') + (msg.live ?? msg.text)).slice(-AGENT_OUTPUT_LIMIT));
          const project = { ...model.project, streams };
          return [{ ...model, project, agentRun: { ...run, output, toolProgress: msg.toolProgress ? msg.text : undefined } },
            project.open && msg.toolProgress ? [refreshProject()] : []];
        }
        activeAgent = undefined;
        if (msg.error === 'Stopped') {
          followUp = undefined;
          exchange = undefined;
        }
        if (exchange !== undefined && msg.error === undefined) {
          if (msg.declined) {
            exchange.declined.add(run.id);
          } else {
            exchange.replies += 1;
            exchange.spoken.add(run.id);
          }
        }
        const last = msg.response?.trim().split('\n').at(-1)?.trim();
        const invited = !msg.result && msg.error === undefined && last && /^@(codex|agy|earthling)$/iu.test(last) ? mentionedSpeaker(last) : undefined;
        const capReached = exchange !== undefined && !exchange.solo && exchange.replies >= MAX_OPEN_FLOOR_REPLIES;
        if (invited === 'earthling') {
          earthlingNext = true;
          followUp = undefined;
          exchange = undefined;
          clearFloorState();
        } else if (invited !== undefined && !capReached && exchange?.first === run.id && invited !== run.id) {
          const profile = agents?.profiles.find(({ id }) => id === invited);
          if (profile !== undefined) followUp = { ...exchange, profile: configuredAgent(profile, model.settings), required: true };
        }
        const [presented, commands] = presentReply(model, run.id, msg, run.tool === 'agent');
        if (invited === 'earthling') {
          return [{ ...presented, raisedHands: [] }, commands];
        }
        if (capReached) {
          followUp = undefined;
          exchange = undefined;
          return [{ ...presented, raisedHands: [] }, commands];
        }
        if (!msg.error && !msg.result && !earthlingNext && followUp === undefined
          && exchange !== undefined && !exchange.solo
          && (presented.floorMode === 'bid' || presented.floorMode === 'call')
          && exchange.replies < MAX_OPEN_FLOOR_REPLIES && agents !== undefined) {
          const currentExchange = exchange;
          const candidates = agents.profiles.filter(
            p => p.id !== run.id && !currentExchange.declined.has(p.id) && (agents.bid !== undefined || !currentExchange.spoken.has(p.id)),
          );
          if (candidates.length > 0) {
            commands.push(startBidCmd(candidates, presented.settings, currentExchange.prompt, currentExchange.priorTurn));
          }
        }
        return [presented, commands];
      }
      if (msg.type === 'studio.track_ended') {
        const notifications = msg.error === undefined ? model.notifications : pushNotification(model.notifications, {
          title: 'Studio playback failed',
          message: msg.error,
          variant: 'TOAST',
          tone: 'ERROR',
          durationMs: 6000,
          placement: 'UPPER_RIGHT',
        }, model.notificationTime);
        const settings = msg.restoreAmbient !== undefined && model.settings.ambientMusic !== undefined
          ? { ...model.settings, ambientMusic: msg.restoreAmbient }
          : model.settings;
        return [{
          ...model,
          settings,
          notifications,
          studio: clearCustomTrack(model.studio, msg.restoreTrackName ?? initialSynthStudio.spec.activeTrackName),
        }, []];
      }
      if (msg.type === 'studio.ambient_ended') {
        const notifications = pushNotification(model.notifications, {
          title: 'Background music stopped',
          message: msg.error,
          variant: 'TOAST',
          tone: 'ERROR',
          durationMs: 6000,
          placement: 'UPPER_RIGHT',
        }, model.notificationTime);
        const settings = model.settings.ambientMusic === undefined
          ? model.settings
          : { ...model.settings, ambientMusic: false };
        return [{ ...model, settings, notifications }, []];
      }
      if (msg.type === 'terminal.paste') {
        if (model.project.saving || msg.text === '' || (model.focus.active !== 'main' && model.focus.active !== 'chat')
          || model.view === 'theme-playground') return [model, []];
        const text = model.text.slice(0, model.cursor) + msg.text + model.text.slice(model.cursor);
        const next = { ...openEditor(model), cursor: model.cursor + msg.text.length };
        return [next, [() => {
          engine.dispatch({ type: 'draft.replace', text, basis: model.basis });
          return undefined;
        }]];
      }
      if (msg.type === 'draft.changed') {
        return [model, []];
      }
      if (msg.type === 'prompt.submitted') {
        if (model.flash?.speechId !== undefined) return [model, []];
        return [{ ...model, flash: { text: msg.text, age: 0 } }, []];
      }
      if (msg.type === 'chat.snapshot') {
        chatReadPending = false;
        return [{ ...model, chat: updateHistory(model.chat, msg.snapshot, chatDrawerSize(model.rows, 1).list) }, []];
      }
      if (msg.type === 'history.snapshot') {
        historyReadPending = false;
        const history = updateHistory(model.history, msg.snapshot, model.rows);
        return [history === model.history ? model : { ...model, history }, []];
      }
      const active = model.focus.active;
      if (isMouseMsg(msg) && active !== 'palette') {
        const layout = drawerLayout(model.columns, model.settings, model.history, model.project);
        const inSettings = model.settings.open && msg.col < layout.settings.visible;
        const inHistory = model.history.open && layout.history.visible > 0
          && msg.col >= model.columns - layout.history.visible;
        const click = msg.action === 'press' && msg.button === 'left';
        const wheel = msg.action === 'scroll-up' || msg.action === 'scroll-down';
        const chatSize = chatDrawerSize(model.rows, model.chat.progress);
        const inWorkspace = msg.col >= layout.inset && msg.col < layout.inset + layout.workspace;
        if (inWorkspace && model.view === 'workspace' && click) {
          const col = msg.col - layout.inset;
          const studioLayout = studioBodyLayout(layout.workspace, model.rows, model.studio);
          if (model.studio.spec.visible && studioLayout !== undefined && msg.row < studioLayout.visibleRows) {
            model = { ...model, focus: focusView(model.focus, 'studio') };
            if (msg.row === 1 && col >= 2 && col <= 8) return [togglePlayback(model), []];
            if (msg.row === 1 && col >= layout.workspace - 5) {
              return [{ ...model, focus: dismissView(model.focus, 'studio'), studio: { ...model.studio, spec: { ...model.studio.spec, visible: false } } }, []];
            }
            if (studioLayout.mixerRow !== undefined && msg.row === studioLayout.mixerRow) {
              for (const [index, item] of mixerLayout(layout.workspace).entries()) {
                if (col >= item.left && col < item.start + item.size) {
                  if (col < item.start) return [{ ...model, studio: { ...model.studio, mixer: index } }, []];
                  return [adjustMixer(model, index, (col - item.start) / Math.max(1, item.size - 1)), []];
                }
              }
            }
            return [model, []];
          }
          const button = avatarButtons(layout.workspace, model.rows, buttonAgents).find(b =>
            b.top === msg.row && col >= b.left && col < b.left + b.label.length);
          if (button) return toggleProject(model, button.agent);
          if (model.floorMode === 'call' && model.raisedHands.length > 0 && !model.agentRun?.running && agents?.profiles.length) {
            const clickedAgent = hitTestKittenSlot(layout.workspace, model.rows, agents.profiles, col, msg.row);
            if (clickedAgent !== undefined && model.raisedHands.includes(clickedAgent)) {
              return callOnSpeaker(model, clickedAgent, true);
            }
          }
        }
        if (model.project.open && msg.col >= layout.settings.visible && msg.col < layout.inset) {
          const panel = model.project;
          const col = msg.col - layout.settings.visible + layout.project.full - layout.project.visible;
          const { rows, max, file } = projectRows(panel, layout.project.full, model.rows);
          const change = (patch: Partial<ProjectPanel>): [Model, Cmd<Message>[]] =>
            [{ ...model, project: { ...panel, ...patch } }, []];
          if (wheel) {
            const delta = (msg.action === 'scroll-up' ? 3 : -3) * (panel.tab === 'live' ? 1 : -1);
            return change({ offset: Math.max(0, Math.min(max, panel.offset + delta)) });
          }
          if (!click) return [model, []];
          const row = rows[msg.row - 4];
          if (msg.row === 2 && col < 15) return [{ ...model, project: {
            ...panel, tab: col < 8 ? 'live' : 'files', offset: 0,
          } }, [refreshProject()]];
          if (row?.selection !== undefined) return change({ tab: 'source', selection: row.selection, offset: 0 });
          if (msg.row === 2 || row?.line) {
            const action = row?.line ? 'comment' : col >= 16 && col < 22 ? 'fork'
              : col >= 23 && col < 29 && file?.owner === 'human:local' ? 'edit' : undefined;
            if (!file || panel.tab !== 'source' || !action) return change({ open: false });
            if (model.text || panel.compose) return change({ notice: 'Finish the current draft first.' });
            const text = action === 'edit' ? file.source : '';
            const compose = { selection: panel.state?.history.indexOf(file) ?? -1, action, ...(row?.line ? { line: row.line } : {}) } as const;
            const notice = action === 'fork' ? 'Enter a new file name' : action === 'edit' ? 'Edit source · Enter to save' : 'Comment on line ' + row?.line;
            return [{ ...openEditor(model), cursor: text.length, project: { ...panel, notice, compose } }, [() => {
              engine.dispatch({ type: 'draft.replace', text, basis: model.basis });
              return undefined;
            }]];
          }
          return [model, []];
        }
        if (inWorkspace && model.view === 'workspace' && click && msg.row === model.rows - 1) return toggleChat(model);
        if (inWorkspace && model.chat.open && chatSize.visible > 0 && msg.row >= chatSize.top && (click || wheel)) {
          if (msg.row < chatSize.top + chatSize.composer) return [click ? openEditor(model) : model, []];
          const local = { ...msg, col: msg.col - layout.inset, row: msg.row - chatSize.top - chatSize.composer };
          const chat = historyMouse(model.chat, local, chatSize.list, { ctx: activeContext, width: layout.workspace }) ?? model.chat;
          return [{ ...model, chat, focus: click ? focusView(model.focus, 'chat') : model.focus }, []];
        }
        if (inSettings && (click || wheel)) {
          const settings = click ? selectSettingsRow(model.settings, layout.settings.full, model.rows, msg.row)
            : moveSettings(model.settings, msg.action === 'scroll-up' ? -1 : 1);
          const focus = click ? focusView(model.focus, 'settings') : model.focus;
          return [{ ...model, settings, focus }, []];
        }
        if (inHistory || (wheel && active === 'history' && !inSettings)) {
          const history = historyMouse(model.history, msg, model.rows) ?? model.history;
          const focus = click ? focusView(model.focus, 'history') : model.focus;
          return [history === model.history && focus === model.focus ? model : { ...model, history, focus }, []];
        }
        if (click && !inSettings) {
          const focus = focusView(model.focus, 'main');
          return [focus === model.focus ? model : { ...model, focus }, []];
        }
      }
      if (!isKeyMsg(msg)) return [model, []];
      if (!msg.ctrl && !msg.alt && !msg.shift && msg.key === 'f4' && active !== 'palette') {
        clearFloorState();
        if (!model.agentRun?.running) exchange = undefined;
        const floorMode = nextFloorMode(model.floorMode);
        const info = FLOOR_MODE_INFO[floorMode];
        const notifications = pushNotification(model.notifications, {
          title: `Floor: ${info.label}`,
          message: info.description,
          variant: 'TOAST',
          tone: 'INFO',
          durationMs: 3200,
          placement: 'UPPER_RIGHT',
        }, model.notificationTime);
        return [{ ...model, floorMode, raisedHands: [], notifications }, []];
      }
      if (active === 'main' && model.editorLayer === undefined && model.floorMode === 'call'
        && model.raisedHands.length > 0 && !model.agentRun?.running && !msg.ctrl && !msg.alt) {
        const slotIndex = msg.key === '1' ? 0 : msg.key === '2' ? 1 : msg.key === '3' ? 2 : -1;
        const picked = slotIndex >= 0 ? model.raisedHands[slotIndex] : undefined;
        if (picked !== undefined) return callOnSpeaker(model, picked, true);
      }
      if (msg.key === 'f9' && !msg.ctrl && !msg.alt && active !== 'palette') {
        if (!agents?.project || !openJim || model.project.saving) {
          return [{ ...model, flash: { text: 'Project editor unavailable', age: 0, duration: 4 } }, []];
        }
        beforeJim = active;
        editor = new ProjectEditor(agents.project, openJim);
        return [{ ...model, focus: focusView(model.focus, 'jim') }, [editor.load()]];
      }
      if (msg.key === 'f7') return toggleProject(model, model.agentRun?.id ?? model.settings.agent ?? 'codex');
      if (msg.key === 'escape' && model.editorLayer === undefined && model.project.open && active === 'main') {
        return [{ ...model, project: { ...model.project, open: false } }, []];
      }
      if (!msg.ctrl && !msg.alt && msg.key === '~') {
        return [applySettings(model, { ...model.settings, fpsVisible: !model.settings.fpsVisible }), []];
      }
      if (!msg.ctrl && !msg.alt && msg.key === 'tab') {
        const focus = cycleView(model.focus, msg.shift);
        return [focus === model.focus ? model : { ...model, focus, cursorTime: 0 }, []];
      }

      if (!msg.ctrl && !msg.alt && !msg.shift && msg.key === 'f2') {
        const open = active !== 'settings' || !model.settings.open;
        const focus = open ? focusView(model.focus, 'settings') : dismissView(model.focus, 'settings');
        return [{ ...model, settings: { ...model.settings, open }, focus }, []];
      }
      if (!msg.ctrl && !msg.alt && !msg.shift && msg.key === 'f8') {
        const visible = active !== 'studio';
        const focus = visible ? focusView(model.focus, 'studio') : dismissView(model.focus, 'studio');
        return [{ ...model, focus, view: 'workspace', studio: { ...model.studio, spec: { ...model.studio.spec, visible } } }, []];
      }
      if (!msg.ctrl && !msg.alt && !msg.shift && msg.key === 'f5') {
        return [{
          ...model,
          palette: model.palette ?? openDebugPalette(model.rows),
          focus: focusView(model.focus, 'palette'),
        }, []];
      }
      if (msg.ctrl && !msg.alt && msg.key === 'l') return toggleChat(model);
      if (msg.ctrl && !msg.alt && msg.key === 'p') {
        const open = !model.history.open;
        const commands: Cmd<Message>[] = [];
        if (open) refreshHistory(commands);
        const focus = open ? focusView(model.focus, 'history') : dismissView(model.focus, 'history');
        return [{ ...model, focus, history: { ...model.history, open } }, commands];
      }

      if (!msg.ctrl && !msg.alt && msg.key === 'f6' && model.editorLayer === undefined) return openTools(model);

      if (active === 'settings') {
        const service = speechService;
        if (msg.key === 'enter' && !msg.ctrl && !msg.alt && selectedSetting(model.settings) === 'speech-setup'
          && service !== undefined) {
          return [applySettings(model, { ...model.settings, speechSetup: false, speechStatus: 'Downloading Kokoro…', selected: model.settings.selected - 1 }), [
            (emit) => {
              void service.setup().then(
                (ready) => emit({ type: 'speech.setup', service: ready }),
                () => emit({ type: 'speech.setup' }),
              );
              return undefined;
            },
          ]];
        }
        return [applySettings(model, settingsKey(model.settings, msg)), []];
      }

      if (active === 'palette' && model.palette !== undefined) {
        const { palette, view } = updateDebugPalette(model.palette, msg);
        const underlying = palette === undefined ? dismissView(model.focus, 'palette') : model.focus;
        if (view === undefined) return [{ ...model, palette, focus: underlying }, []];
        if (view === 'parley-history') {
          const commands: Cmd<Message>[] = [];
          refreshHistory(commands);
          return [{
            ...model, palette, focus: focusView(underlying, 'history'),
            history: { ...model.history, open: true },
          }, commands];
        }
        if (view === 'synth-stage') {
          return [{
            ...model,
            palette,
            focus: focusView(underlying, 'main'),
            studio: { ...model.studio, spec: { ...model.studio.spec, visible: true } },
          }, []];
        }
        return [{ ...model, palette, view, focus: focusView(underlying, 'main'), themeScroll: 0 }, []];
      }

      if (active === 'chat') {
        if (!msg.ctrl && !msg.alt && msg.key === 'i') return [openEditor(model), []];
        const chat = historyKey(model.chat, msg, chatDrawerSize(model.rows, 1).list, {
          ctx: activeContext, width: drawerLayout(model.columns, model.settings, model.history, model.project).workspace,
        });
        if (chat !== undefined) return [{ ...model, chat }, []];
        if (!msg.ctrl && !msg.alt && msg.key === 'escape') return toggleChat(model);
        return [model, []];
      }
      if (active === 'history') {
        const history = historyKey(model.history, msg, model.rows);
        if (history !== undefined) return [history === model.history ? model : { ...model, history }, []];
        if (msg.key === 'escape' && !msg.ctrl && !msg.alt) {
          return [{
            ...model, history: { ...model.history, open: false }, focus: dismissView(model.focus, 'history'),
          }, []];
        }
        return [model, []];
      }

      if (model.view === 'theme-playground') {
        if (msg.ctrl || msg.alt) return [model, []];
        if (msg.key === 'escape') return [{ ...model, view: 'workspace' }, []];
        const page = Math.max(1, model.rows - 3);
        const offsets: Record<string, number> = {
          up: model.themeScroll - 3,
          down: model.themeScroll + 3,
          pageup: model.themeScroll - page,
          pagedown: model.themeScroll + page,
          home: 0,
          end: Number.POSITIVE_INFINITY,
        };
        const offset = offsets[msg.key];
        if (offset === undefined) return [model, []];
        return [{
          ...model, themeScroll: scrollThemePlayground(
            activeContext, drawerLayout(model.columns, model.settings, model.history, model.project).workspace, model.rows, offset,
          ),
        }, []];
      }

      if (active === 'studio' && input.dispatch(msg) === 'studio') {
        if (msg.ctrl || msg.alt) return [model, []];
        if (msg.key === 'i') return [openEditor(model), []];
        if (msg.key === 'escape') {
          return [{ ...model, focus: dismissView(model.focus, 'studio'), studio: { ...model.studio, spec: { ...model.studio.spec, visible: false } } }, []];
        }
        if (msg.key === 'space' || msg.key === ' ') return [togglePlayback(model), []];
        const layout = drawerLayout(model.columns, model.settings, model.history, model.project);
        const studioLayout = studioBodyLayout(layout.workspace, model.rows, model.studio);
        if (!model.studio.customTrackPlaying && studioLayout?.mixerRow !== undefined) {
          const index = model.studio.mixer ?? 0;
          if (msg.key === 'left' || msg.key === 'right') {
            const mixer = (index + (msg.key === 'left' ? -1 : 1) + controls.length) % controls.length;
            return [{ ...model, studio: { ...model.studio, mixer } }, []];
          }
          const control = controls[index];
          if (control && (msg.key === 'up' || msg.key === 'down')) {
            const value = model.studio.mix?.[control.field] ?? ambient?.telemetry?.()?.[control.field] ?? control.initial;
            return [adjustMixer(model, index, value + (msg.key === 'up' ? 0.05 : -0.05)), []];
          }
        }
        return [model, []];
      }
      if (model.view === 'agent-output') {
        if (msg.key === 'escape' && model.editorLayer === undefined) return [{ ...model, view: 'workspace' }, []];
        if (msg.key === 'pageup' || msg.key === 'pagedown') {
          const delta = (msg.key === 'pageup' ? 1 : -1) * Math.max(1, model.rows - 2);
          const width = drawerLayout(model.columns, model.settings, model.history, model.project).workspace;
          return [{ ...model, agentOffset: scrollAgentOutput(model.agentRun, width, model.rows, model.agentOffset + delta) }, []];
        }
      }

      if (model.project.saving) return [model, []];
      const action = input.dispatch(msg);
      if (action === 'open-editor') return [openEditor(model), []];
      if (action === 'close-editor' && model.editorLayer !== undefined) {
        input.remove(model.editorLayer);
        if (model.project.compose) return [{ ...model, editorLayer: undefined,
          project: { ...model.project, compose: undefined, notice: undefined } }, [() => {
          engine.dispatch({ type: 'draft.replace', text: '', basis: model.basis });
          return undefined;
        }]];
        return [{ ...model, editorLayer: undefined, focus: model.chat.open ? focusView(model.focus, 'chat') : model.focus }, []];
      }
      if (typeof action !== 'object') return [model, []];

      if (action.key === 'enter' && !action.ctrl && !action.alt && !action.shift) {
        if (model.text.trim() === '') return [model, []];
        const compose = model.project.compose;
        if (compose) {
          const file = model.project.state?.history[compose.selection];
          if (!file) return [model, []];
          const base = { name: file.name, revision: file.revision };
          const change: Collaboration = compose.action === 'fork' ? { ...base, action: 'fork', target: model.text.trim() }
            : compose.action === 'edit' ? { ...base, action: 'edit', source: model.text }
            : { ...base, action: 'comment', line: compose.line ?? 0, text: model.text };
          return [{ ...model, project: { ...model.project, saving: true, notice: 'Saving through Echo…' } }, [refreshProject(change)]];
        }
        if (model.agentRun?.running || model.flash?.speechId !== undefined || followUp !== undefined || model.queuedMessages.length > 0
          || bidHandles.length > 0 || parallelHandles.size > 0 || parallelQueue.length > 0) {
          if (model.editorLayer !== undefined) input.remove(model.editorLayer);
          return [{
            ...model, editorLayer: undefined, focus: model.chat.open ? focusView(model.focus, 'chat') : model.focus, queuedMessages: [...model.queuedMessages, { text: model.text, selected: model.settings.agent }],
          }, [() => {
            engine.dispatch({ type: 'draft.replace', text: '', basis: model.basis });
            return undefined;
          }]];
        }
        return submitPrompt(model, model.text, model.settings.agent, true);
      }

      const editingKey = action.ctrl && !action.alt && action.key === 'o'
        ? { ...action, key: 'enter', ctrl: false, shift: true } : action;
      const edited = editDraft(splitDraft(model.text, model.cursor), editingKey);
      const before = edited.before.join('');
      const text = before + edited.after.join('');
      const next = { ...model, cursor: before.length, cursorTime: 0 };
      if (text === model.text) return [next, []];
      return [next, [() => {
        engine.dispatch({ type: 'draft.replace', text, basis: model.basis });
        return undefined;
      }]];
    },
    view: (model) => {
      if (editor && model.focus.active === 'jim') return editor.draw(activeContext, model.columns, model.rows);
      if (model.fps !== undefined) renderedFrames += 1;
      const { columns, rows, text, cursor, editorLayer } = model;
      const layout = drawerLayout(columns, model.settings, model.history, model.project);
      const voice = model.flash?.voice;
      const idleAudio = model.settings.speechEngine || !model.settings.speechEngines ? undefined
        : model.settings.speechEngines.length ? 'Speech off · F2' : 'Speech unavailable · F2';
      const audio = voice === undefined ? model.settings.speechStatus ?? idleAudio
        : `${voice} · ${model.flash?.caption === undefined ? 'Preparing' : 'Speaking'}`;
      const workspace = model.view === 'theme-playground'
        ? drawThemePlayground(activeContext, layout.workspace, rows, model.themeScroll)
        : model.view === 'agent-output'
          ? drawAgentOutput(activeContext, layout.workspace, rows, model.agentRun, model.agentOffset,
            model.agentNotice ?? audio, model.agentTurn, model.reactionAge)
          : createWorkspaceSurface(activeContext, layout.workspace, rows);
      if (model.view === 'workspace') {
        paintStarfield(activeContext, workspace, model.starTime, bunnySeed);
        drawMeshFlyby(activeContext, workspace, model.starTime, flybys, bunnySeed);
        const knot = model.settings.knot;
        const agent = model.agentRun;
        const flash = model.flash;
        const preparing = flash?.speechId !== undefined && flash.caption === undefined;
        const status = {
          turn: model.agentTurn,
          reactionAge: model.reactionAge,
          replying: flash?.reply ? agent?.id : undefined,
          preparing: preparing ? agent?.id : undefined,
          working: agent?.running ? agent.id : undefined,
          speaking: model.speechLevel === undefined ? undefined : agent?.id,
          queued: followUp?.profile.id,
          raisedHands: model.raisedHands,
          level: model.speechLevel === null ? 0.58 + 0.34 * Math.sin(model.starTime * 13) : model.speechLevel ?? 0,
        };
        const knotPose = {
          ...knot, distance: arrivingKnotDistance(knot.distance, model.knotArrivalTime),
        };
        if (agents !== undefined && agents.profiles.length > 0) {
          drawKittenStage(activeContext, workspace, model.starTime, knotPose, model.speechRotation, status, agents.profiles);
        } else {
          drawKnotPair(activeContext, workspace, model.starTime, knotPose, model.speechRotation, status);
        }
        paintButtons(activeContext, workspace, model.project, buttonAgents);
      }
      if (model.studio.progress > 0 && model.view === 'workspace') {
        const studioSurface = drawSynthStudioDrawer(activeContext, layout.workspace, rows, {
          ...model.studio,
          focused: model.focus.active === 'studio',
          light: model.settings.light,
          elapsed: model.starTime,
          ambientActive: model.settings.ambientMusic ?? false,
          telemetry: ambient?.telemetry?.(),
        });
        if (studioSurface !== undefined) workspace.blit(studioSurface, 0, 0);
      }
      const chatSize = chatDrawerSize(rows, model.chat.progress);
      if (model.flash !== undefined && (model.view === 'workspace' || (model.flash.speechId !== undefined && !model.agentRun?.tool))) {
        const inset = knotPairInset(rows);
        const replyTop = model.view === 'workspace' && model.flash.reply && inset > 0
          ? (chatSize.visible > 0 ? Math.max(0, chatSize.top - 4) : rows - inset) : 0;
        const composerRows = model.composerProgress > 0 ? 3 : 0;
        const flash = model.flash;
        const endRow = Math.max(replyTop, chatSize.visible > 0 ? chatSize.top : rows - (replyTop > 0 ? composerRows + 1 : 0));
        if (flash.speechId === undefined) {
          drawPromptFlash(activeContext, workspace, flash.text, flash.age, replyTop, endRow,
            flash.progress ?? (flash.reply ? flash.age / Math.max(1, (flash.duration ?? PROMPT_FLASH_SECONDS) - 1) : undefined),
            flash.duration, flash.reply ? agentColor(model.agentRun?.id) : undefined, flash.reply === true);
        } else if (flash.caption !== undefined) {
          const progress = flash.progress ?? flash.age / readingSeconds(flash.caption);
          drawPromptFlash(activeContext, workspace, flash.text, 0, replyTop, endRow, progress, undefined, agentColor(model.agentRun?.id), true);
        }
      }
      if (model.view !== 'theme-playground' && chatSize.visible === 0 && model.composerProgress > 0) {
        renderWorkspace(activeContext, layout.workspace, model.view === 'workspace' ? Math.max(0, rows - 1) : rows, { draft: text }, cursor, workspace,
          model.settings.cursor, model.cursorTime, editorLayer !== undefined && model.focus.active === 'main',
          model.composerProgress);
      }
      if (model.fps !== undefined && rows > 0 && layout.workspace > 0) {
        const label = `FPS ${model.fps}`;
        const width = Math.min(label.length, layout.workspace);
        const meter = stringToSurface(label, width, 1);
        const token = activeContext.surface('primary');
        meter.fill({ char: ' ', fg: token.hex, bg: token.bg }, 0, 0, width, 1, { fg: true, bg: true });
        workspace.blit(meter, layout.workspace - width, 0);
      }

      if (model.view === 'workspace') {
        if (chatSize.visible > 0) {
          const drawer = createWorkspaceSurface(activeContext, layout.workspace, chatSize.height);
          const composer = createWorkspaceSurface(activeContext, layout.workspace, chatSize.composer);
          renderWorkspace(activeContext, layout.workspace, chatSize.composer, { draft: text }, cursor, composer,
            model.settings.cursor, model.cursorTime, editorLayer !== undefined && model.focus.active === 'main');
          drawer.blit(composer, 0, 0);
          drawer.blit(renderChat(activeContext, model.chat, layout.workspace, chatSize.list, model.focus.active === 'chat'),
            0, chatSize.composer);
          workspace.blit(drawer, 0, chatSize.top, 0, 0, layout.workspace, chatSize.visible);
        } else {
          renderChat(activeContext, initialHistoryPanel, 0, 0);
        }
        const active = model.agentRun?.running || model.flash?.speechId !== undefined ? model.agentRun?.id : undefined;
        const activity = model.agentRun?.running ? model.agentRun.toolProgress ?? audio : audio;
        paintChatControl(activeContext, workspace, model.chat.open, active, earthlingNext ? 'Earthling' : followUp?.profile.id,
          model.queuedMessages.length, activity, FLOOR_MODE_INFO[model.floorMode].shortLabel, model.raisedHands);
      }

      let screen = workspace;
      if (layout.inset > 0 || layout.history.visible > 0) {
        screen = createWorkspaceSurface(activeContext, columns, rows);
        screen.blit(workspace, layout.inset, 0);
        if (layout.project.visible > 0) {
          const drawer = drawProject(activeContext, model.project, layout.project.full, rows);
          screen.blit(drawer, layout.settings.visible, 0, layout.project.full - layout.project.visible, 0, layout.project.visible, rows);
        }
        if (layout.settings.visible > 0) {
          const drawer = drawSettings(activeContext, model.settings, layout.settings.full, rows, model.focus.active === 'settings');
          screen.blit(drawer, 0, 0, layout.settings.full - layout.settings.visible, 0, layout.settings.visible, rows);
        }
        if (layout.history.visible > 0) {
          const drawer = renderHistory(activeContext, model.history, layout.history.full, rows, model.focus.active === 'history');
          screen.blit(drawer, columns - layout.history.visible, 0, 0, 0, layout.history.visible, rows);
        }
      }
      if (rows > 0 && columns > 0) {
        // Keep the top edge on the workspace background as drawers enter and leave.
        if (!model.studio.progress) screen.fill({ char: ' ', bg: activeContext.surface('primary').bg }, 0, 0, columns, 1, { bg: true });
      }
      if (layout.history.visible === 0) renderHistory(activeContext, initialHistoryPanel, 0, 0);
      for (const overlay of renderNotificationStack(model.notifications, { screenWidth: columns, screenHeight: rows, ctx: activeContext, margin: 1 })) {
        if (overlay.surface !== undefined) screen.blit(overlay.surface, overlay.col, overlay.row);
      }
      return model.focus.active === 'palette' && model.palette !== undefined
        ? drawDebugPalette(activeContext, screen, model.palette) : screen;
    },
  };

  // Keep modal bindings above text entry only while the corresponding view owns focus.
  let layer: number | undefined;
  return {
    ...app,
    update(msg, model) {
      const [updated, commands] = app.update(msg, model);
      let next = updated;
      if (editor && model.focus.active === 'jim' && next.focus.active !== 'jim') {
        next = { ...next, focus: focusView(next.focus, 'jim') };
      }
      const active = next.focus.active;
      if (active !== model.focus.active) {
        if (layer !== undefined) input.remove(layer);
        layer = active === 'studio' || active === 'jim'
          ? input.push({ handle: () => active }, { name: active }) : undefined;
      }
      return [next, commands];
    },
  };
}

export function createDeskApp(
  ctx: BijouContext, engine: DeskEngine, readHistory: ReadHistory = async () => ({ status: 'missing' }),
  agents?: Agents, flybys: readonly BrailleMesh[] = [], speech?: Speech, bunnySeed = 0, readChat: () => Promise<RecordSnapshot> = async () => ({ status: 'missing' }), readPaste?: ReadPaste, ambient?: AmbientPort, openJim?: OpenEditor,
): App<Model, Message> {
  return createCosmosRuntime(ctx, engine, readHistory, agents, flybys, speech, bunnySeed, readChat, readPaste, ambient, openJim);
}
