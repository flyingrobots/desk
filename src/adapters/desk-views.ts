import { enterDesk } from '../blocks/shortcuts.js';
import {
  createKeyMap, isShellQuitConfirmAccept, isShellQuitConfirmDismiss,
  type CommandPaletteItem, type InputHandler, type KeyMsg, type RuntimeViewLayer,
} from '@flyingrobots/bijou-tui';

export type DeskViewAction =
  | { readonly type: 'quit-confirm' }
  | { readonly type: 'enter' }
  | { readonly type: 'commands' }
  | { readonly type: 'quit-accept' }
  | { readonly type: 'quit-dismiss' }
  | { readonly type: 'return-title-confirm' }
  | { readonly type: 'return-title-accept' }
  | { readonly type: 'return-title-dismiss' }
  | { readonly type: 'palette-key'; readonly key: KeyMsg };

export interface DeskViewModel {
  readonly keys: InputHandler<KeyMsg, DeskViewAction>;
  readonly commands?: readonly CommandPaletteItem[];
  readonly passUnhandled?: true;
}

const titleCommands: readonly CommandPaletteItem[] = [
  { id: 'quit', label: 'Quit Desk', description: 'Leave Desk' },
];

const cosmosCommands: readonly CommandPaletteItem[] = [
  { id: 'return-title', label: 'Return to title screen', description: 'Leave cosmos and show the title screen' },
  { id: 'quit', label: 'Quit Desk', description: 'Leave Desk' },
];

const bootKeys = createKeyMap<DeskViewAction>()
  .bind('ctrl+c', 'Quit Desk', { type: 'quit-confirm' });

const titleKeys = createKeyMap<DeskViewAction>()
  .bind('ctrl+c', 'Quit Desk', { type: 'quit-confirm' })
  .bind('ctrl+k', 'Commands', { type: 'commands' })
  .bind(enterDesk.key, enterDesk.label, { type: 'enter' })
  .bind('escape', 'Quit', { type: 'quit-confirm' });

const cosmosKeys = createKeyMap<DeskViewAction>()
  .bind('ctrl+c', 'Quit Desk', { type: 'quit-confirm' })
  .bind('ctrl+k', 'Commands', { type: 'commands' })
  .bind('escape', 'Return to title screen', { type: 'return-title-confirm' });

const commandsKeys: InputHandler<KeyMsg, DeskViewAction> = {
  handle(msg) {
    return { type: 'palette-key', key: msg };
  },
};

const quitConfirmKeys: InputHandler<KeyMsg, DeskViewAction> = {
  handle(msg) {
    if (isShellQuitConfirmAccept(msg)) return { type: 'quit-accept' };
    if (isShellQuitConfirmDismiss(msg)) return { type: 'quit-dismiss' };
    return undefined;
  },
};

const returnConfirmKeys: InputHandler<KeyMsg, DeskViewAction> = {
  handle(msg) {
    if (msg.ctrl && !msg.alt && !msg.shift && msg.key === 'c') return { type: 'quit-confirm' };
    if (isShellQuitConfirmAccept(msg)) return { type: 'return-title-accept' };
    if (isShellQuitConfirmDismiss(msg)) return { type: 'return-title-dismiss' };
    return undefined;
  },
};

function view(
  id: string,
  options: {
    readonly dismissible: boolean;
    readonly keys: InputHandler<KeyMsg, DeskViewAction>;
    readonly commands?: readonly CommandPaletteItem[];
    readonly passUnhandled?: true;
  },
): RuntimeViewLayer<DeskViewModel> {
  return {
    id,
    kind: id,
    dismissible: options.dismissible,
    blocksBelow: true,
    model: {
      keys: options.keys,
      ...(options.commands === undefined ? {} : { commands: options.commands }),
      ...(options.passUnhandled === true ? { passUnhandled: true } : {}),
    },
  };
}

export function bootView(): RuntimeViewLayer<DeskViewModel> {
  return view('boot', { dismissible: false, keys: bootKeys });
}

export function titleView(): RuntimeViewLayer<DeskViewModel> {
  return view('title', { dismissible: true, keys: titleKeys, commands: titleCommands });
}

export function cosmosView(): RuntimeViewLayer<DeskViewModel> {
  return view('cosmos', {
    dismissible: true,
    keys: cosmosKeys,
    commands: cosmosCommands,
    passUnhandled: true,
  });
}

export function commandsView(): RuntimeViewLayer<DeskViewModel> {
  return view('commands', { dismissible: true, keys: commandsKeys });
}

export function quitConfirmView(): RuntimeViewLayer<DeskViewModel> {
  return view('quit-confirm', { dismissible: true, keys: quitConfirmKeys });
}

export function returnConfirmView(): RuntimeViewLayer<DeskViewModel> {
  return view('return-confirm', { dismissible: true, keys: returnConfirmKeys });
}
