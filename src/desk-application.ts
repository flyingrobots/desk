import type { BijouContext, LayoutNode, Surface } from '@flyingrobots/bijou';
import {
  activeRuntimeView, createRuntimeRetainedLayouts, createRuntimeViewStack,
  isKeyMsg, isMouseMsg, isPulseMsg, isResizeMsg, popRuntimeView, pushRuntimeView, quit,
  replaceTopRuntimeView, routeRuntimeInput,
  type App, type Cmd, type CommandPaletteState, type KeyMsg, type RuntimeViewStack,
} from '@flyingrobots/bijou-tui';
import { createCosmosRuntime } from './desk-app.js';
import { initialBootStack, placeScreen } from './domain/desk-state-stack.js';
import type { DeskStateStack } from './generated/desk-application.js';
import type { BootPort, DeskSession } from './ports/boot-port.js';
import type { RoomBinding, RoomEntry } from './room-ledger.js';
import {
  bootView, commandsView, cosmosView, quitConfirmView, returnConfirmView, titleView,
  type DeskViewAction, type DeskViewModel,
} from './adapters/desk-views.js';
import { openDeskCommands, updateDeskCommands } from './ui/desk-commands.js';
import { overlays } from './blocks/shell.js';
import { capture, component, terminal, type Bindings, type ViewNode } from './blocks/view.js';
import { settingsContext } from './ui/settings.js';
import { drawTitleScreenBlock, TITLE_FRAME_SECONDS } from './ui/title-screen.js';

type CosmosRuntime = ReturnType<typeof createCosmosRuntime>;
type CosmosModel = ReturnType<CosmosRuntime['init']>[0];
type CosmosMessage = Parameters<CosmosRuntime['update']>[0];
type DeskViews = RuntimeViewStack<DeskViewModel>;

type BootReady = { readonly type: 'boot.ready'; readonly session: DeskSession };
type BootFailed = { readonly type: 'boot.failed'; readonly error: string };
type DeskMessage = BootReady | BootFailed | CosmosMessage;

interface OverlayState {
  readonly commands?: CommandPaletteState | undefined;
  readonly quitConfirm?: boolean | undefined;
  readonly returnTitleConfirm?: boolean | undefined;
}

function cosmosEscapeClosesWorkspace(model: CosmosScreenModel): boolean {
  const active = model.focus.active;
  if (active === 'jim') return true;
  if (active === 'settings' && model.settings.open) return true;
  if (active === 'palette' && model.palette !== undefined) return true;
  if (active === 'chat' && model.chat.open) return true;
  if (active === 'history' && model.history.open) return true;
  if (active === 'studio' && model.studio.spec.visible) return true;
  if (model.view === 'theme-playground') return true;
  if (model.view === 'agent-output' && model.editorLayer === undefined) return true;
  if (model.editorLayer !== undefined) return true;
  if (active === 'main' && model.project.open) return true;
  return false;
}

interface PreludeModel extends OverlayState {
  readonly screen: 'boot' | 'title';
  readonly stack: DeskStateStack;
  readonly views: DeskViews;
  readonly columns: number;
  readonly rows: number;
  readonly elapsed: number;
  readonly error?: string | undefined;
  readonly session?: DeskSession | undefined;
}

interface CosmosScreenModel extends CosmosModel, OverlayState {
  readonly screen: 'cosmos';
  readonly stack: DeskStateStack;
  readonly views: DeskViews;
}

export type DeskApplicationModel = PreludeModel | CosmosScreenModel;

const KEY_LAYOUTS = createRuntimeRetainedLayouts<LayoutNode>();

function isBootReady(msg: DeskMessage): msg is BootReady {
  return typeof msg === 'object' && msg !== null && 'type' in msg && msg.type === 'boot.ready';
}

function isBootFailed(msg: DeskMessage): msg is BootFailed {
  return typeof msg === 'object' && msg !== null && 'type' in msg && msg.type === 'boot.failed';
}

function isPasteMsg(msg: DeskMessage): boolean {
  return typeof msg === 'object' && msg !== null && 'type' in msg && msg.type === 'terminal.paste';
}

function bootError(error: unknown): string {
  return error instanceof Error ? error.message : 'Desk could not boot.';
}

