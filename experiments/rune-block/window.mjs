// The desktop launcher selects the live room for interactive use and a
// disposable session for previews. A bare bridge process stays offline.
import { deskWindowMain } from '../../scripts/desk-cli.mjs';
import { runDeskSession } from '../../dist/desk-terminal.js';
import { historyDirectory } from '../../dist/parley-history.js';
import { createInterface } from 'node:readline';
import { createRunePresenter, packBlock } from '@flyingrobots/bijou-rune';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { run, quit } from '@flyingrobots/bijou-tui';
import echoBindings from '../../target/desk-echo/index.cjs';
import { createDeskApplication } from '../../dist/desk-application.js';
import { openEchoDraftEngine } from '../../dist/echo-draft-engine.js';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { openMeshFile } from '../../dist/node-bunny.js';
import { fileURLToPath } from 'node:url';
import { inspectLineage } from '../../dist/node-project.js';
import { sampleProject, frame as inspector } from './sample.mjs';

const live = process.argv[2] === '--live';
let trace;
async function preview(boot) {
  const sample = sampleProject();
  const fixture = join(homedir(), 'git/geordi/fixtures/render-everywhere/assets/stanford-bunny/bun_zipper_res3.ply');
  const mesh = await openMeshFile(fixture).catch(() =>
    openMeshFile(fileURLToPath(new URL('../../assets/buddies/utah-teapot/teapot.ply', import.meta.url))));
  const engine = openEchoDraftEngine(echoBindings, 'normal', undefined, true);
  const readonly = async () => { throw new Error('Read-only sample. Press g to inspect history.'); };
  const project = {
    read: async () => structuredClone(sample),
    readAttachment: readonly, contribute: readonly,
    inspect: revision => inspectLineage(sample, revision),
  };
  try {
    await boot({ boot: async () => ({
      engine, agents: { profiles: [], project }, flybys: [mesh], bunnySeed: 0, openJim: readonly,
    }) });
  } finally { engine.dispose(); }
}

// Wrap only the inspector cursor. Delegate reads and mutations to the exact
// same project port as the room, including the live CAS and Echo history.
function attachInspector(session) {
  const project = session.agents?.project;
  if (!project?.inspect) return session;
  const attached = {
    read: () => project.read(),
    readAttachment: (path, revision) => project.readAttachment(path, revision),
    contribute: change => project.contribute(change),
    inspect(revision) {
      const cursor = project.inspect(revision);
      if (presentation() !== cursor.current.presentation) cursor.step('flip');
      trace = cursor;
      return {
        get current() { return cursor.current; },
        step: command => cursor.step(command),
        close() { trace = undefined; cursor.close(); },
      };
    },
  };
  return { ...session, agents: { ...session.agents, project: attached } };
}

let send;
let resize;
const base = initDefaultContext();
const ctx = {
  ...base, mode: 'interactive',
  runtime: { ...base.runtime, columns: 100, rows: 34, refreshRate: 30 },
  io: {
    ...base.io,
    rawInput: () => ({ dispose() {} }),
    onData(callback) { send = callback; return { dispose() { send = undefined; } }; },
    onResize(callback) { resize = callback; return { dispose() { resize = undefined; } }; },
    write() { throw new Error('Unexpected terminal output.'); },
  },
};
// Window presentation lives in a separate, disposable Echo session. The inspector
// uses its existing cursor graph. The frame clock only interpolates a commit.
let reading;
let tick;
const display = openEchoDraftEngine(echoBindings, 'normal', value => { tick = value; }, true);
display.subscribeToDraft(value => { reading = value; });
function select(page, face, portraits = reading.text ? JSON.parse(reading.text).portraits : []) {
  const text = JSON.stringify({
    kind: 'desk.presentation.v1', actor: 'human:local', page, basis: reading.commitId,
    presentation: face, ...(portraits?.length ? { portraits } : {}),
  });
  tick = undefined;
  display.dispatch({ type: 'draft.replace', basis: reading.basis, text });
  if (!tick?.commitId || tick.posture !== 'committed' || tick.commitId !== reading.commitId || reading.text !== text) {
    throw new Error('Missing presentation readback.');
  }
}
const replayChat = !live && process.env.DESK_CHAT_REPLAY === '1';
select('boot', live || replayChat ? 'native' : 'bijou');

function pageFor(model) {
  if (model.room) return 'workspace';
  if (model.commands) return 'commands';
  if (model.quitConfirm || model.returnTitleConfirm) return 'confirmation';
  if (model.screen === 'title') return 'welcome';
  if (model.screen === 'boot') return 'boot';
  if (model.focus.active === 'jim') return trace ? 'inspector' : 'files';
  if (model.palette) return 'palette';
  return model.view;
}

function presentation() {
  return trace ? trace.current.presentation : JSON.parse(reading.text).presentation;
}

