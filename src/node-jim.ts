import { homedir } from 'node:os';
import { join, isAbsolute } from 'node:path';
import { pathToFileURL } from 'node:url';
import type { Surface } from '@flyingrobots/bijou';
import type { Cmd } from '@flyingrobots/bijou-tui';
import type { OpenEditor } from './ui/project-editor.js';

interface JimRuntime {
  init(): [object, Cmd<object>[]];
  update(event: object, model: object): [object, Cmd<object>[]];
  view(model: object): Surface;
}

// Load only a configured, trusted Jim build. The virtual filesystem has exactly
// one attachment and no host filesystem, browser storage or external link port.
async function loadJim(root: string) {
  if (!isAbsolute(root)) throw new Error('DESK_JIM_ROOT must be absolute.');
  const load = (file: string) => import(pathToFileURL(join(root, file)).href);
  const [node, fs, deps, jim] = await Promise.all([
    load('node_modules/@flyingrobots/bijou-node/dist/index.js'),
    load('dist/adapters/web/web-filesystem.js'),
    load('dist/web/web-workspace-deps.js'),
    load('dist/web/jim-browser-runtime.js'),
  ]);
  node.initDefaultContext();
  return {
    fileSystem: fs.createWebFileSystem as (files: Record<string, { content: string; readOnly: boolean }>) => object,
    dependencies: deps.createWebWorkspaceDependencies as (options: object) => object,
    runtime: jim.createJimBrowserRuntime as (dependencies: object, options: object) => JimRuntime,
  };
}

export const openJim: OpenEditor = async (file, columns, rows, invalidate) => {
  const root = process.env['DESK_JIM_ROOT'] ?? join(homedir(), 'git', 'jim');
  const jim = await loadJim(root).catch(error => {
    if (error?.code === 'ERR_MODULE_NOT_FOUND') throw new Error('Build Jim in ~/git/jim or set DESK_JIM_ROOT to a built checkout.');
    throw error;
  });
  const initialFile = '/project/' + file.path;
  let text = file.source;
  const fsBundle = jim.fileSystem({ [initialFile]: { content: text, readOnly: file.owner !== 'human:local' } });
  const options = {
    fsBundle, initialFile, initialWorkingDirectory: '/project', initialColumns: columns, initialRows: rows,
    onBufferChanged(path: string | null, content: string) {
      if (path === initialFile) text = content;
    },
  };
  const runtime = jim.runtime(jim.dependencies(options), options);
  const [initial, commands] = runtime.init();
  let model = initial;
  let closed = false;
  const listeners = new Set<(dt: number) => void>();
  const capabilities = {
    onPulse(callback: (dt: number) => void) {
      listeners.add(callback);
      return { dispose() { listeners.delete(callback); } };
    },
    sleep: (ms: number) => new Promise<void>(resolve => setTimeout(resolve, ms)),
  };
  async function run(list: Cmd<object>[]) {
    await Promise.all(list.map(async command => {
      const result = await command(dispatch, capabilities);
      if (result && typeof result === 'object' && 'type' in result) dispatch(result);
    }));
  }
  function dispatch(event: object) {
    if (closed) return;
    const [next, effects] = runtime.update(event, model);
    model = next;
    void run(effects).catch(error => {
      if (!closed) invalidate(error instanceof Error ? error.message : 'Jim command failed.');
    });
    invalidate();
  }
  // Jim opens its initial text buffer through an asynchronous command.
  await run(commands);
  return {
    dispatch,
    pulse(dt) { for (const listener of [...listeners]) listener(dt); },
    view: () => runtime.view(model),
    source: () => text,
    dispose() { closed = true; listeners.clear(); },
  };
};
