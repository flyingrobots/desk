import { openJim } from './node-jim.js';
import { openTyping } from './node-typing.js';
import { openDictation } from './node-dictation.js';
import { randomInt } from 'node:crypto';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { createEventBus, run } from '@flyingrobots/bijou-tui';
import { createDeskApplication } from './desk-application.js';
import { readParleyHistory } from './parley-history.js';
import { openFlybyMeshes } from './node-flybys.js';
import { warmRoom } from './node-warmup.js';
import { openSpeech } from './node-speech.js';
import { openAmbient } from './node-ambient.js';
import { createChatHistoryReader } from './node-chat.js';
import { openAgents } from './node-agents.js';
import { openDraftEngine } from './open-draft-engine.js';
import { createDeskInputNormalizer, createDeskPasteReader } from './ui/terminal-keys.js';
import type { TickArtifactSink } from './echo-draft-engine.js';
import type { AmbientPort } from './node-ambient.js';
import type { BootPort, DeskSession } from './ports/boot-port.js';

const RESET_MOUSE_TRACKING = '\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l';
const ENABLE_SGR_BUTTON_TRACKING = '\x1b[?1006h\x1b[?1002h';

export async function runDeskLifecycle(
  runApp: (ports: BootPort) => Promise<void>,
  boot: (signal: AbortSignal) => Promise<DeskSession>,
  cleanup: () => void,
): Promise<void> {
  const bootAbort = new AbortController();
  let pendingBoot: Promise<DeskSession> | undefined;
  try {
    await runApp({
      boot: () => {
        pendingBoot = boot(bootAbort.signal);
        return pendingBoot;
      },
    });
  } finally {
    bootAbort.abort();
    await pendingBoot?.catch(() => undefined);
    cleanup();
  }
}

export async function runDesk(emitTick: TickArtifactSink): Promise<void> {
  const base = initDefaultContext();
  const pasteBus = createEventBus<{ type: 'terminal.paste'; text: string }>();
  const ctx = {
    ...base,
    io: {
      ...base.io,
      rawInput: (handler: (key: string) => void) => {
        // Bijou opens the terminal before starting input. Select one tracking mode
        // in the order that forwards native mouse events in Rex.
        base.io.write(RESET_MOUSE_TRACKING + ENABLE_SGR_BUTTON_TRACKING + '\x1b[?2004h');
        const normalize = createDeskInputNormalizer();
        const reader = createDeskPasteReader((raw) => {
          const input = normalize(raw);
          if (input !== '') handler(input);
        }, (text) => pasteBus.emit({ type: 'terminal.paste', text }));
        const input = base.io.rawInput(reader.write);
        return { dispose() { reader.dispose(); input.dispose(); } };
      },
    },
  };
  const interactive = base.mode === 'interactive';
  if (interactive) base.io.write('\x1b[>1u\x1b[>4;1m');
  try {
    await runDeskSession(emitTick, (ports) =>
      run(createDeskApplication(ctx, ports), { ctx, mouse: true, mouseMode: 'drag' }),
      interactive, receive => pasteBus.on(event => { if (event.type === 'terminal.paste') receive(event.text); }));
  } finally {
    pasteBus.dispose();
    if (interactive) base.io.write('\x1b[?2004l\x1b[<1u\x1b[>4;0m');
  }
}

/** Shared interactive session. The presenter owns input and display only. */
export async function runDeskSession(
  emitTick: TickArtifactSink,
  runApp: (ports: BootPort) => Promise<void>,
  interactive: boolean,
  readPaste?: DeskSession['readPaste'],
): Promise<void> {
  let engine: ReturnType<typeof openDraftEngine> | undefined;
  let ambient: AmbientPort | undefined;
  let typing: Awaited<ReturnType<typeof openTyping>>;
  const dictation = interactive && process.platform === 'darwin' ? openDictation() : undefined;
  await runDeskLifecycle(
    runApp,
    async (signal) => {
      engine = openDraftEngine(emitTick);
      const [configured, speech, openedAmbient] = await Promise.all([
        openAgents(undefined, emitTick, { signal }), openSpeech(), openAmbient(),
      ]);
      ambient = openedAmbient;
      // Start on the title screen. Neither first paint nor entry waits for inference.
      const agents = interactive ? warmRoom(configured, speech, signal) : configured;
      const flybys = signal.aborted
        ? []
        : await openFlybyMeshes(agents.profiles.flatMap(p => p.mesh ? [p.mesh] : []));
      if (interactive && !signal.aborted) typing = await openTyping();
      if (signal.aborted) typing?.stop();
      return {
        ...(typing ? { typing } : {}),
        ...(dictation ? { dictation } : {}),
        engine,
        readHistory: readParleyHistory,
        agents,
        flybys,
        speech,
        bunnySeed: randomInt(2 ** 32),
        readChat: createChatHistoryReader(),
        ...(readPaste ? { readPaste } : {}),
        ambient,
        openJim,
      };
    },
    () => {
      typing?.stop();
      dictation?.cancel();
      ambient?.stop();
      engine?.dispose();
    },
  );
}