function canType(model) {
  return model.commands || model.palette || model.editorLayer !== undefined ||
    (model.focus?.active === 'jim' && !trace);
}

// A receipt must change if a selection, command target or modal changes.
// Continuous paint (e.g. contour phase) must not invalidate an in-flight click.
function targets(node, ids) {
  if (node.identity !== undefined) ids.push([node.name, node.identity]);
  if (node.command) ids.push([node.command, node.label, node.active]);
  for (const child of node.children) targets(child, ids);
}
let generation = 0;
let prior;
let bindings = new Map();
let scene;
const STOP = Symbol();
async function mount(ports, replay) {
  const app = replay ?? createDeskApplication(ctx, { boot: async () => attachInspector(await ports.boot()) });
  const mounted = {
    ...app,
    view(model) {
      const { surface, root, bindings: actions } = app.viewBlocks(model);
      const page = pageFor(model);
      const current = page === 'inspector' ? inspector(trace.current) : undefined;
      const ids = [page, model.focus?.active, current?.receipt ?? reading.commitId, ...actions.entries()];
      targets(root, ids);
      const address = JSON.stringify(ids);
      if (address !== prior) { generation++; prior = address; }
      bindings = actions;
      scene = {
        page, presentation: presentation(), root: packBlock(root, actions),
        receipt: page + '/' + generation + '/' + (current?.receipt ?? reading.commitId),
        elements: current?.elements ?? [], commit: current?.commit,
        shortcut: canType(model) ? 'F4' : 'V',
        dock: !!(model.studio?.progress || model.history?.progress || actions.has('jim.files')
          || model.view === 'agent-output' || model.view === 'theme-playground'),
      };
      return surface;
    },
    update(message, model) {
      if (message === STOP) return [model, [quit()]];
      const page = pageFor(model);
      if (message.type === 'action') {
        if (!scene || message.basis !== scene.receipt || scene.page !== page) return [model, []];
        const events = bindings.get(message.command);
        const flip = message.command === 'view.flip' || (message.command === 'inspect.flip' && page === 'inspector');
        if (!events && !flip) return [model, []];
        // Never accept the same action twice before a new frame is presented.
        prior = undefined;
        bindings = new Map();
        scene = undefined;
        if (events) {
          const effects = [];
          for (const event of events) {
            const [next, commands] = app.update(event, model);
            model = next;
            effects.push(...commands);
          }
          return [model, effects];
        }
        message = { type: 'key', key: 'f4' };
      }
      if (message.type === 'key' && !message.ctrl && !message.alt &&
          (message.key === 'f4' || (message.key.toLowerCase() === 'v' && !canType(model)))) {
        if (trace) trace.step('flip');
        else select(page, presentation() === 'native' ? 'bijou' : 'native');
        return [{ ...model }, []];
      }
      return app.update(message, model);
    },
  };

  const presenter = createRunePresenter(process.stdout, () => ({ scene }));
  const input = createInterface({ input: process.stdin });
  // These are logical cells, not GPU dimensions. Bound the amount of text and
  // geometry sent over the pipe, scaling both axes together on huge displays.
  function resizeWindow(width, height) {
    if (!Number.isFinite(width) || !Number.isFinite(height) || width <= 0 || height <= 0) return;
    const columns = width / 9;
    const rows = height / 18;
    const scale = Math.max(1, Math.sqrt(columns * rows / 65536), columns / 1024, rows / 512);
    resize?.(Math.max(80, Math.floor(columns / scale)), Math.max(24, Math.floor(rows / scale)));
  }
  input.on('line', line => {
    const event = JSON.parse(line);
    if (event.type === 'resize') {
      resizeWindow(event.width, event.height);
    } else if (event.type === 'key' || event.type === 'action') {
      send?.(event);
    } else if (event.type === 'click') {
      const { col, row } = event;
      for (const action of ['press', 'release']) {
        send?.({ type: 'mouse', action, button: 'left', col, row, ctrl: false, shift: false, alt: false });
      }
    }
  });
  input.on('close', () => send?.(STOP));
  try { await run(mounted, { ctx, mouse: true, presenter }); }
  finally {
    input.close();
    process.stdin.pause();
    trace?.close();
    display.dispose();
  }
}

if (live) {
  process.exitCode = await deskWindowMain(historyDirectory(), emitTick => runDeskSession(emitTick, mount, true));
} else if (replayChat) {
  const { chatPreview } = await import('./chat-preview.mjs');
  await mount(undefined, chatPreview(ctx, (id, cut) => {
    const entries = JSON.parse(reading.text).portraits ?? [];
    const poses = new Map(entries.map(p => [p.id, p]));
    poses.set(id, { id, cut, turn: (poses.get(id)?.turn ?? 0) + 1 });
    select('workspace', presentation(), [...poses.values()]);
    return JSON.parse(reading.text).portraits.find(p => p.id === id).turn;
  }));
} else {
  await preview(mount);
}
