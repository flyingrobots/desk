import {
  describeRoom, draftSubmissionId, type DraftLink, type FloorDecision, type HumanReference,
  type LedgerLine, type Preparation, type RoomEntry, type RoomFact,
} from './room-ledger.js';
import { roomLedger } from './ui/room-ledger.js';
import { workspaceShortcuts } from './blocks/shortcuts.js';
import { component, terminal, type Mount } from './blocks/view.js';
import { debugPalette, launchpad } from './blocks/shell.js';
import { fpsMeter, microphone, notifications, sendMode } from './blocks/status.js';
import { ConversationSpeech } from './interjection.js';
import { ProjectEditor, type OpenEditor, type EditorEvent } from './ui/project-editor.js';
import type { Collaboration, ProjectState } from './project.js';
import { avatarButtons, drawProjectBlock, initialProject, paintButtonsBlock, projectRows, type ProjectPanel } from './ui/project-drawer.js';
import { isToolCommand, TOOL_HELP } from './pure-tool-protocol.js';
import type { ReadPaste } from './ui/terminal-keys.js';
import { signReply } from './agent-persona.js';
import { plainSpeech, previewReply, SentenceQueue } from './agent-reply.js';
import { createRecordListBlock, type RecordSnapshot } from './blocks/record-list.js';
import { chatDrawerSize, paintChatControlBlock } from './ui/chat-drawer.js';
import { agentColor } from './ui/agent-colors.js';
import { REACTION_SECONDS } from './ui/agent-faces.js';
import type { Speech } from './speech.js';
import { insertSpeech, resolveSpokenAddress, microphoneLabel, type Dictation, type DictationEvent, type Progress } from './dictation.js';
import { sanitizePlainTerminalText, type Surface, type BijouContext } from '@flyingrobots/bijou';
import {
  createInputStack, createNotificationState, isKeyMsg, isMouseMsg, isPulseMsg, isResizeMsg,
  notificationsNeedTick, pushNotification, quit, tickNotifications,
  type App, type Cmd, type CommandPaletteState, type KeyMsg, type NotificationState,
} from '@flyingrobots/bijou-tui';
import {
  AGENT_OUTPUT_LIMIT, routePrompt,
  type AgentEvent, type AgentProfile, type AgentRun, type Agents,
} from './agents.js';
import {
  GroupChatRoom, normalizeHumanInput, VirtualScheduler,
  type GeneratedReply, type RoomAgentPort, type RoomMessage,
} from './group-chat.js';
import type { AmbientPort } from './node-ambient.js';
import { admitStudioBatch, studioRefusalMessage, studioReply, type StudioAction, type StudioRefusal } from './studio-bridge.js';
import { drawAgentOutputBlock, scrollAgentOutput } from './ui/agent-output.js';
import { editDraft } from './blocks/text-entry.js';
import { defaultTyping, typingSounds, type TypingPort } from './typing.js';
import type { HistorySnapshot, ReadHistory } from './parley-history.js';
import type { DeskEngine, DraftChanged, DraftInspection, PromptSubmitted } from './desk-engine.js';
import { createWorkspaceSurface, lowerWorkspace, splitDraft } from './ui/bijou-workspace.js';
import { openDebugPalette, updateDebugPalette, type DeskView } from './ui/debug-palette.js';
import { drawThemePlaygroundBlock, scrollThemePlayground } from './ui/theme-playground.js';
import {
  controls, mixerLayout, studioBodyLayout, drawSynthStudioDrawerBlock, initialSynthStudio, slideSynthStudio, type SynthStudioState,
} from './ui/synth-studio-drawer.js';
import {
  createHistoryRenderer, historyKey, historyMouse, historyWidths, initialHistoryPanel, resizeHistory,
  slideHistory, updateHistory, type HistoryPanel,
} from './ui/history-panel.js';
import { drawMeshFlybyBlock } from './ui/bunny-flyby.js';
import { drawPromptFlashBlock, PROMPT_FLASH_SECONDS, readingSeconds } from './ui/prompt-flash.js';
import {
  drawSettingsBlock, initialSettings, moveSettings, selectSettingsRow, settingsContext,
  selectedSetting, settingsKey, settingsWidths, slideSettings, type SettingsPanel,
} from './ui/settings.js';
import { drawerProgress, drawerVisibleWidth } from './ui/drawer-motion.js';
import { arrivingKnotDistance, drawKittenStageBlock, drawKnotPairBlock, KNOT_ARRIVAL_SECONDS, knotPairInset, type BrailleMesh } from './ui/torus-knot.js';
import { paintStarfieldBlock, STARFIELD_FRAME_SECONDS } from './ui/starfield.js';
import { cycleView, dismissView, focusView, initialViewFocus, type ViewFocus } from './ui/view-focus.js';

const SPEECH_START_IMPULSE = 12;

function readDraft(engine: DeskEngine) {
  let latest: DraftChanged | undefined;
  engine.subscribeToDraft(event => { latest = event; }).dispose();
  return latest;
}

// Isolated Chat route. Retrying a pending transfer reuses the verified submission.
export async function submitChatDraft(engine: DeskEngine, agents: Agents, room: RoomEntry, observed: DraftChanged) {
  const { text, commitId } = observed;
  const source = observed.submittedFrom ?? observed.basis;
  const entry = structuredClone(room);
  if (!agents.postDraft || !source || !commitId) throw Error('Missing Echo draft or recorder.');
  if (readDraft(engine)?.basis === source) {
    if (!agents.bindRoom) throw Error('Missing room verifier.');
    await agents.bindRoom(entry.binding, entry);
  }
  const current = readDraft(engine);
  let draft: DraftLink | undefined;
  if (current?.basis === source) {
    if (current.submittedFrom || current.commitId !== commitId || current.text !== text) throw Error('Conflicting draft.');
    const submitted = engine.dispatch({ type: 'prompt.submit', basis: source, text, clearDraft: false });
    if (!submitted?.basis || !submitted.commitId || submitted.text !== text) throw Error('Missing Echo submission.');
    draft = { bindingId: entry.commitId, source, basis: submitted.basis, commitId: submitted.commitId };
  } else if (current?.submittedFrom === source && current.text === text && current.basis && current.commitId) {
    draft = { bindingId: entry.commitId, source, basis: current.basis, commitId: current.commitId };
  }
  const receipt = await agents.postDraft(entry, source, text, draft);
  if (!receipt.commitId || receipt.submissionId !== draftSubmissionId(entry.commitId, source)
    || receipt.draft.source !== source || receipt.draft.bindingId !== entry.commitId
    || (draft && (receipt.draft.basis !== draft.basis || receipt.draft.commitId !== draft.commitId))) {
    throw Error('Conflicting draft receipt.');
  }
  const latest = readDraft(engine);
  if (latest?.submittedFrom === source && latest.text === text
    && latest.basis === receipt.draft.basis && latest.commitId === receipt.draft.commitId) {
    engine.dispatch({ type: 'draft.replace', basis: latest.basis, text: '' });
  }
  return receipt;
}

type SpeechEvent =
  | { type: 'speech.aside'; id: number; line?: { speaker: string; text: string } }
  | { type: 'speech.caption'; id: number; text: string }
  | { type: 'speech.level'; id: number; level: number | null; progress?: number | undefined }
  | { type: 'speech.done'; id: number; error?: string }
  | { type: 'speech.setup'; service?: Speech };

type FloorEvent =
  | { type: 'floor.ledger'; lines: readonly LedgerLine[] }
  | { readonly type: 'floor.typing'; readonly epoch: number; readonly id: string; readonly typing: boolean }
  | { readonly type: 'floor.agent.started'; readonly epoch: number; readonly id: string }
  | { readonly type: 'floor.agent.output'; readonly epoch: number; readonly id: string; readonly event: Extract<AgentEvent, { type: 'agent.output' }> }
  | { readonly type: 'floor.agent.ended'; readonly epoch: number; readonly id: string; readonly event: Extract<AgentEvent, { type: 'agent.ended' }> }
  | { readonly type: 'floor.bid.failures'; readonly epoch: number; readonly failures: readonly { readonly id: string; readonly error: string }[] };

// A restored draft carries a lookup key, never permission to start a provider.
interface PostRetry {
  readonly submissionId: string;
  readonly priorId: string | undefined;
  readonly priorHuman: HumanReference | undefined;
  readonly text: string;
  readonly prompt: string;
  readonly mentions: readonly string[];
}

type Message =
  | { type: 'post.refused'; retry: PostRetry; basis: string | undefined }
  | { type: 'dictation'; id: number; event: DictationEvent }
  | EditorEvent
  | { type: 'cosmos.suspend' }
  | { type: 'cosmos.resume' }
  | { type: 'cosmos.background_tick'; readonly dt: number }
  | { type: 'studio.track_ended'; error?: string | undefined; restoreAmbient?: boolean | undefined; restoreTrackName?: string | undefined }
  | { type: 'studio.ambient_ended'; error: string }
  | { type: 'project.snapshot'; saving?: boolean; state?: ProjectState; error?: string }
  | { type: 'terminal.paste'; text: string }
  | { type: 'chat.snapshot'; snapshot: RecordSnapshot }
  | SpeechEvent
  | DraftChanged
  | PromptSubmitted
  | AgentEvent
  | FloorEvent
  | { type: 'history.snapshot'; snapshot: HistorySnapshot };

type InputAction = KeyMsg | 'open-editor' | 'close-editor' | 'studio' | 'jim';