function routeViewKeys(views: DeskViews, msg: KeyMsg): DeskViewAction | undefined {
  return routeRuntimeInput<LayoutNode, DeskViewModel, DeskViewAction>(
    views,
    KEY_LAYOUTS,
    { kind: 'key', key: msg.key },
    ({ layer }) => {
      const action = layer.model?.keys.handle(msg);
      if (action !== undefined) return { handled: true, commands: [action] };
      if (layer.model?.passUnhandled === true) return { stop: true };
      return { handled: true };
    },
  ).commands[0];
}

/** Isolated title route. Return only the verified view, with no live dispatch rights. */
export async function enterChatRoom(
  model: DeskApplicationModel, key: KeyMsg, observed: RoomBinding, resume?: RoomEntry,
): Promise<RoomEntry | { status: 'unavailable' }> {
  if (model.screen === 'title' && routeViewKeys(model.views, key)?.type === 'enter'
    && model.session?.agents?.bindRoom) {
    try {
      return await model.session.agents.bindRoom(observed, resume);
    } catch { /* Missing or conflicting readback keeps entry unavailable. */ }
  }
  return { status: 'unavailable' };
}

export function createDeskApplication(
  ctx: BijouContext,
  ports: BootPort,
): App<DeskApplicationModel, DeskMessage> & {
  viewBlocks(model: DeskApplicationModel): { surface: Surface; root: ViewNode; bindings: Bindings };
} {
  let cosmos: CosmosRuntime | undefined;
  let savedCosmos: CosmosScreenModel | undefined;
  let session: DeskSession | undefined;
  let titleElapsed = 0;
  let pendingTitleTime = 0;

  function startCosmos(ready: DeskSession, model: PreludeModel): [CosmosScreenModel, Cmd<DeskMessage>[]] {
    session = ready;
    titleElapsed = model.elapsed;
    const stack = placeScreen(model.stack, { id: 'cosmos', screen: 'COSMOS' }, 'REPLACE');
    const views = replaceTopRuntimeView(model.views, cosmosView());
    if (cosmos !== undefined && savedCosmos !== undefined) {
      const [resumed] = cosmos.update({ type: 'cosmos.resume' }, savedCosmos);
      const resumedScreen: CosmosScreenModel = {
        ...savedCosmos,
        ...resumed,
        screen: 'cosmos',
        stack,
        views,
        commands: undefined,
        quitConfirm: undefined,
        returnTitleConfirm: undefined,
      };
      const restored = resumedScreen.columns === model.columns && resumedScreen.rows === model.rows
        ? resumedScreen
        : { ...resumedScreen, ...cosmos.update({ type: 'resize', columns: model.columns, rows: model.rows }, resumedScreen)[0] };
      savedCosmos = undefined;
      return [{ ...restored, screen: 'cosmos', stack, views, commands: undefined, quitConfirm: undefined, returnTitleConfirm: undefined }, []];
    }
    const runtime = createCosmosRuntime(
      ctx,
      ready.engine,
      ready.readHistory,
      ready.agents,
      ready.flybys ?? [],
      ready.speech,
      ready.bunnySeed ?? 0,
      ready.readChat,
      ready.readPaste,
      ready.ambient,
      ready.openJim,
      ready.typing,
      ready.dictation,
    );
    cosmos = runtime;
    const [started, commands] = runtime.init();
    const sized = started.columns === model.columns && started.rows === model.rows
      ? started
      : runtime.update({ type: 'resize', columns: model.columns, rows: model.rows }, started)[0];
    return [{ ...sized, screen: 'cosmos', stack, views }, commands];
  }

  function returnToTitle(model: CosmosScreenModel): PreludeModel {
    const suspended = cosmos === undefined ? model : cosmos.update({ type: 'cosmos.suspend' }, model)[0];
    savedCosmos = {
      ...model,
      ...suspended,
      screen: 'cosmos',
      commands: undefined,
      quitConfirm: undefined,
      returnTitleConfirm: undefined,
    };
    pendingTitleTime = 0;
    return {
      screen: 'title',
      stack: placeScreen(model.stack, { id: 'title', screen: 'TITLE' }, 'REPLACE'),
      views: replaceTopRuntimeView(model.views, titleView()),
      columns: model.columns,
      rows: model.rows,
      elapsed: titleElapsed,
      ...(session === undefined ? {} : { session }),
    };
  }

  function openCommands(model: DeskApplicationModel): DeskApplicationModel {
    const items = activeRuntimeView(model.views)?.model?.commands;
    if (items === undefined) return model;
    return {
      ...model,
      commands: openDeskCommands(items, model.rows),
      views: pushRuntimeView(model.views, commandsView()),
    };
  }

  function closeCommands(model: DeskApplicationModel): DeskApplicationModel {
    if (model.commands === undefined) return model;
    return {
      ...model,
      commands: undefined,
      views: popRuntimeView(model.views).stack,
    };
  }

  function openQuitConfirm(model: DeskApplicationModel): DeskApplicationModel {
    if (model.quitConfirm === true) return model;
    let base: DeskApplicationModel = model;
    if (base.commands !== undefined) base = closeCommands(base);
    if (base.screen === 'cosmos' && base.returnTitleConfirm === true) {
      base = closeReturnConfirm(base);
    }
    return {
      ...base,
      quitConfirm: true,
      views: pushRuntimeView(base.views, quitConfirmView()),
    };
  }

  function closeQuitConfirm(model: DeskApplicationModel): DeskApplicationModel {
    if (model.quitConfirm !== true) return model;
    return {
      ...model,
      quitConfirm: undefined,
      views: popRuntimeView(model.views).stack,
    };
  }

  function openReturnConfirm(model: CosmosScreenModel): CosmosScreenModel {
    if (model.returnTitleConfirm === true) return model;
    return {
      ...model,
      returnTitleConfirm: true,
      views: pushRuntimeView(model.views, returnConfirmView()),
    };
  }

  function closeReturnConfirm(model: CosmosScreenModel): CosmosScreenModel {
    if (model.returnTitleConfirm !== true) return model;
    return {
      ...model,
      returnTitleConfirm: undefined,
      views: popRuntimeView(model.views).stack,
    };
  }

  function applyViewAction(
    action: DeskViewAction,
    model: DeskApplicationModel,
  ): [DeskApplicationModel, Cmd<DeskMessage>[]] {
    switch (action.type) {
      case 'enter':
        return model.screen === 'title' && model.session !== undefined
          ? startCosmos(model.session, model)
          : [model, []];
      case 'commands':
        return [openCommands(model), []];
      case 'quit-confirm':
        return [openQuitConfirm(model), []];
      case 'quit-accept':
        return [model, [quit()]];
      case 'quit-dismiss':
        return [closeQuitConfirm(model), []];
      case 'return-title-confirm':
        return model.screen === 'cosmos' ? [openReturnConfirm(model), []] : [model, []];
      case 'return-title-accept': {
        if (model.screen !== 'cosmos') return [model, []];
        return [returnToTitle(closeReturnConfirm(model)), []];
      }
      case 'return-title-dismiss':
        return model.screen === 'cosmos' ? [closeReturnConfirm(model), []] : [model, []];
      case 'palette-key': {
        if (model.commands === undefined) return [model, []];
        if (action.key.ctrl && !action.key.alt && !action.key.shift && action.key.key === 'c') {
          return [openQuitConfirm(closeCommands(model)), []];
        }
        const updated = updateDeskCommands(model.commands, action.key);
        if (updated.command === 'quit') return [openQuitConfirm(closeCommands(model)), []];
        if (updated.command === 'return-title' && model.screen === 'cosmos') {
          const closed = closeCommands(model);
          return closed.screen === 'cosmos' ? [openReturnConfirm(closed), []] : [closed, []];
        }
        if (updated.palette === undefined) return [closeCommands(model), []];
        return [{ ...model, commands: updated.palette }, []];
      }
      default: {
        const exhaustive: never = action;
        throw new Error(`Unknown view action: ${String(exhaustive)}`);
      }
    }
  }

  const render = component('Application', 'app', 'Mount the active Desk screen and its overlays.',
    (mount, model: DeskApplicationModel) => {
      const theme = settingsContext(ctx, model.screen === 'cosmos' && model.settings.light);
      const screen = model.screen === 'cosmos' && cosmos
        ? cosmos.renderBlocks(mount, model)
        : drawTitleScreenBlock(mount, ctx, model.columns, model.rows, model.screen === 'cosmos'
          ? { phase: 'title', elapsed: 0 }
          : { phase: model.screen, elapsed: model.elapsed, ...(model.error !== undefined ? { error: model.error } : {}) });
      return overlays(mount, theme, screen, model);
    });

  return {
    init: () => [{
      screen: 'boot',
      stack: initialBootStack(),
      views: createRuntimeViewStack(bootView()),
      columns: ctx.runtime.columns,
      rows: ctx.runtime.rows,
      elapsed: 0,
    }, [async () => {
      try {
        return { type: 'boot.ready', session: await ports.boot() };
      } catch (error) {
        return { type: 'boot.failed', error: bootError(error) };
      }
    }]],
    update: (msg, model) => {
      if (isKeyMsg(msg)) {
        const action = model.screen === 'cosmos' && model.mic ? undefined : routeViewKeys(model.views, msg);
        const passCosmosEscape = action?.type === 'return-title-confirm'
          && model.screen === 'cosmos'
          && cosmosEscapeClosesWorkspace(model);
        if (action !== undefined && !passCosmosEscape) return applyViewAction(action,
          model.screen === 'cosmos' ? { ...model, pendingSend: undefined } : model);
        if (model.screen !== 'cosmos' || activeRuntimeView(model.views)?.kind !== 'cosmos') {
          return [model, []];
        }
      }
      if (isMouseMsg(msg) || isPasteMsg(msg)) {
        if (model.screen !== 'cosmos' || activeRuntimeView(model.views)?.kind !== 'cosmos') {
          return [model, []];
        }
      }
      if (model.screen === 'cosmos') {
        if (cosmos === undefined) return [model, []];
        if (isBootReady(msg) || isBootFailed(msg)) return [model, []];
        const cosmosModel: CosmosModel = model;
        const [next, commands] = cosmos.update(msg, cosmosModel);
        return [{
          ...next,
          screen: 'cosmos',
          stack: model.stack,
          views: model.views,
          commands: model.commands,
          quitConfirm: model.quitConfirm,
          returnTitleConfirm: model.returnTitleConfirm,
        }, commands];
      }
      if (isBootReady(msg) && model.screen === 'boot') {
        pendingTitleTime = 0;
        session = msg.session;
        const stack = placeScreen(model.stack, { id: 'title', screen: 'TITLE' }, 'STACK');
        const views = model.quitConfirm === true
          ? pushRuntimeView(pushRuntimeView(popRuntimeView(model.views).stack, titleView()), quitConfirmView())
          : pushRuntimeView(model.views, titleView());
        return [{
          screen: 'title',
          stack,
          views,
          columns: model.columns,
          rows: model.rows,
          elapsed: model.elapsed,
          session: msg.session,
          ...(model.quitConfirm === true ? { quitConfirm: true } : {}),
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
        let nextModel: PreludeModel = model;
        if (pendingTitleTime >= TITLE_FRAME_SECONDS) {
          const elapsed = model.elapsed + pendingTitleTime;
          pendingTitleTime = 0;
          nextModel = { ...model, elapsed };
        }
        if (model.screen === 'title' && cosmos !== undefined && savedCosmos !== undefined) {
          const [nextSaved, bgCommands] = cosmos.update({ type: 'cosmos.background_tick', dt: msg.dt }, savedCosmos);
          savedCosmos = {
            ...nextSaved,
            screen: 'cosmos',
            stack: savedCosmos.stack,
            views: savedCosmos.views,
            commands: undefined,
            quitConfirm: undefined,
            returnTitleConfirm: undefined,
          };
          return [nextModel, bgCommands];
        }
        return [nextModel, []];
      }
      if (model.screen === 'title' && cosmos !== undefined && savedCosmos !== undefined) {
        if (isBootReady(msg) || isBootFailed(msg)) return [model, []];
        const [nextSaved, commands] = cosmos.update(msg, savedCosmos);
        savedCosmos = {
          ...nextSaved,
          screen: 'cosmos',
          stack: savedCosmos.stack,
          views: savedCosmos.views,
          commands: undefined,
          quitConfirm: undefined,
          returnTitleConfirm: undefined,
        };
        return [model, commands];
      }
      return [model, []];
    },
    view: model => render(terminal, model),
    viewBlocks(model) {
      const { mount, root, bindings } = capture(model.columns, model.rows, model.screen === 'cosmos' && model.settings.light);
      return { surface: render(mount, model), root, bindings };
    },
  };
}
