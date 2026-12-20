import type { BijouContext } from '@flyingrobots/bijou';
import {
  isKeyMsg, isPulseMsg, isResizeMsg, quit,
  type App, type Cmd,
} from '@flyingrobots/bijou-tui';
import type { RecordSnapshot } from './blocks/record-list.js';
import { createDeskApp } from './desk-app.js';
import type { DeskEngine } from './desk-engine.js';
import type { Agents } from './agents.js';
import type { AmbientPort } from './node-ambient.js';
import type { ReadHistory } from './parley-history.js';
import type { Speech } from './speech.js';
import type { OpenEditor } from './ui/project-editor.js';
import type { ReadPaste } from './ui/terminal-keys.js';
import type { BrailleMesh } from './ui/torus-knot.js';
import { drawTitleScreen, TITLE_FRAME_SECONDS } from './ui/title-screen.js';

export interface DeskLaunchSession {
  readonly engine: DeskEngine;
  readonly readHistory?: ReadHistory;
  readonly agents?: Agents;
  readonly flybys?: readonly BrailleMesh[];
  readonly speech?: Speech;
  readonly bunnySeed?: number;
  readonly readChat?: () => Promise<RecordSnapshot>;
  readonly readPaste?: ReadPaste;
  readonly ambient?: AmbientPort;
  readonly openJim?: OpenEditor;
}

type CosmosApp = ReturnType<typeof createDeskApp>;
type CosmosModel = ReturnType<CosmosApp['init']>[0];
type CosmosMessage = Parameters<CosmosApp['update']>[0];

type BootReady = { readonly type: 'boot.ready'; readonly session: DeskLaunchSession };
type BootFailed = { readonly type: 'boot.failed'; readonly error: string };
type LaunchMessage = BootReady | BootFailed | CosmosMessage;

interface BootScreen {
  readonly screen: 'boot';
  readonly columns: number;
  readonly rows: number;
  readonly elapsed: number;
  readonly error?: string | undefined;
}

interface TitleScreen {
  readonly screen: 'title';
  readonly columns: number;
  readonly rows: number;
  readonly elapsed: number;
  readonly session: DeskLaunchSession;
}

interface CosmosScreen {
  readonly screen: 'cosmos';
  readonly columns: number;
  readonly rows: number;
  readonly cosmos: CosmosModel;
}

export type DeskLaunchModel = BootScreen | TitleScreen | CosmosScreen;

function isBootReady(msg: LaunchMessage): msg is BootReady {
  return typeof msg === 'object' && msg !== null && 'type' in msg && msg.type === 'boot.ready';
}

function isBootFailed(msg: LaunchMessage): msg is BootFailed {
  return typeof msg === 'object' && msg !== null && 'type' in msg && msg.type === 'boot.failed';
}

function bootError(error: unknown): string {
  return error instanceof Error ? error.message : 'Desk could not boot.';
}

function startCosmos(
  ctx: BijouContext,
  session: DeskLaunchSession,
  columns: number,
  rows: number,
): { app: CosmosApp; model: CosmosModel; commands: Cmd<CosmosMessage>[] } {
  const app = createDeskApp(
    ctx,
    session.engine,
    session.readHistory,
    session.agents,
    session.flybys ?? [],
    session.speech,
    session.bunnySeed ?? 0,
    session.readChat,
    session.readPaste,
    session.ambient,
    session.openJim,
  );
  const [started, commands] = app.init();
  if (started.columns === columns && started.rows === rows) {
    return { app, model: started, commands };
  }
  const [resized, resizeCommands] = app.update({ type: 'resize', columns, rows }, started);
  return { app, model: resized, commands: [...commands, ...resizeCommands] };
}

export function createDeskLaunch(
  ctx: BijouContext,
  boot: () => Promise<DeskLaunchSession>,
): App<DeskLaunchModel, LaunchMessage> {
  let cosmosApp: CosmosApp | undefined;
  let pendingTitleTime = 0;

  return {
    init: () => [{
      screen: 'boot',
      columns: ctx.runtime.columns,
      rows: ctx.runtime.rows,
      elapsed: 0,
    }, [async () => {
      try {
        return { type: 'boot.ready', session: await boot() };
      } catch (error) {
        return { type: 'boot.failed', error: bootError(error) };
      }
    }]],
    update: (msg, model) => {
      if (isKeyMsg(msg) && msg.ctrl && msg.key === 'c') return [model, [quit()]];
      if (model.screen === 'cosmos') {
        if (cosmosApp === undefined) return [model, []];
        if (isBootReady(msg) || isBootFailed(msg)) return [model, []];
        const [cosmos, commands] = cosmosApp.update(msg, model.cosmos);
        return [{
          ...model,
          columns: cosmos.columns,
          rows: cosmos.rows,
          cosmos,
        }, commands];
      }
      if (isBootReady(msg) && model.screen === 'boot') {
        pendingTitleTime = 0;
        return [{
          screen: 'title',
          columns: model.columns,
          rows: model.rows,
          elapsed: model.elapsed,
          session: msg.session,
        }, []];
      }
      if (isBootFailed(msg) && model.screen === 'boot') {
        return [{ ...model, error: msg.error }, []];
      }
      if (isResizeMsg(msg)) {
        return [{ ...model, columns: msg.columns, rows: msg.rows }, []];
      }
      if (isPulseMsg(msg)) {
        pendingTitleTime += Math.min(msg.dt, 0.12);
        if (pendingTitleTime < TITLE_FRAME_SECONDS) return [model, []];
        const elapsed = model.elapsed + pendingTitleTime;
        pendingTitleTime = 0;
        return [{ ...model, elapsed }, []];
      }
      if (isKeyMsg(msg) && model.screen === 'title' && msg.key === 'enter' && !msg.ctrl && !msg.alt && !msg.shift) {
        const started = startCosmos(ctx, model.session, model.columns, model.rows);
        cosmosApp = started.app;
        return [{
          screen: 'cosmos',
          columns: started.model.columns,
          rows: started.model.rows,
          cosmos: started.model,
        }, started.commands];
      }
      return [model, []];
    },
    view: (model) => {
      if (model.screen === 'cosmos') {
        return cosmosApp === undefined
          ? drawTitleScreen(ctx, model.columns, model.rows, { phase: 'title', elapsed: 0 })
          : cosmosApp.view(model.cosmos);
      }
      return drawTitleScreen(ctx, model.columns, model.rows, {
        phase: model.screen,
        elapsed: model.elapsed,
        ...(model.screen === 'boot' && model.error !== undefined ? { error: model.error } : {}),
      });
    },
  };
}