interface Model {
  ledger: readonly LedgerLine[];
  autoSend: boolean;
  pendingSend?: { text: string; remainingMs: number } | undefined;
  reviewDraft?: boolean;
  retryPost?: PostRetry | undefined;
  mic?: Progress | undefined;
  columns: number;
  rows: number;
  text: string;
  basis?: string | undefined;
  cursor: number;
  inspection?: DraftInspection;
  editorLayer: number | undefined;
  settings: SettingsPanel;
  project: ProjectPanel;
  fps?: number | undefined;
  aside?: { id: number; speaker: string; text: string } | undefined;
  agentRun?: AgentRun | undefined;
  typingAgent?: string | undefined;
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
  speechLevel?: number | null | undefined;
  knotArrivalTime: number;
  history: HistoryPanel;
  chat: HistoryPanel;
  studio: SynthStudioState;
  focus: ViewFocus;
  cursorTime: number;
  composerProgress: number;
  notifications: NotificationState<Message>;
  notificationTime: number;
  flash?: { text: string; age: number; reply?: true; speechId?: number; voice?: string; caption?: string; progress?: number | undefined; duration?: number } | undefined;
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

function latestHumanBurst(history: readonly RoomMessage[]): RoomMessage[] {
  let index = history.length - 1;
  while (index >= 0) {
    const entry = history[index];
    if (entry === undefined || entry.sender.isHuman) break;
    index -= 1;
  }
  const burst: RoomMessage[] = [];
  while (index >= 0) {
    const entry = history[index];
    if (entry === undefined || !entry.sender.isHuman) break;
    burst.unshift(entry);
    index -= 1;
  }
  return burst;
}

export function createCosmosRuntime(
  ctx: BijouContext, engine: DeskEngine, readHistory: ReadHistory = async () => ({ status: 'missing' }),
  agents?: Agents, flybys: readonly BrailleMesh[] = [], speech?: Speech, bunnySeed = 0, readChat: () => Promise<RecordSnapshot> = async () => ({ status: 'missing' }), readPaste?: ReadPaste, ambient?: AmbientPort, openJim?: OpenEditor, typingPort?: TypingPort, dictation?: Dictation,
): App<Model, Message> & { renderBlocks(m: Mount, model: Model): Surface } {
  let editor: ProjectEditor | undefined;
  let beforeJim = initialViewFocus.active;
  const renderWorkspace = lowerWorkspace();
  let activeContext = settingsContext(ctx, initialSettings.light);
  let fpsElapsed = 0;
  let renderedFrames = 0;
  let pendingStarTime = 0;
  let speechService = speech;
  let speechLifetime = new AbortController();
  let audioSuspended = false;
  let activeToolGeneration = 0;
  let nextSpeechId = 0;
  let rawReply = '';
  let narration: SentenceQueue | undefined;

  let activeVoice: { speaker: string; id: number; turn?: string | undefined } | undefined;
  function interruptSpeech(): void {
    if (activeVoice) {
      noteRoom({ kind: 'interrupted', id: activeVoice.speaker }, activeVoice.turn);
      activeVoice = undefined;
    }
    speechLifetime.abort();
    speechLifetime = new AbortController();
  }

  let nextInterjection = 0;
  function startNarration(model: Model, speaker: string, tool = false): SentenceQueue | undefined {
    const engine = model.settings.speechEngine;
    const service = speechService;
    if (model.mic || audioSuspended || !engine || !service) return undefined;
    const id = ++nextSpeechId;
    const signal = speechLifetime.signal;
    const voice = agents?.profiles.find(profile => profile.id === speaker)?.voice;
    const mode = model.settings.dynamics;
    const turn = currentBurstTurnId;
    activeVoice = { speaker, id, turn };
    const live = !tool && agents?.interject && mode && mode !== 'Polite' ? new ConversationSpeech({
      mode, speaker, signal, listen: agents.interject,
      topic: activeBurstMessages.map(entry => entry.text).join(' ').slice(-600),
      listeners: agents.profiles.map(profile => ({
        profile: configuredAgent(profile, model.settings),
        tendency: model.settings.tendencies?.get(profile.id) ?? 'Normal',
      })),
      eligible: () => !signal.aborted && currentSettings.dynamics === mode && roomScheduler.now() >= nextInterjection,
      async contribute(profile, line) {
        const words = plainSpeech(line.text).trim();
        if (!words) return;
        nextInterjection = roomScheduler.now() + (mode === 'Natural' ? 12000 : 4000);
        try {
          await service.speak('desk-' + profile.id, words, engine, signal,
            level => roomEmit?.({ type: 'speech.level', id, level }),
            () => {
              if (!signal.aborted) roomEmit?.({ type: 'speech.aside', id, line: { speaker: profile.id, text: line.text } });
            }, profile.voice);
          if (turn && !signal.aborted) {
            const text = '[Interjected during ' + speaker + '’s reply] ' + line.text;
            void agents.recordInterjection?.(turn, profile.id, text).catch(() => undefined);
          }
        } finally {
          roomEmit?.({ type: 'speech.aside', id });
        }
      },
    }) : undefined;
    let firstSentence = true;
    return new SentenceQueue(id, signal, (text, fraction) => {
      if (firstSentence) {
        firstSentence = false;
        noteRoom({ kind: 'synthesis', id: speaker }, turn);
      }
      const play = (part: string, caption: Parameters<Speech['speak']>[5]) => service.speak(
        'desk-' + speaker, part, engine, signal,
        (level, progress) => roomEmit?.({ type: 'speech.level', id, level, progress: progress === undefined ? undefined : fraction(progress) }),
        caption, voice,
      );
      const caption = (words: string): void => roomEmit?.({ type: 'speech.caption', id, text: words });
      return live ? live.speak(text, play, caption) : play(text, caption);
    });
  }
  let activeToolAgent: ReturnType<Agents['start']> | undefined;
  const buttonAgents = agents?.profiles.length ? agents.profiles.slice(0, 3).map((p) => p.id) : undefined;

  const sounds = typingPort && typingSounds(typingPort);
  let recordingId = 0;
  const roomScheduler = new VirtualScheduler();
  let roomEmit: ((msg: Message) => void) | undefined;
  let inUpdate = false;
  const emitFromRoom = (msg: Message): void => {
    if (!inUpdate) roomEmit?.(msg);
  };

  let currentSettings: SettingsPanel = {
    ...initialSettings,
    modelChoices: new Map(agents?.profiles.flatMap((p) => (p.model ? [[p.id, p.model]] : []))),
    agentModels: new Map(agents?.profiles.flatMap(({ id, models }) => (models === undefined ? [] : [[id, models]]))),
  };
  let burstGeneration = 0;
  let currentBurstTurnId: string | undefined;
  let currentHuman: HumanReference | undefined;
  let pendingPost: Pick<PostRetry, 'submissionId' | 'priorId' | 'priorHuman'> | undefined;
  let pendingTurnChain: Promise<string | undefined> = Promise.resolve(undefined);
  let activeBurstMessages: RoomMessage[] = [];
  let burstWindowOpen = false;
  const presentedReplies = new Set<string>();

  function resetBurstState(): void {
    burstGeneration += 1;
    agents?.abandonRecordedTurn?.(currentBurstTurnId);
    burstWindowOpen = false;
    activeBurstMessages = [];
    currentBurstTurnId = undefined;
    currentHuman = undefined;
    pendingPost = undefined;
    pendingTurnChain = Promise.resolve(undefined);
  }

  function configuredAgent(profile: AgentProfile, settings: SettingsPanel): AgentProfile {
    const selected = settings.modelChoices?.get(profile.id) ?? profile.model ?? profile.models?.[0];
    return selected === undefined ? profile : {
      ...profile, model: selected, args: profile.args.map((arg) => (arg === '{model}' ? selected : arg)),
    };
  }

  function warmSpeech(engineName: string | undefined): void {
    if (engineName !== undefined) void speechService?.warm?.(engineName, speechLifetime.signal).catch(() => undefined);
  }

  const roomAgents: readonly RoomAgentPort[] = (agents?.profiles ?? []).map((profile): RoomAgentPort => ({
    id: profile.id,
    async bid(window, signal, limits) {
      if (!await pendingTurnChain || signal.aborted) return { pass: true, score: 0 };
      if (agents?.bid !== undefined) {
        return await agents.bid(configuredAgent(profile, currentSettings), window, signal, limits);
      }
      const preferred = agents?.defaultAgent ?? agents?.profiles[0]?.id;
      return profile.id === preferred ? { pass: false, score: 10 } : { pass: true, score: 0 };
    },
    async generate(history, signal, options) {
      const turnId = await pendingTurnChain;
      if (!turnId || signal.aborted || agents === undefined) return null;
      burstWindowOpen = false;
      const expectedEpoch = room.epoch;
      const burst = activeBurstMessages.length > 0 ? activeBurstMessages : latestHumanBurst(history);
      const prompt = burst.map((entry) => entry.text).join('\n');
      emitFromRoom({ type: 'floor.agent.started', epoch: expectedEpoch, id: profile.id });
      return await new Promise<GeneratedReply | null>((resolve) => {
        if (signal.aborted) {
          resolve(null);
          return;
        }
        let settled = false;
        let startedReturned = false;
        let awaitingOutput = true;
        let deferredResult: GeneratedReply | null | undefined;
        let deferredEndedEvent: Extract<AgentEvent, { type: 'agent.ended' }> | undefined;
        let handle: ReturnType<Agents['start']> | undefined;

        const presentCompleted = (event: Extract<AgentEvent, { type: 'agent.ended' }>): void => {
          presentedReplies.add(`${expectedEpoch}:${profile.id}`);
          emitFromRoom({ type: 'floor.typing', epoch: expectedEpoch, id: profile.id, typing: false });
          emitFromRoom({ type: 'floor.agent.ended', epoch: expectedEpoch, id: profile.id, event });
        };

        const finish = (value: GeneratedReply | null): void => {
          if (settled) return;
          settled = true;
          signal.removeEventListener('abort', onAbort);
          resolve(value);
        };
        const onAbort = (): void => {
          handle?.dispose();
          finish(null);
        };
        signal.addEventListener('abort', onAbort, { once: true });

        try {
          handle = agents.start(
            configuredAgent(profile, currentSettings),
            prompt,
            (event) => {
              if (settled || deferredEndedEvent !== undefined) return;
              if (signal.aborted || room.epoch !== expectedEpoch) {
                finish(null);
                return;
              }
              if (event.type === 'agent.output') {
                if (awaitingOutput && !event.toolProgress && event.text.trim()) {
                  awaitingOutput = false;
                  noteRoom({ kind: 'firstOutput', id: profile.id }, currentBurstTurnId);
                }
                emitFromRoom({ type: 'floor.agent.output', epoch: expectedEpoch, id: profile.id, event });
                return;
              }
              if (event.error !== undefined) {
                if (!startedReturned) {
                  deferredEndedEvent = event;
                  deferredResult = null;
                  return;
                }
                presentCompleted(event);
                finish(null);
                return;
              }
              if (event.declined) {
                const declinedResult: GeneratedReply = { text: '', declined: true };
                if (!startedReturned) {
                  deferredEndedEvent = event;
                  deferredResult = declinedResult;
                  return;
                }
                presentCompleted(event);
                finish(declinedResult);
                return;
              }
              const replyValue: GeneratedReply = {
                text: event.response ?? '',
                turnId,
              };
              if (!startedReturned) {
                deferredEndedEvent = event;
                deferredResult = replyValue;
                return;
              }
              presentCompleted(event);
              finish(replyValue);
            },
            turnId,
            options.mentioned,
          );
          startedReturned = true;
          if (signal.aborted) {
            handle.dispose();
            finish(null);
            return;
          }
          if (deferredEndedEvent !== undefined) {
            presentCompleted(deferredEndedEvent);
          }
          if (deferredResult !== undefined) finish(deferredResult);
        } catch (error) {
          if (!signal.aborted && room.epoch === expectedEpoch) {
            emitFromRoom({
              type: 'floor.agent.ended',
              epoch: expectedEpoch,
              id: profile.id,
              event: { type: 'agent.ended', error: error instanceof Error ? error.message : 'Agent could not start.' },
            });
          }
          finish(null);
        }
      });
    },
  }));

  async function recordRoom(fact: RoomFact, turn: Promise<string | undefined>) {
    const turnId = await turn;
    const committed = agents?.recordRoom ? await agents.recordRoom(fact, turnId) : fact;
    roomEmit?.({ type: 'floor.ledger', lines: describeRoom(committed) });
    return committed;
  }

  async function authorizeFloor(fact: Preparation | FloorDecision, chain: Promise<string | undefined>) {
    const human = currentHuman;
    const turn = await chain;
    if (!agents?.recordRoom || !turn || !human || chain !== pendingTurnChain || !agents.verifyRoomRelease) {
      throw Error('Missing human authority.');
    }
    const intent = { ...fact, human };
    const committed = await recordRoom(intent, chain);
    await agents.verifyRoomRelease(intent, turn);
    if (committed.kind !== intent.kind || chain !== pendingTurnChain) throw Error('Stale floor receipt.');
    return intent;
  }

  // A new submission replaces pendingTurnChain before it cancels the old round.
  let evaluatingTurn = pendingTurnChain;
  function noteRoom(fact: RoomFact, turn?: string): void {
    if (!roomEmit) return;
    // A stopped recorder can be awaiting acknowledgement of an already
    // committed post. Revoke its known ID without waiting for that promise.
    if (fact.kind === 'cancel') {
      const human = pendingPost ? pendingPost.priorHuman : currentHuman;
      if (human) fact = { kind: 'cancel', human };
      if (pendingPost) fact = { ...fact, submissionId: pendingPost.submissionId };
    }
    const chain = fact.kind !== 'cancel' ? pendingTurnChain
      : pendingPost ? Promise.resolve(pendingPost.priorId)
      : currentBurstTurnId ? Promise.resolve(currentBurstTurnId) : evaluatingTurn;
    void recordRoom(fact, turn ? Promise.resolve(turn) : chain).catch(() => {
      roomEmit?.({ type: 'floor.ledger', lines: [{ text: 'Ledger write failed', tone: 'error' }] });
    });
  }

  async function authorizeBids(intent: Preparation): Promise<Preparation> {
    const chain = evaluatingTurn;
    if (!await chain || intent.epoch !== room.epoch) throw Error('Missing room authority.');
    const committed = await authorizeFloor(intent, chain);
    if (committed.kind !== 'prepare') throw Error('Missing preparation receipt.');
    return committed;
  }

  const room = new GroupChatRoom({
    agents: () => roomAgents,
    scheduler: roomScheduler,
    callbacks: {
      ...(agents?.recordPrepared ? { onPrepare: authorizeBids } : { onPoll: authorizeBids }),
      onEvaluationStarted() { evaluatingTurn = pendingTurnChain; },
      onActivity: noteRoom,
      onDecision(decision) {
        if (!agents?.recordRoom) throw Error('Missing room recorder.');
        const turn = pendingTurnChain;
        return authorizeFloor(decision, turn).then(async committed => {
          if (committed.kind !== 'decision') throw new Error('Wrong floor receipt.');
          if (committed.prepared) {
            const { id, text, epoch } = committed.prepared;
            const turnId = await turn;
            if (!turnId || epoch !== room.epoch || !agents.recordPrepared) throw Error('Stale preparation.');
            await agents.recordPrepared(turnId, id, text);
            if (epoch === room.epoch) emitFromRoom({ type: 'floor.agent.started', epoch, id });
          }
          return committed;
        });
      },
      onRoundSettled() {
        resetBurstState();
      },
      onTypingIndicator(agentId, typing) {
        emitFromRoom({ type: 'floor.typing', epoch: room.epoch, id: agentId, typing });
      },
      onBidFailures(failures) {
        emitFromRoom({ type: 'floor.bid.failures', epoch: room.epoch, failures });
      },
      onGenerateFailure(agentId, error) {
        emitFromRoom({
          type: 'floor.agent.ended',
          epoch: room.epoch,
          id: agentId,
          event: { type: 'agent.ended', error },
        });
      },
      onPostMessage(agentId, replyText) {
        burstWindowOpen = false;
        const epoch = room.epoch;
        const key = `${epoch}:${agentId}`;
        if (presentedReplies.delete(key)) return;
        emitFromRoom({
          type: 'floor.agent.ended', epoch, id: agentId,
          event: {
            type: 'agent.ended', response: replyText,
            // Prepared prose cannot dispatch studio commands.
            result: true, spoken: plainSpeech(replyText),
          },
        });
      },
    },
  });

  function launchToolAgent(profile: AgentProfile, prompt: string, emit: (event: AgentEvent) => void): AgentEvent | undefined {
    try {
      const generation = ++activeToolGeneration;
      activeToolAgent = agents?.start(profile, prompt, (event) => {
        if (generation === activeToolGeneration) emit(event);
      }, undefined, true);
      return undefined;
    } catch (error) {
      return { type: 'agent.ended', error: error instanceof Error ? error.message : 'Agent could not start.' };
    }
  }

  function stopActiveWork(model: Model): [Model, Cmd<Message>[]] {
    const busy = model.agentRun?.running
      || model.typingAgent !== undefined
      || model.flash?.speechId !== undefined
      || room.isBusy;
    if (!busy) return [model, []];
    activeToolGeneration += 1;
    activeToolAgent?.dispose();
    activeToolAgent = undefined;
    room.stop();
    resetBurstState();
    presentedReplies.clear();
    interruptSpeech();
    return [{
      ...model,
      typingAgent: undefined,
      flash: undefined,
      speechLevel: undefined,
      reactionAge: 0,
      agentRun: model.agentRun === undefined ? undefined : { ...model.agentRun, running: false, error: 'Stopped' },
    }, []];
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
      handle: (key) => (key.key === 'escape' && !key.ctrl && !key.alt ? 'close-editor' : key),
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
    currentSettings = settings;
    if (settings.speechEngine !== model.settings.speechEngine) {
      warmSpeech(settings.speechEngine);
      settings = { ...settings, speechStatus: undefined };
      currentSettings = settings;
    }
    let studio = model.studio;
    if (settings.ambientMusic !== model.settings.ambientMusic) {
      if (!audioSuspended) {
        if (settings.ambientMusic) {
          ambient?.start();
          if (studio.mix) ambient?.setParams(studio.mix);
        } else {
          ambient?.stop();
        }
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
      if (msg.key === workspaceShortcuts.compose.key) return 'open-editor';
      return undefined;
    },
  }, { name: 'workspace' });

  function openTools(model: Model, clearDraft = false): [Model, Cmd<Message>[]] {
    if (model.agentRun?.running || room.isBusy) return [model, []];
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

  function conversational(model: Model, text: string): boolean {
    if (engine.unavailable || !model.autoSend || model.reviewDraft || model.project.compose || model.project.saving
      || model.view !== 'workspace' || model.focus.active !== 'main' || model.editorLayer === undefined
      || (model.agentRun?.tool && model.agentRun.running) || /[\r\n]/u.test(text)) return false;
    const normalized = normalizeHumanInput(text, agents?.profiles.map(p => p.id) ?? []);
    return !normalized.unknownPrefix && !!normalized.prompt.trim() && !normalized.prompt.trimStart().startsWith('/')
      && !routePrompt(text, undefined, agents?.profiles).prompt.trimStart().startsWith('/');
  }

  // Project a proposed edit only from the engine's synchronous readback.
  // A lost receipt must leave the observed source and cursor together.
  function confirmEdit(model: Model, text: string): DraftChanged | undefined {
    const before = latestDraft;
    try {
      engine.dispatch({ type: 'draft.replace', text, basis: model.basis });
    } catch {
      // The edit may have committed. Never retry or advance on a missing receipt.
      return;
    }
    return latestDraft !== before && latestDraft?.text === text ? latestDraft : undefined;
  }

  function unconfirmedEdit(model: Model): [Model, Cmd<Message>[]] {
    return [{ ...model, pendingSend: undefined, notifications: pushNotification(model.notifications, {
      title: 'Edit unconfirmed', message: 'Desk kept the last confirmed draft.',
      variant: 'TOAST', tone: 'ERROR', durationMs: 6000, placement: 'UPPER_RIGHT',
    }, model.notificationTime) }, []];
  }

  function sendOnPause(model: Model, text: string): [Model, Cmd<Message>[]] {
    const [sent, commands] = submitPrompt({ ...model, pendingSend: undefined }, text, true);
    return [sent.reviewDraft ? sent : openEditor({ ...sent, cursor: 0 }), commands];
  }

  function submitPrompt(model: Model, text: string, clearDraft: boolean): [Model, Cmd<Message>[]] {
    const retry = clearDraft && model.retryPost?.text === text ? model.retryPost : undefined;
    model = { ...model, pendingSend: undefined, reviewDraft: false, retryPost: clearDraft ? undefined : model.retryPost };
    currentSettings = model.settings;
    // The engine decides synchronously. Keep the editor and current work
    // untouched until we know that this submission has a receipt.
    function commitPrompt(prompt: string): PromptSubmitted | 'unconfirmed' | undefined {
      try {
        const submitted = engine.dispatch({ type: 'prompt.submit', text: prompt, basis: model.basis, clearDraft });
        if (submitted !== undefined && clearDraft && submitted.commitId === undefined) {
          engine.dispatch({ type: 'draft.replace', text: '', basis: model.basis });
        }
        return submitted;
      } catch {
        // Receipt delivery can throw after Echo has already committed.
        return 'unconfirmed';
      }
    }

    function refused(uncertain: boolean): [Model, Cmd<Message>[]] {
      const notifications = pushNotification(model.notifications, {
        title: uncertain ? 'Prompt status unknown' : 'Prompt not sent',
        message: uncertain ? 'Room send withheld. Echo may have committed. Preserve the draft before restarting Desk.'
          : 'Shorten the draft or start a new session before retrying.',
        variant: 'TOAST', tone: 'ERROR', durationMs: 6000, placement: 'UPPER_RIGHT',
      }, model.notificationTime);
      return [{ ...model, notifications, reviewDraft: true, retryPost: retry }, []];
    }
    const { id: prefix, prompt: routedPrompt } = routePrompt(text, undefined, agents?.profiles);
    if (prefix === undefined && routedPrompt.trim() === '/tools') return openTools(model, clearDraft);

    if (isToolCommand(routedPrompt)) {
      const id = prefix ?? agents?.defaultAgent ?? agents?.profiles[0]?.id;
      if (id === undefined) {
        return [{ ...model, view: 'agent-output', agentNotice: `Add profiles to desk/agents.json. ${TOOL_HELP}` }, []];
      }
      const profile = agents?.profiles.find((candidate) => candidate.id === id);
      if (model.agentRun?.running && model.agentRun.tool !== undefined) {
        return [{ ...model, view: 'agent-output', agentNotice: 'An agent is already running.' }, []];
      }
      if (profile === undefined || agents === undefined) {
        return [{ ...model, view: 'agent-output', agentNotice: `Unknown agent: @${id}` }, []];
      }
      const submitted = commitPrompt(routedPrompt);
      if (submitted === undefined || submitted === 'unconfirmed') return refused(submitted === 'unconfirmed');
      room.stop();
      resetBurstState();
      presentedReplies.clear();
      if (model.flash?.speechId !== undefined) {
        interruptSpeech();
      }
      if (clearDraft && model.editorLayer !== undefined) input.remove(model.editorLayer);
      const launch: Cmd<Message> = (emit) => {
        try {
          return launchToolAgent(configuredAgent(profile, model.settings), submitted.text, emit);
        } catch (error) {
          return { type: 'agent.ended', error: error instanceof Error ? error.message : 'Agent could not start.' };
        }
      };
      return [{
        ...model,
        typingAgent: undefined,
        view: 'agent-output',
        flash: undefined,
        speechLevel: undefined,
        editorLayer: clearDraft ? undefined : model.editorLayer,
        focus: focusView(model.focus, 'main'),
        agentOffset: 0,
        agentNotice: undefined,
        agentTurn: model.agentTurn + 1,
        reactionAge: undefined,
        agentRun: { id, output: '', running: true, tool: 'agent' },
      }, [launch]];
    }

    const profileIds = agents?.profiles.map((candidate) => candidate.id) ?? [];
    const previous = room.history.findLast(entry => !entry.sender.isHuman)?.sender.id;
    const normalized = retry
      ? { prompt: retry.prompt, mentions: retry.mentions, unknownPrefix: undefined }
      : normalizeHumanInput(text, profileIds, previous);
    if (normalized.unknownPrefix !== undefined) {
      return [{ ...model, view: 'agent-output', agentNotice: `Unknown agent: @${normalized.unknownPrefix}` }, []];
    }
    if (normalized.prompt.trim() === '') {
      return [{ ...model, view: 'agent-output', agentNotice: 'Enter a prompt for the agent.' }, []];
    }

    const submitted = commitPrompt(normalized.prompt);
    if (submitted === undefined || submitted === 'unconfirmed') return refused(submitted === 'unconfirmed');

    if (agents === undefined || profileIds.length === 0) {
      room.stop();
      resetBurstState();
      presentedReplies.clear();
      if (clearDraft && model.editorLayer !== undefined) input.remove(model.editorLayer);
      return [{
        ...model,
        typingAgent: undefined,
        view: 'workspace',
        editorLayer: clearDraft ? undefined : model.editorLayer,
        focus: clearDraft && model.chat.open ? focusView(model.focus, 'chat') : model.focus,
      }, [() => submitted]];
    }

    // A new submission interrupts any in-flight turn.
    if (clearDraft && model.editorLayer !== undefined) input.remove(model.editorLayer);
    activeToolGeneration += 1;
    activeToolAgent?.dispose();
    activeToolAgent = undefined;
    if (model.flash?.speechId !== undefined || narration) {
      interruptSpeech();
    }

    const cmd: Cmd<Message> = () => {
      const clearedBasis = latestDraft?.basis;
      const submissionId = retry?.submissionId ?? globalThis.crypto.randomUUID();
      const continuesBurst = burstWindowOpen;
      if (!continuesBurst) {
        burstGeneration += 1;
        currentBurstTurnId = undefined;
        pendingTurnChain = Promise.resolve(undefined);
        // A refused send settles the room. A retry reopens the same turn,
        // whose user rows the provider omits from its context copy.
        activeBurstMessages = retry?.priorId
          ? room.history.filter(entry => entry.sender.isHuman && entry.turnId === retry.priorId)
          : [];
        burstWindowOpen = true;
      }
      const myBurstGeneration = burstGeneration;
      const message: RoomMessage = {
        sender: { id: 'earthling', isHuman: true },
        text: submitted.text,
        rawText: text,
        turnId: retry?.priorId,
        mentions: normalized.mentions,
      };
      pendingTurnChain = pendingTurnChain.then(async () => {
        if (burstGeneration !== myBurstGeneration) return undefined;
        // Share the last committed turn across queued messages. The receipt
        // authorizing this submission must still come from its own write.
        const priorId = retry ? retry.priorId : currentBurstTurnId;
        // A retry can cancel the earlier post, but cannot speak on its behalf.
        const priorHuman = retry ? retry.priorHuman : priorId ? currentHuman : undefined;
        if (!priorId) currentHuman = undefined;
        pendingPost = { submissionId, priorId, priorHuman };
        try {
          if (!agents.recordUserTurn) throw Error('Missing room recorder.');
          const id = await agents.recordUserTurn(submitted.text, 'floor', priorId, submissionId, normalized.mentions);
          if (burstGeneration !== myBurstGeneration) return undefined;
          if (!id || (priorId !== undefined && id !== priorId)) throw Error('Wrong turn receipt.');
          if (!agents.verifyHumanPost || !agents.verifyRoomRelease || !agents.recordRoom
            || (agents.project && !agents.recordPrepared)) throw Error('Missing human admission verifier.');
          const human = await agents.verifyHumanPost({
            submissionId, text: submitted.text, agent: 'floor', mentions: normalized.mentions,
          }, id);
          if (burstGeneration !== myBurstGeneration) return undefined;
          if (human.submissionId !== submissionId || !human.commitId) throw Error('Wrong submission receipt.');
          currentHuman = human;
          currentBurstTurnId = id;
          activeBurstMessages.push(message);
          emitFromRoom(submitted);
          return id;
        } catch {
          if (burstGeneration === myBurstGeneration) emitFromRoom({
            type: 'post.refused',
            basis: clearedBasis,
            retry: { text, priorId, priorHuman, submissionId, prompt: submitted.text, mentions: normalized.mentions },
          });
          return undefined;
        } finally {
          if (burstGeneration === myBurstGeneration) pendingPost = undefined;
        }
      });
      room.onMessage(message, pendingTurnChain);
      return undefined;
    };

    const interruptedRun = model.agentRun?.running ? { ...model.agentRun, running: false } : model.agentRun;
    return [{
      ...model,
      view: 'workspace',
      typingAgent: undefined,
      flash: undefined,
      speechLevel: undefined,
      editorLayer: clearDraft ? undefined : model.editorLayer,
      focus: clearDraft && model.chat.open ? focusView(model.focus, 'chat') : model.focus,
      agentOffset: 0,
      agentNotice: undefined,
      reactionAge: undefined,
      agentRun: interruptedRun,
    }, [cmd]];
  }

  function presentReply(
    model: Model,
    speakerId: string,
    msg: Extract<AgentEvent, { type: 'agent.ended' }>,
    toolRun = false,
  ): [Model, Cmd<Message>[]] {
    const canProposeStudio = !toolRun && !msg.result && !msg.declined && msg.error === undefined
      && msg.studioProposal === undefined && msg.studioError === undefined && msg.studioRefusal === undefined;
    const standalone = canProposeStudio && msg.studioActions === undefined ? studioReply(msg.response ?? '') : undefined;
    const batch = canProposeStudio && msg.studioActions !== null
      ? standalone ?? admitStudioBatch(msg.studioActions)
      : undefined;
    let studioRefusal: StudioRefusal | undefined = msg.studioRefusal ?? batch?.refusal;
    for (const [index, action] of batch?.actions.entries() ?? []) {
      const unavailable = action.type === 'synth.load'
        || (action.type === 'synth.play' && (!ambient?.available || !ambient.playTrack))
        || (action.type === 'synth.stop' && (!ambient?.available || !ambient.stopTrack))
        || ((action.type === 'ambient.start' || action.type === 'ambient.stop' || action.type === 'ambient.set')
          && !ambient?.available);
      if (unavailable) {
        studioRefusal = { index, path: action.type === 'synth.load' ? 'path' : 'op', code: 'unavailable' };
        break;
      }
    }
    const studioError = msg.studioError ?? (studioRefusal && studioRefusalMessage(studioRefusal));
    const response = msg.error === undefined
      ? sanitizePlainTerminalText(standalone?.display ?? msg.response ?? '', { preserveNewlines: true }).trim()
      : '';
    const flash = response !== '' ? {
      text: `[AI] ${speakerId}\n${response}`,
      reply: true as const,
      age: 0,
      duration: readingSeconds(response),
    } : undefined;
    const engineName = model.settings.speechEngine;
    const stream = toolRun ? undefined : narration;
    if (!toolRun) narration = undefined;
    const queue = flash && (stream ?? startNarration(model, speakerId, toolRun));
    const speechId = queue?.id;
    const commands: Cmd<Message>[] = [];
    const speechCmdLaunched = queue !== undefined && !queue.signal.aborted;
    if (speechCmdLaunched) {
      commands.push((emit) => {
        void queue.finish(response, msg.spoken ?? standalone?.spoken).then(
          () => { if (!queue.signal.aborted) emit({ type: 'speech.done', id: queue.id }); },
          () => {
            if (!queue.signal.aborted) emit({ type: 'speech.done', id: queue.id,
              error: `${engineName} playback failed · ${workspaceShortcuts.settings.hint} to change voice` });
          },
        );
        return undefined;
      });
    }
    if (model.project.open) commands.push(refreshProject());
    const studioActions = studioRefusal === undefined ? batch?.actions ?? [] : [];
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
          if (!audioSuspended) ambient?.stopTrack?.();
          if (nextStudio.customTrackPlaying) nextStudio = clearCustomTrack(nextStudio);
          break;
        case 'ambient.stop':
          pendingTrack = undefined;
          if (!audioSuspended) ambient?.stop();
          if (nextSettings.ambientMusic !== undefined) nextSettings = { ...nextSettings, ambientMusic: false };
          if (nextStudio.customTrackPlaying) nextStudio = clearCustomTrack(nextStudio);
          break;
        case 'ambient.start':
          pendingTrack = undefined;
          if (!audioSuspended) {
            ambient?.start();
            if (nextStudio.mix) ambient?.setParams(nextStudio.mix);
          }
          if (nextSettings.ambientMusic !== undefined) nextSettings = { ...nextSettings, ambientMusic: true };
          if (nextStudio.customTrackPlaying) nextStudio = clearCustomTrack(nextStudio);
          break;
        case 'ambient.set':
          if (!audioSuspended) ambient?.setParams(action.params);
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
    if (pendingTrack && !audioSuspended) {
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
      commands.push((emit) => {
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
    currentSettings = nextSettings;
    const streams = new Map(model.project.streams);
    if (msg.error) streams.set(speakerId, ((streams.get(speakerId) ?? '') + '\n' + msg.error).slice(-AGENT_OUTPUT_LIMIT));
    const notifications = studioError === undefined ? model.notifications : pushNotification(model.notifications, {
      title: 'Studio playback failed',
      message: sanitizePlainTerminalText(studioError),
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
      flash: flash === undefined ? model.flash : {
        ...flash,
        ...(speechCmdLaunched && speechId !== undefined && engineName ? {
          speechId, voice: engineName,
          ...(stream && model.flash?.caption ? { caption: model.flash.caption } : {}),
        } : {}),
      },
      reactionAge: toolRun || msg.error !== undefined || (flash !== undefined && !speechCmdLaunched) ? 0 : undefined,
      agentRun: {
        id: speakerId,
        output: model.agentRun?.id === speakerId ? model.agentRun.output : '',
        running: false,
        ...(model.agentRun?.id === speakerId && model.agentRun.tool !== undefined ? { tool: model.agentRun.tool } : {}),
        error: msg.error,
      },
    }, commands];
  }

  function advanceRoomClock(
    model: Model,
    dt: number,
    commands: Cmd<Message>[],
    onlyWhenActive: boolean,
  ): Model {
    let next = model;
    let flashExpireSplitMs: { readonly beforeMs: number; readonly afterMs: number } | undefined;
    if (model.flash !== undefined) {
      const duration = model.flash.duration ?? PROMPT_FLASH_SECONDS;
      const age = model.flash.age + dt;
      const expires = model.flash.speechId === undefined && age >= duration;
      if (expires && model.flash.reply === true) {
        const beforeMs = Math.max(0, (duration - model.flash.age) * 1000);
        const totalMs = Math.max(0, dt * 1000);
        flashExpireSplitMs = { beforeMs, afterMs: Math.max(0, totalMs - beforeMs) };
      }
      next = { ...next, flash: expires ? undefined : { ...model.flash, age } };
    }
    const dtMs = Math.max(0, dt * 1000);
    if (flashExpireSplitMs !== undefined) {
      const { beforeMs, afterMs } = flashExpireSplitMs;
      commands.push(async () => {
        if (beforeMs > 0) await roomScheduler.advance(beforeMs);
        room.setBotDebounceHold(false);
        if (afterMs > 0) await roomScheduler.advance(afterMs);
        return undefined;
      });
    } else if (
      roomScheduler.hasPendingTimers()
      || room.isBotDebounceHeld()
      || (!onlyWhenActive && dtMs > 0)
    ) {
      const releaseHold = next.flash?.reply !== true && room.isBotDebounceHeld();
      commands.push(async () => {
        if (releaseHold) room.setBotDebounceHold(false);
        if (dtMs > 0 || roomScheduler.hasPendingTimers()) await roomScheduler.advance(dtMs);
        return undefined;
      });
    }
    return next;
  }

  const renderBlocks = component('Cosmos', 'workspace', 'Compose the live workspace, drawers and status overlays.',
    (frame, model: Model) => {
      if (editor && model.focus.active === 'jim') return editor.draw(activeContext, model.columns, model.rows, frame);
      if (model.fps !== undefined) renderedFrames += 1;
      const { columns, rows, text, editorLayer, inspection } = model;
      const cursor = inspection && inspection.source === model.basis ? inspection.cursor : model.cursor;
      const layout = drawerLayout(columns, model.settings, model.history, model.project);
      const voice = model.flash?.voice;
      const idleAudio = model.settings.speechEngine || !model.settings.speechEngines ? undefined
        : model.settings.speechEngines.length ? `Speech off · ${workspaceShortcuts.settings.hint}` : `Speech unavailable · ${workspaceShortcuts.settings.hint}`;
      const audio = voice === undefined ? model.settings.speechStatus ?? idleAudio
        : `${voice} · ${model.flash?.caption === undefined ? 'Preparing' : 'Speaking'}`;
      const area = frame.child('Workspace');
      area.describe({ box: [layout.inset, 0, layout.workspace, rows] });
      const workspace = model.view === 'theme-playground'
        ? drawThemePlaygroundBlock(area, activeContext, layout.workspace, rows, model.themeScroll)
        : model.view === 'agent-output'
          ? drawAgentOutputBlock(area, activeContext, layout.workspace, rows, model.agentRun, model.agentOffset,
            model.agentNotice ?? audio, model.agentTurn, model.reactionAge)
          : createWorkspaceSurface(activeContext, layout.workspace, rows);
      const aside = model.aside?.id === model.flash?.speechId ? model.aside : undefined;
      if (model.view === 'workspace') {
        const stage = area.child('Stage');
        paintStarfieldBlock(stage, activeContext, workspace, model.starTime, bunnySeed);
        drawMeshFlybyBlock(stage, activeContext, workspace, model.starTime, flybys, bunnySeed);
        const knot = model.settings.knot;
        const agent = model.agentRun;
        const flash = model.flash;
        const preparing = flash?.speechId !== undefined && flash.caption === undefined;
        const status = {
          turn: model.agentTurn,
          reactionAge: model.reactionAge,
          replying: flash?.reply ? agent?.id : undefined,
          preparing: preparing ? agent?.id : undefined,
          typing: model.typingAgent,
          working: agent?.running && agent.tool !== undefined ? agent.id : undefined,
          speaking: model.speechLevel === undefined ? undefined : aside?.speaker ?? agent?.id,
          level: model.speechLevel === null ? 0.58 + 0.34 * Math.sin(model.starTime * 13) : model.speechLevel ?? 0,
        };
        const knotPose = {
          ...knot, distance: arrivingKnotDistance(knot.distance, model.knotArrivalTime),
        };
        if (agents !== undefined && agents.profiles.length > 0) {
          drawKittenStageBlock(stage, activeContext, workspace, model.starTime, knotPose, model.speechRotation, status, agents.profiles);
        } else {
          drawKnotPairBlock(stage, activeContext, workspace, model.starTime, knotPose, model.speechRotation, status);
        }
        paintButtonsBlock(area, activeContext, workspace, model.project, buttonAgents, layout.inset);
        if (model.editorLayer === undefined && !model.studio.progress && model.focus.active === 'main') {
          launchpad(area, layout.workspace);
        }
      }
      if (model.studio.progress > 0 && model.view === 'workspace') {
        const studioSurface = drawSynthStudioDrawerBlock(area, activeContext, layout.workspace, rows, {
          ...model.studio,
          focused: model.focus.active === 'studio',
          light: model.settings.light,
          elapsed: model.starTime,
          ambientActive: model.settings.ambientMusic ?? false,
          telemetry: ambient?.telemetry?.(),
        }, layout.inset);
        if (studioSurface !== undefined) workspace.blit(studioSurface, 0, 0);
      }
      const chatSize = chatDrawerSize(rows, model.chat.progress);
      if (model.view === 'workspace' && !model.studio.progress) {
        roomLedger(area, activeContext, workspace, model.ledger, model.composerProgress > 0,
          chatSize.visible ? chatSize.top : undefined);
      }
      if (model.flash !== undefined && (model.view === 'workspace' || (model.flash.speechId !== undefined && !model.agentRun?.tool))) {
        const inset = knotPairInset(rows);
        const replyTop = model.view === 'workspace' && model.flash.reply && inset > 0
          ? (chatSize.visible > 0 ? Math.max(0, chatSize.top - 4) : rows - inset) : 0;
        const composerRows = model.composerProgress > 0 ? 3 : 0;
        const flash = model.flash;
        const endRow = Math.max(replyTop, chatSize.visible > 0 ? chatSize.top : rows - (replyTop > 0 ? composerRows + 1 : 0));
        if (aside) {
          drawPromptFlashBlock(area, activeContext, workspace, '[AI] ' + aside.speaker + '\n' + aside.text, 0,
            replyTop, endRow, 0, undefined, agentColor(aside.speaker), true);
        } else if (flash.speechId === undefined || flash.caption === undefined) {
          drawPromptFlashBlock(area, activeContext, workspace, flash.text, flash.age, replyTop, endRow,
            flash.progress ?? (flash.reply ? flash.age / Math.max(1, (flash.duration ?? PROMPT_FLASH_SECONDS) - 1) : undefined),
            flash.duration, flash.reply ? agentColor(model.agentRun?.id) : undefined, flash.reply === true);
        } else {
          const progress = flash.progress ?? flash.age / readingSeconds(flash.caption);
          drawPromptFlashBlock(area, activeContext, workspace, flash.caption, 0, replyTop, endRow, progress, undefined, agentColor(model.agentRun?.id), true);
        }
      }
      if (model.view !== 'theme-playground' && chatSize.visible === 0 && model.composerProgress > 0) {
        renderWorkspace(activeContext, layout.workspace, model.view === 'workspace' ? Math.max(0, rows - 1) : rows, { draft: text }, cursor, workspace,
          model.settings.cursor, model.cursorTime, editorLayer !== undefined && model.focus.active === 'main',
          model.composerProgress, area);
      }
      if (model.fps !== undefined && rows > 0 && layout.workspace > 0) {
        fpsMeter(area, activeContext, workspace, model.fps);
      }

      if (model.view === 'workspace') {
        if (chatSize.visible > 0) {
          const chat = area.child('ChatDrawer');
          chat.describe({ box: [0, chatSize.top, layout.workspace, chatSize.visible] });
          const drawer = createWorkspaceSurface(activeContext, layout.workspace, chatSize.height);
          const composer = createWorkspaceSurface(activeContext, layout.workspace, chatSize.composer);
          renderWorkspace(activeContext, layout.workspace, chatSize.composer, { draft: text }, cursor, composer,
            model.settings.cursor, model.cursorTime, editorLayer !== undefined && model.focus.active === 'main', 1, chat);
          drawer.blit(composer, 0, 0);
          drawer.blit(renderChat(activeContext, model.chat, layout.workspace, chatSize.list, model.focus.active === 'chat', chat, 0, chatSize.composer, layout.inset, chatSize.top),
            0, chatSize.composer);
          workspace.blit(drawer, 0, chatSize.top, 0, 0, layout.workspace, chatSize.visible);
        } else {
          renderChat(activeContext, initialHistoryPanel, 0, 0);
        }
        const activeSpeaker = aside ? aside.speaker : model.typingAgent !== undefined
          ? `${model.typingAgent} typing…`
          : (model.agentRun?.running || model.flash?.speechId !== undefined ? model.agentRun?.id : undefined);
        const activity = model.agentRun?.running ? model.agentRun.toolProgress ?? audio : audio;
        const busy = room.isBusy || model.agentRun?.running === true || model.flash?.speechId !== undefined;
        paintChatControlBlock(area, activeContext, workspace, model.chat.open, activeSpeaker, activity, busy);
      }

      let screen = workspace;
      if (layout.inset > 0 || layout.history.visible > 0) {
        screen = createWorkspaceSurface(activeContext, columns, rows);
        screen.blit(workspace, layout.inset, 0);
        if (layout.project.visible > 0) {
          const drawer = drawProjectBlock(frame, activeContext, model.project, layout.project.full, rows, layout.settings.visible, layout.project.visible);
          screen.blit(drawer, layout.settings.visible, 0, layout.project.full - layout.project.visible, 0, layout.project.visible, rows);
        }
        if (layout.settings.visible > 0) {
          const drawer = drawSettingsBlock(frame, activeContext, model.settings, layout.settings.full, rows, model.focus.active === 'settings', layout.settings.visible);
          screen.blit(drawer, 0, 0, layout.settings.full - layout.settings.visible, 0, layout.settings.visible, rows);
        }
        if (layout.history.visible > 0) {
          const drawer = renderHistory(activeContext, model.history, layout.history.full, rows, model.focus.active === 'history', frame.child('HistoryDrawer'), columns - layout.history.visible, 0);
          screen.blit(drawer, columns - layout.history.visible, 0, 0, 0, layout.history.visible, rows);
        }
      }
      if (rows > 0 && columns > 0) {
        // Keep the top edge on the workspace background as drawers enter and leave.
        if (!model.studio.progress) screen.fill({ char: ' ', bg: activeContext.surface('primary').bg }, 0, 0, columns, 1, { bg: true });
      }
      if (layout.history.visible === 0) renderHistory(activeContext, initialHistoryPanel, 0, 0);
      notifications(frame, activeContext, screen, model.notifications);
      if (model.mic && model.settings.recognizer && columns > 0 && rows > 0) {
        const label = microphoneLabel(model.settings.recognizer, model.mic)
          + (model.mic.phase === 'listening' && model.autoSend && !model.reviewDraft ? ' · Auto-send 500 ms' : '');
        microphone(frame, screen, label);
      } else if (model.editorLayer !== undefined && model.focus.active === 'main' && !model.project.compose && rows && columns) {
        const label = engine.unavailable ? 'Echo unavailable · Read-only · Restart Desk'
          : model.retryPost ? 'Unverified · Enter to retry'
          : model.reviewDraft ? 'Review · Enter to send'
          : model.autoSend ? 'Auto-send 2 s · Ctrl+T manual' : 'Enter to send · Ctrl+T auto';
        sendMode(frame, screen, label);
      }
      return model.focus.active === 'palette' && model.palette !== undefined
        ? debugPalette(frame, activeContext, screen, model.palette) : screen;
    });

  const app: App<Model, Message> = {
    init: () => {
      if (!agents?.subscribeWarmup) warmSpeech(speech?.engines[0]);
      if (ambient?.available) ambient.start();
      const settings: SettingsPanel = {
        ...initialSettings,
        ...(sounds ? { typing: defaultTyping } : {}),
        ...(dictation ? { recognizer: 'Parakeet' } : {}),
        ...(ambient?.available ? { ambientMusic: true } : {}),
        ...(speech === undefined ? {} : {
          speechEngines: speech.engines, speechEngine: speech.engines[0],
          speechSetup: speech.canInstallKokoro,
        }),
        ...(agents?.interject && agents.profiles.length > 1 ? { dynamics: 'Polite' as const } : {}),
        agentNames: agents?.profiles.map(({ id }) => id) ?? [],
        agentConfigError: [agents?.configError, agents?.kittenSyncWarning].filter(Boolean).join(' ') || undefined,
        modelChoices: new Map(agents?.profiles.flatMap((p) => (p.model ? [[p.id, p.model]] : []))),
        agentModels: new Map(agents?.profiles.flatMap(({ id, models }) => (models === undefined ? [] : [[id, models]]))),
      };
      currentSettings = settings;
      return [{
        ledger: [], columns: ctx.runtime.columns, rows: ctx.runtime.rows, text: '', cursor: 0, autoSend: true,
        editorLayer: undefined, settings, agentTurn: -1, agentOffset: 0, view: 'workspace', palette: undefined,
        themeScroll: 0, starTime: 0, speechRotation: [0, 0], spinImpulse: [0, 0], knotArrivalTime: 0,
        project: initialProject, history: initialHistoryPanel, chat: initialHistoryPanel, studio: initialSynthStudio,
        focus: initialViewFocus, cursorTime: 0, composerProgress: 0,
        notifications: createNotificationState(), notificationTime: 0,
      }, [
        (emit) => {
          roomEmit = emit;
          const unsubscribe = agents?.subscribeWarmup?.(fact => emit({ type: 'floor.ledger', lines: describeRoom(fact) }));
          if (roomAgents.length) noteRoom({ kind: 'roster', ids: roomAgents.map(p => p.id) });
          const draftSub = engine.subscribeToDraft((event) => {
            latestDraft = event;
            emit(event);
          });
          return {
            dispose() {
              unsubscribe?.();
              roomEmit = undefined;
              draftSub.dispose();
            },
          };
        },
        (emit) => readPaste?.((text) => emit({ type: 'terminal.paste', text })),
        (emit) => ambient?.onEnded?.((error) => emit({ type: 'studio.ambient_ended', error })),
        () => ({
          dispose: () => {
            editor?.dispose();
            dictation?.cancel();
            room.stop();
            resetBurstState();
            activeToolAgent?.dispose();
            speechLifetime.abort();
            ambient?.stop();
          },
        }),
      ]];
    },
    update: (msg, model) => {
      currentSettings = model.settings;
      // A burst of input can precede delivery of queued draft.changed events.
      // Read the engine's accepted text and basis together, even in that gap.
      if (latestDraft && (model.text !== latestDraft.text || model.basis !== latestDraft.basis)) {
        model = {
          ...model,
          text: latestDraft.text,
          basis: latestDraft.basis,
          cursor: Math.min(model.cursor, latestDraft.text.length),
        };
      }
      if (model.pendingSend && (isKeyMsg(msg) || (isMouseMsg(msg) && msg.action === 'press') || msg.type === 'terminal.paste'
        || msg.type === 'cosmos.suspend')) model = { ...model, pendingSend: undefined };
      const toggleMic = isKeyMsg(msg) && msg.ctrl && !msg.alt && !msg.shift && msg.key === 'd';
      if (msg.type === 'dictation') {
        if (!model.mic || msg.id !== recordingId) return [model, []];
        const event = msg.event;
        if ('phase' in event) {
          if (model.mic.phase === 'transcribing') return [model, []];
          return [{ ...model, mic: event }, []];
        }
        model = { ...model, mic: undefined };
        if (model.settings.ambientMusic) ambient?.setParams({ masterGain: model.studio.mix?.masterGain ?? 0.78 });
        const raw = 'text' in event ? sanitizePlainTerminalText(event.text).trim() : '';
        const words = model.cursor === 0 && !model.project.compose ? resolveSpokenAddress(raw, agents?.profiles ?? []) : raw;
        if (!words) return [{ ...model, notifications: pushNotification(model.notifications, {
          title: 'Dictation', message: 'error' in event ? event.error : 'No speech recognized.',
          variant: 'TOAST', tone: 'ERROR', durationMs: 6000, placement: 'UPPER_RIGHT',
        }, model.notificationTime) }, []];
        const insertion = insertSpeech(model.text, model.cursor, words);
        const text = model.text.slice(0, model.cursor) + insertion + model.text.slice(model.cursor);
        if ('text' in event && event.paused && conversational(model, text)) {
          // A paused final has no preceding keystroke. Confirm the full edit first
          // so a lost submit receipt leaves the spoken words available for review.
          const confirmed = confirmEdit(model, text);
          if (confirmed) {
            return sendOnPause({ ...model, text, basis: confirmed.basis, cursor: model.cursor + insertion.length }, text);
          }
          return [{ ...model, reviewDraft: true, notifications: pushNotification(model.notifications, {
            title: 'Dictation not sent', message: 'Desk could not confirm the draft edit.',
            variant: 'TOAST', tone: 'ERROR', durationMs: 6000, placement: 'UPPER_RIGHT',
          }, model.notificationTime) }, []];
        }
        msg = { type: 'terminal.paste', text: insertion };
      } else if (model.mic) {
        if (msg.type === 'cosmos.suspend' || (isKeyMsg(msg) && (msg.key === 'escape'
          || (msg.ctrl && (msg.key === 'x' || msg.key === 'c'))))) {
          recordingId++;
          dictation?.cancel();
          if (model.settings.ambientMusic) ambient?.setParams({ masterGain: model.studio.mix?.masterGain ?? 0.78 });
          model = { ...model, mic: undefined };
          if (isKeyMsg(msg)) return msg.ctrl && msg.key === 'x' ? stopActiveWork(model) : [model, []];
        } else if (toggleMic && model.mic.phase === 'listening') {
          dictation?.finish();
          return [{ ...model, mic: { phase: 'transcribing' } }, []];
        } else if (isKeyMsg(msg) || isMouseMsg(msg) || msg.type === 'terminal.paste') return [model, []];
      } else if (toggleMic && !engine.unavailable && dictation && model.settings.recognizer && model.view === 'workspace'
        && !model.project.saving && !model.project.compose && !model.project.open
        && (model.focus.active === 'main' || model.focus.active === 'chat')) {
        const id = ++recordingId;
        interruptSpeech();
        if (model.settings.ambientMusic) ambient?.setParams({ masterGain: 0 });
        dictation.start(model.settings.recognizer, event => roomEmit?.({ type: 'dictation', id, event }),
          model.autoSend && !model.reviewDraft, agents?.profiles.map(p => p.id));
        return [{ ...openEditor(model), mic: { phase: 'loading' }, flash: undefined, speechLevel: undefined }, []];
      }
      if (msg.type === 'cosmos.suspend') {
        audioSuspended = true;
        interruptSpeech();
        ambient?.stop();
        const studio = model.studio.customTrackPlaying ? clearCustomTrack(model.studio) : model.studio;
        const flash = model.flash?.speechId === undefined
          ? model.flash
          : {
              text: model.flash.text,
              ...(model.flash.reply ? { reply: true as const } : {}),
              age: 0,
              duration: PROMPT_FLASH_SECONDS,
            };
        return [{ ...model, studio, flash, speechLevel: undefined }, []];
      }
      if (msg.type === 'cosmos.resume') {
        audioSuspended = false;
        if (model.settings.ambientMusic) {
          ambient?.start();
          if (model.studio.mix !== undefined) ambient?.setParams(model.studio.mix);
        }
        return [model, []];
      }
      if (msg.type === 'cosmos.background_tick') {
        const commands: Cmd<Message>[] = [];
        const next = advanceRoomClock(model, msg.dt, commands, true);
        return [next, commands];
      }
      if (msg.type === 'jim.changed') return [{ ...model }, []];
      if (isKeyMsg(msg) && msg.ctrl && !msg.shift && !msg.alt && msg.key === 'c') return [model, [quit()]];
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
        const pending = model.pendingSend;
        if (pending) {
          const remainingMs = pending.remainingMs - msg.dt * 1000;
          const valid = model.text === pending.text && conversational(model, model.text);
          if (valid && remainingMs <= 0) return sendOnPause(model, model.text);
          model = { ...model, pendingSend: valid ? { ...pending, remainingMs } : undefined };
        }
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
        let next = history === model.history && chat === model.chat && settings === model.settings && studio === model.studio
          ? model
          : { ...model, chat, history, settings, studio };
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
        next = advanceRoomClock(next, msg.dt, commands, false);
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
          speechRotation: [
            left + leftImpulse * impulseStep + (agySpeaking ? 0 : boost),
            right + rightImpulse * impulseStep + (agySpeaking ? boost : 0),
          ],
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
      if (msg.type === 'floor.ledger') {
        return [{ ...model, ledger: [...model.ledger, ...msg.lines].slice(-48) }, []];
      }
      if (msg.type === 'speech.aside') {
        if (model.flash?.speechId !== msg.id) return [model, []];
        return [{ ...model, aside: msg.line ? { id: msg.id, ...msg.line } : undefined }, []];
      }
      if (msg.type === 'speech.caption' || msg.type === 'speech.level' || msg.type === 'speech.done') {
        const flash = model.flash;
        if (flash === undefined || flash.speechId !== msg.id) return [model, []];
        if (msg.type === 'speech.caption') {
          if (flash.caption === undefined && activeVoice?.id === msg.id) {
            noteRoom({ kind: 'voice', id: activeVoice.speaker }, activeVoice.turn);
          }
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
        if (activeVoice?.id === msg.id) {
          noteRoom({ kind: msg.error ? 'voiceError' : 'voiced', id: activeVoice.speaker }, activeVoice.turn);
          activeVoice = undefined;
        }
        const text = flash.text;
        return [{
          ...model, speechLevel: undefined,
          flash: {
            text,
            reply: true,
            age: 0,
            duration: msg.error === undefined ? PROMPT_FLASH_SECONDS : readingSeconds(text),
            ...(msg.error === undefined ? { progress: 1 } : {}),
          },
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
          return [{
            ...model,
            editorLayer: undefined,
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
      if (msg.type === 'floor.typing') {
        if (msg.epoch !== room.epoch) return [model, []];
        const typingAgent = msg.typing ? msg.id : (model.typingAgent === msg.id ? undefined : model.typingAgent);
        return [typingAgent === model.typingAgent ? model : { ...model, typingAgent }, []];
      }
      if (msg.type === 'floor.bid.failures') {
        if (msg.epoch !== room.epoch) return [model, []];
        let notifications = model.notifications;
        const streams = new Map(model.project.streams);
        for (const failure of msg.failures) {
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
        const updatedModel = { ...model, notifications, project: { ...model.project, streams } };
        const lastFailure = msg.failures.at(-1);
        if (lastFailure !== undefined && room.consecutiveBotTurns === 0 && msg.failures.length >= roomAgents.length) {
          const view = !updatedModel.project.open && updatedModel.view === 'workspace' ? 'agent-output' : updatedModel.view;
          return [{
            ...updatedModel,
            view,
            reactionAge: 0,
            agentRun: { id: lastFailure.id, output: '', running: false, error: lastFailure.error },
          }, []];
        }
        return [updatedModel, []];
      }
      if (msg.type === 'floor.agent.started') {
        if (msg.epoch !== room.epoch) return [model, []];
        rawReply = '';
        narration = undefined;
        if (model.settings.speechStatus?.includes('playback failed')) {
          model = { ...model, settings: { ...model.settings, speechStatus: undefined } };
        }
        if (model.flash?.speechId !== undefined) {
          interruptSpeech();
        }
        return [{
          ...model,
          view: 'workspace',
          flash: undefined,
          speechLevel: undefined,
          agentOffset: 0,
          agentNotice: undefined,
          agentTurn: model.agentTurn + 1,
          reactionAge: undefined,
          agentRun: { id: msg.id, output: '', running: true },
        }, []];
      }
      if (msg.type === 'floor.agent.output') {
        if (msg.epoch !== room.epoch) return [model, []];
        const run = model.agentRun;
        if (!run?.running || run.id !== msg.id) return [model, []];
        if (!model.mic && !msg.event.replace && !msg.event.toolProgress && model.settings.typing) {
          sounds?.reply(run.id, msg.event.text, model.settings.typing, model.studio.mix?.rootMidi);
        }
        let flash = model.flash;
        if (msg.event.replace || msg.event.toolProgress) {
          rawReply = '';
          if (narration) interruptSpeech();
          narration = undefined;
          flash = undefined;
        } else {
          const delta = msg.event.replyDelta ?? msg.event.text;
          rawReply += delta.slice(0, AGENT_OUTPUT_LIMIT - rawReply.length);
          const preview = previewReply(rawReply);
          if (preview) {
            narration ??= startNarration(model, run.id);
            const display = run.id === 'grok'
              ? signReply(run.id, preview).replace(/\nGrok out\.$/u, '') : preview;
            const clean = sanitizePlainTerminalText(display, { preserveNewlines: true });
            narration?.append(clean);
            flash = {
              text: '[AI] ' + run.id + '\n' + clean,
              reply: true, age: 0, duration: readingSeconds(display),
              ...(narration && !narration.signal.aborted && model.settings.speechEngine ? {
                speechId: narration.id, voice: model.settings.speechEngine,
                progress: model.flash?.progress,
                ...(model.flash?.caption ? { caption: model.flash.caption } : {}),
              } : {}),
            };
          }
        }
        const output = (msg.event.replace ? msg.event.text : run.output + msg.event.text).slice(-AGENT_OUTPUT_LIMIT);
        const streams = new Map(model.project.streams);
        const prior = streams.get(run.id) ?? '';
        streams.set(run.id, (prior + (msg.event.replace ? '\n' : '') + (msg.event.live ?? msg.event.text)).slice(-AGENT_OUTPUT_LIMIT));
        const project = { ...model.project, streams };
        return [
          { ...model, flash, project, agentRun: { ...run, output, toolProgress: msg.event.toolProgress ? msg.event.text : undefined } },
          project.open && msg.event.toolProgress ? [refreshProject()] : [],
        ];
      }
      if (msg.type === 'floor.agent.ended') {
        if (msg.epoch !== room.epoch) return [model, []];
        if (msg.event.declined || msg.event.error !== undefined || !msg.event.response?.trim()) {
          if (narration) {
            interruptSpeech();
            narration = undefined;
          }
          model = { ...model, flash: undefined, speechLevel: undefined };
        }
        if (msg.event.declined) {
          room.setBotDebounceHold(false);
          return [{
            ...model,
            typingAgent: undefined,
            agentRun: model.agentRun?.id === msg.id ? { ...model.agentRun, running: false } : model.agentRun,
          }, []];
        }
        const [presented, commands] = presentReply({ ...model, typingAgent: undefined }, msg.id, msg.event, false);
        if (presented.chat.open) refreshChat(commands);
        room.setBotDebounceHold(msg.event.error === undefined && presented.flash?.reply === true);
        return [presented, commands];
      }
      if (msg.type === 'agent.output' || msg.type === 'agent.ended') {
        const run = model.agentRun;
        if (!run?.running || run.tool === undefined) return [model, []];
        if (msg.type === 'agent.output') {
          const output = (msg.replace ? msg.text : run.output + msg.text).slice(-AGENT_OUTPUT_LIMIT);
          const streams = new Map(model.project.streams);
          const prior = streams.get(run.id) ?? '';
          streams.set(run.id, (prior + (msg.replace ? '\n' : '') + (msg.live ?? msg.text)).slice(-AGENT_OUTPUT_LIMIT));
          const project = { ...model.project, streams };
          return [
            { ...model, project, agentRun: { ...run, output, toolProgress: msg.toolProgress ? msg.text : undefined } },
            project.open && msg.toolProgress ? [refreshProject()] : [],
          ];
        }
        activeToolAgent = undefined;
        return presentReply(model, run.id, msg, run.tool === 'agent');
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
        if (engine.unavailable || model.project.saving || msg.text === '' || (model.focus.active !== 'main' && model.focus.active !== 'chat')
          || model.view === 'theme-playground') return [model, []];
        const text = model.text.slice(0, model.cursor) + msg.text + model.text.slice(model.cursor);
        const confirmed = confirmEdit(model, text);
        if (!confirmed) return unconfirmedEdit(model);
        return [{ ...openEditor(model), text: confirmed.text, basis: confirmed.basis,
          cursor: model.cursor + msg.text.length, reviewDraft: true, retryPost: undefined }, []];
      }
      if (msg.type === 'draft.changed') {
        return [model, []];
      }
      if (msg.type === 'post.refused') {
        const { text } = msg.retry;
        const notifications = pushNotification(model.notifications, {
          title: 'Could not save or verify message',
          message: text,
          variant: 'TOAST', tone: 'ERROR', durationMs: 6000, placement: 'UPPER_RIGHT',
        }, model.notificationTime);
        const failure: LedgerLine = { text: 'Could not save or verify: ' + text, tone: 'error' };
        const next = { ...model, notifications, ledger: [...model.ledger, failure].slice(-48) };
        if (engine.unavailable || model.text || model.mic || model.view !== 'workspace' || model.basis !== msg.basis
          || model.project.compose || model.project.saving || model.project.open) return [next, []];
        return [{ ...openEditor(next), cursor: text.length, reviewDraft: true, retryPost: msg.retry }, [() => {
          engine.dispatch({ type: 'draft.replace', text, basis: model.basis });
          return undefined;
        }]];
      }
      if (msg.type === 'prompt.submitted') {
        const commands: Cmd<Message>[] = [];
        if (model.chat.open) refreshChat(commands);
        if (model.flash?.speechId !== undefined) return [model, commands];
        return [{ ...model, flash: { text: msg.text, age: 0 } }, commands];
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
          const button = avatarButtons(layout.workspace, model.rows, buttonAgents).find((b) =>
            b.top === msg.row && col >= b.left && col < b.left + b.label.length);
          if (button) return toggleProject(model, button.agent);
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
          if (msg.row === 2 && col < 15) return [{
            ...model,
            project: { ...panel, tab: col < 8 ? 'live' : 'files', offset: 0 },
          }, [refreshProject()]];
          if (row?.selection !== undefined) return change({ tab: 'source', selection: row.selection, offset: 0 });
          if (msg.row === 2 || row?.line) {
            const action = row?.line ? 'comment' : col >= 16 && col < 22 ? 'fork'
              : col >= 23 && col < 29 && file?.owner === 'human:local' ? 'edit' : undefined;
            if (!file || panel.tab !== 'source' || !action) return change({ open: false });
            if (engine.unavailable) return change({ notice: 'Echo unavailable · Read-only' });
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
      if (msg.key === workspaceShortcuts.files.key && !msg.ctrl && !msg.alt && active !== 'palette') {
        if (!agents?.project || !openJim || model.project.saving) {
          return [{ ...model, flash: { text: 'Project editor unavailable', age: 0, duration: 4 } }, []];
        }
        beforeJim = active;
        editor = new ProjectEditor(agents.project, openJim);
        return [{ ...model, focus: focusView(model.focus, 'jim') }, [editor.load()]];
      }
      if (msg.key === 'f7') return toggleProject(model, model.agentRun?.id ?? agents?.defaultAgent ?? agents?.profiles[0]?.id ?? 'codex');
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

      if (!msg.ctrl && !msg.alt && !msg.shift && msg.key === workspaceShortcuts.settings.key) {
        const open = active !== 'settings' || !model.settings.open;
        const focus = open ? focusView(model.focus, 'settings') : dismissView(model.focus, 'settings');
        return [{ ...model, settings: { ...model.settings, open }, focus }, []];
      }
      if (!msg.ctrl && !msg.alt && !msg.shift && msg.key === workspaceShortcuts.studio.key) {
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
            focus: focusView(underlying, 'studio'),
            studio: { ...model.studio, spec: { ...model.studio.spec, visible: true } },
          }, []];
        }
        return [{ ...model, palette, view, focus: focusView(underlying, 'main'), themeScroll: 0 }, []];
      }

      if (active === 'chat') {
        if (!msg.ctrl && !msg.alt && msg.key === workspaceShortcuts.compose.key) return [openEditor(model), []];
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
        if (msg.key === workspaceShortcuts.compose.key) return [openEditor(model), []];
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
      if (msg.ctrl && !msg.alt && msg.key === 't' && model.focus.active === 'main' && !model.project.compose) {
        return [{ ...model, autoSend: !model.autoSend }, []];
      }
      const action = input.dispatch(msg);
      if (action === 'open-editor') return [openEditor(model), []];
      if (action === 'close-editor' && model.editorLayer !== undefined) {
        input.remove(model.editorLayer);
        if (model.project.compose) return [{
          ...model,
          editorLayer: undefined,
          project: { ...model.project, compose: undefined, notice: undefined },
        }, [() => {
          engine.dispatch({ type: 'draft.replace', text: '', basis: model.basis });
          return undefined;
        }]];
        return [{ ...model, editorLayer: undefined, focus: model.chat.open ? focusView(model.focus, 'chat') : model.focus }, []];
      }
      if (typeof action !== 'object') return [model, []];
      if (engine.unavailable) {
        const { key } = action;
        if (action.ctrl || action.alt || (key !== 'left' && key !== 'right' && key !== 'home' && key !== 'end')) return [model, []];
        try {
          const inspection = model.basis && engine.inspect?.({
            type: 'draft.inspect', source: model.basis, key,
            from: model.inspection?.cursor ?? model.cursor, previous: model.inspection?.commitId,
          });
          if (inspection) return [{ ...model, inspection }, []];
        } catch {
          // Keep the last verified view. The editor cannot stand in for it.
        }
        return [{ ...model, notifications: pushNotification(model.notifications, {
          title: 'Inspection unavailable', message: 'Desk could not verify this position.',
          variant: 'TOAST', tone: 'ERROR', durationMs: 6000, placement: 'UPPER_RIGHT',
        }, model.notificationTime) }, []];
      }

      if (action.key === 'enter' && !action.ctrl && !action.alt && !action.shift) {
        if (model.text.trim() === '') {
          if (model.project.compose || model.editorLayer === undefined) return [model, []];
          input.remove(model.editorLayer);
          return [{ ...model, editorLayer: undefined, focus: model.chat.open ? focusView(model.focus, 'chat') : model.focus }, []];
        }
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
        if (model.settings.typing) sounds?.key('enter', false, model.settings.typing, model.studio.mix?.rootMidi);
        return submitPrompt(model, model.text, true);
      }

      const editingKey = action.ctrl && !action.alt && action.key === 'o'
        ? { ...action, key: 'enter', ctrl: false, shift: true } : action;
      const edited = editDraft(splitDraft(model.text, model.cursor), editingKey);
      const before = edited.before.join('');
      const text = before + edited.after.join('');
      const next = { ...model, cursor: before.length, cursorTime: 0 };
      if (text === model.text) return [next, []];
      if (model.settings.typing && action.key !== 'enter' && !action.ctrl) {
        sounds?.key(action.key, action.shift, model.settings.typing, model.studio.mix?.rootMidi);
      }
      const reviewDraft = text !== '' && (model.reviewDraft === true || text.includes('\n'));
      const pendingSend = !reviewDraft && conversational(model, text) ? { text, remainingMs: 2000 } : undefined;
      const confirmed = confirmEdit(model, text);
      if (!confirmed) return unconfirmedEdit(model);
      return [{ ...next, text: confirmed.text, basis: confirmed.basis, pendingSend, reviewDraft, retryPost: undefined }, []];
    },
    view: model => renderBlocks(terminal, model),
  };

  // Keep modal bindings above text entry only while the corresponding view owns focus.
  let layer: number | undefined;
  return {
    ...app,
    renderBlocks,
    update(msg, model) {
      inUpdate = true;
      let updated: Model;
      let commands: Cmd<Message>[];
      try {
        [updated, commands] = app.update(msg, model);
      } finally {
        inUpdate = false;
      }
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
  agents?: Agents, flybys: readonly BrailleMesh[] = [], speech?: Speech, bunnySeed = 0, readChat: () => Promise<RecordSnapshot> = async () => ({ status: 'missing' }), readPaste?: ReadPaste, ambient?: AmbientPort, openJim?: OpenEditor, typingPort?: TypingPort, dictation?: Dictation,
): App<Model, Message> {
  return createCosmosRuntime(ctx, engine, readHistory, agents, flybys, speech, bunnySeed, readChat, readPaste, ambient, openJim, typingPort, dictation);
}
