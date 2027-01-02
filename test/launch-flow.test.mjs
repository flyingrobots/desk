import { fakeRoomReceipts, fakeTurnRecorder } from './turn-recorder.mjs';
import assert from 'node:assert/strict';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { createDeskApplication } from '../dist/desk-application.js';
import { runDeskLifecycle } from '../dist/desk-terminal.js';

const row = (frame, y) => frame.getRow(y).map(({ char }) => char).join('');
const screenText = (frame) => Array.from({ length: frame.height }, (_, y) => row(frame, y)).join('\n');
const enter = { type: 'key', key: 'enter', ctrl: false, alt: false, shift: false };

function fakeEngine() {
  return {
    subscribeToDraft() { return { dispose() {} }; },
    dispatch() { return undefined; },
  };
}

function session() {
  return {
    engine: fakeEngine(),
    flybys: [],
    bunnySeed: 0,
  };
}

async function launch(t, boot) {
  const ctx = initDefaultContext();
  const runtime = await testRuntime(createDeskApplication(ctx, { boot }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(80, 24);
  return runtime;
}

test('launch shows the boot screen until Desk finishes starting', async () => {
  const ctx = initDefaultContext();
  let release;
  const pending = new Promise((resolve) => { release = resolve; });
  const app = createDeskApplication(ctx, { boot: () => pending });
  const [boot, commands] = app.init();
  assert.equal(boot.screen, 'boot');
  assert.deepEqual(boot.stack.screens.map(({ screen }) => screen), ['BOOT']);
  const bootFrame = app.view(boot);
  assert.match(screenText(bootFrame), /Booting/u);
  assert.doesNotMatch(screenText(bootFrame), /Press Enter/u);
  const [stillBoot] = app.update(enter, boot);
  assert.equal(stillBoot.screen, 'boot');
  release(session());
  const ready = await commands[0](() => undefined, {});
  const [title] = app.update(ready, stillBoot);
  assert.equal(title.screen, 'title');
  assert.deepEqual(title.stack.screens.map(({ screen }) => screen), ['BOOT', 'TITLE']);
  assert.match(screenText(app.view(title)), /Press Enter/u);
});

test('Enter on the title screen opens cosmos', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  assert.equal(runtime.model.screen, 'title');
  assert.doesNotMatch(screenText(runtime.frame), /____/u);
  assert.match(screenText(runtime.frame), /Press Enter/u);
  await runtime.press('i');
  assert.equal(runtime.model.screen, 'title');
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');
  assert.deepEqual(runtime.model.stack.screens.map(({ screen }) => screen), ['BOOT', 'COSMOS']);
  assert.doesNotMatch(screenText(runtime.frame), /Press Enter/u);
  await runtime.press('i');
  await runtime.pulse(0.25);
  assert.match(row(runtime.frame, 21), /^:: /u);
});

test('cosmos keeps the existing workspace controls after the title screen', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');
  await runtime.press('\x1bOQ');
  assert.equal(runtime.model.settings.open, true);
  await runtime.pulse(0.25);
  assert.match(row(runtime.frame, 0), /^ Settings/u);
});

test('the title contour field animates while waiting for Enter', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  const before = runtime.frame.getRow(4).map(({ char, fg, bg }) => `${char}:${fg}:${bg}`);
  await runtime.pulse(0.4);
  await runtime.pulse(0.4);
  const after = runtime.frame.getRow(4).map(({ char, fg, bg }) => `${char}:${fg}:${bg}`);
  assert.notDeepEqual(before, after);
  assert.equal(runtime.model.screen, 'title');
});

test('createDeskApp with an engine starts in cosmos', () => {
  const ctx = initDefaultContext();
  const app = createDeskApp(ctx, fakeEngine());
  const [model] = app.init();
  assert.equal(model.text, '');
  assert.equal(model.settings.open, false);
  assert.doesNotMatch(screenText(app.view(model)), /Press Enter/u);
});

test('Ctrl+K opens the Bijou command palette on the title screen', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  assert.equal(runtime.model.screen, 'title');
  await runtime.press('\x0b');
  assert.equal(runtime.model.screen, 'title');
  assert.match(screenText(runtime.frame), /Commands/u);
  assert.match(screenText(runtime.frame), /Quit Desk/u);
});

test('Ctrl+K opens Commands as a Bijou modal', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\x0b');
  assert.match(screenText(runtime.frame), /Commands/u);
  assert.match(screenText(runtime.frame), /Enter select/u);
  assert.match(screenText(runtime.frame), /Esc close/u);
});

test('Ctrl+K in cosmos offers Return to title screen', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');
  await runtime.press('\x0b');
  assert.equal(runtime.model.screen, 'cosmos');
  assert.match(screenText(runtime.frame), /Commands/u);
  assert.match(screenText(runtime.frame), /Return to title screen/u);
});

test('Return to title screen from the command palette asks for confirmation', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\r');
  await runtime.press('\x0b');
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');
  assert.match(screenText(runtime.frame), /Return to title screen\?/u);
  assert.doesNotMatch(screenText(runtime.frame), /Press Enter/u);
});

test('confirming Return to title screen restores the title screen', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\r');
  await runtime.press('\x0b');
  await runtime.press('\r');
  await runtime.press('y');
  assert.equal(runtime.model.screen, 'title');
  assert.deepEqual(runtime.model.stack.screens.map(({ screen }) => screen), ['BOOT', 'TITLE']);
  assert.match(screenText(runtime.frame), /Press Enter/u);
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');
  assert.deepEqual(runtime.model.stack.screens.map(({ screen }) => screen), ['BOOT', 'COSMOS']);
});

test('Esc in cosmos opens a return to title confirm', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');
  await runtime.press('\x1b');
  assert.equal(runtime.model.screen, 'cosmos');
  assert.equal(runtime.model.quitConfirm, undefined);
  assert.match(screenText(runtime.frame), /Return to title screen\?/u);
  assert.match(screenText(runtime.frame), /Y Return/u);
  assert.match(screenText(runtime.frame), /N Stay/u);
  assert.doesNotMatch(screenText(runtime.frame), /Press Enter/u);
  assert.doesNotMatch(screenText(runtime.frame), /Quit\?/u);
});

test('Esc dismisses the cosmos return to title confirm', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\r');
  await runtime.press('\x1b');
  assert.match(screenText(runtime.frame), /Return to title screen\?/u);
  await runtime.press('\x1b');
  assert.equal(runtime.model.screen, 'cosmos');
  assert.doesNotMatch(screenText(runtime.frame), /Return to title screen\?/u);
  assert.match(screenText(runtime.frame), /Chat/u);
});

test('Y on the cosmos return confirm restores the title screen', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\r');
  await runtime.press('\x1b');
  await runtime.press('y');
  assert.equal(runtime.model.screen, 'title');
  assert.match(screenText(runtime.frame), /Press Enter/u);
});

test('Esc in cosmos closes Records before the return confirm', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\r');
  await runtime.press('\x10');
  assert.equal(runtime.model.history.open, true);
  await runtime.press('\x1b');
  assert.equal(runtime.model.screen, 'cosmos');
  assert.equal(runtime.model.history.open, false);
  assert.doesNotMatch(screenText(runtime.frame), /Return to title screen\?/u);
});

test('Ctrl+C on the title screen opens a quit prompt', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\x03');
  assert.equal(runtime.model.screen, 'title');
  assert.match(screenText(runtime.frame), /Quit\?/u);
  assert.match(screenText(runtime.frame), /Quit this app\?/u);
});

test('Ctrl+C in cosmos opens a quit prompt', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\r');
  await runtime.press('\x03');
  assert.equal(runtime.model.screen, 'cosmos');
  assert.match(screenText(runtime.frame), /Quit\?/u);
  assert.match(screenText(runtime.frame), /Quit this app\?/u);
});

test('Quit Desk from Commands opens a quit prompt', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\x0b');
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'title');
  assert.match(screenText(runtime.frame), /Quit\?/u);
  assert.match(screenText(runtime.frame), /Quit this app\?/u);
});

test('Ctrl+P in cosmos still opens Records', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\r');
  await runtime.press('\x10');
  assert.equal(runtime.model.screen, 'cosmos');
  assert.equal(runtime.model.history.open, true);
});

test('Esc on the title screen opens a quit prompt', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\x1b');
  assert.equal(runtime.model.screen, 'title');
  assert.match(screenText(runtime.frame), /Quit\?/u);
  assert.match(screenText(runtime.frame), /Quit this app\?/u);
  assert.match(screenText(runtime.frame), /Y Quit/u);
  assert.match(screenText(runtime.frame), /N Stay/u);
});

test('Esc dismisses the title screen quit prompt', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\x1b');
  assert.match(screenText(runtime.frame), /Quit\?/u);
  await runtime.press('\x1b');
  assert.equal(runtime.model.screen, 'title');
  assert.doesNotMatch(screenText(runtime.frame), /Quit this app\?/u);
  assert.match(screenText(runtime.frame), /Press Enter/u);
});

test('Y on the title screen quit prompt quits Desk', async () => {
  const ctx = initDefaultContext();
  const app = createDeskApplication(ctx, { boot: async () => session() });
  const [boot, commands] = app.init();
  const ready = await commands[0](() => undefined, {});
  const [title] = app.update(ready, boot);
  const [prompt] = app.update({ type: 'key', key: 'escape', ctrl: false, alt: false, shift: false }, title);
  assert.match(screenText(app.view(prompt)), /Quit\?/u);
  const [, quitCommands] = app.update({ type: 'key', key: 'y', ctrl: false, alt: false, shift: false }, prompt);
  assert.equal(quitCommands.length, 1);
});

test('background agent completion updates saved cosmos while the title screen is active', async (t) => {
  let emitAgent;
  let startedCount = 0;
  let notifyDraft;
  const engine = {
    subscribeToDraft(handler) {
      notifyDraft = handler;
      handler({ type: 'draft.changed', text: '', revision: 0n });
      return { dispose() {} };
    },
    dispatch(action) {
      if (action.type === 'draft.replace') {
        notifyDraft?.({ type: 'draft.changed', text: action.text, revision: 1n });
      }
      if (action.type === 'prompt.submit') {
        const event = { type: 'prompt.submitted', text: action.text ?? '' };
        notifyDraft?.(event);
        return event;
      }
    },
  };
  const agents = {
    profiles: [{ id: 'codex', command: 'echo', args: [], input: 'stdin' }],
    start(_profile, _prompt, onEvent) {
      startedCount += 1;
      emitAgent = onEvent;
      return { dispose() {} };
    },
    toolShelf: async () => 'tools',
  };
  const runtime = await launch(t, async () => ({
    engine,
    agents,
    flybys: [],
    bunnySeed: 0,
  }));
  await runtime.settle();
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');

  // Start a tool/agent run in cosmos.
  await runtime.press('i');
  for (const ch of '@codex /tool list') await runtime.press(ch);
  await runtime.press('\r');
  await runtime.settle();
  assert.equal(startedCount, 1);
  assert.equal(runtime.model.agentRun?.running, true);

  // Return to title screen via Commands while the agent is still running.
  await runtime.press('\x0b');
  await runtime.press('\r');
  await runtime.press('y');
  assert.equal(runtime.model.screen, 'title');

  // Agent finishes while the title screen is showing.
  emitAgent({ type: 'agent.output', text: 'completed while on title' });
  emitAgent({ type: 'agent.ended', response: 'completed while on title' });
  await runtime.settle();
  assert.equal(runtime.model.screen, 'title');

  // Re-entering cosmos restores the completed state instead of a stuck running agent.
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');
  assert.equal(runtime.model.agentRun?.running, false);
  assert.match(runtime.model.agentRun?.output ?? '', /completed while on title/u);
});

test('pending history and chat snapshots settle while on the title screen so refreshes resume', async () => {
  const ctx = initDefaultContext();
  let historyCalls = 0;
  let resolveHistory;
  const readHistory = () => {
    historyCalls += 1;
    if (historyCalls === 1) {
      return new Promise((resolve) => { resolveHistory = resolve; });
    }
    return Promise.resolve({
      status: 'ready',
      records: [{ key: 'k2', title: 'second', details: '{"event":"result"}' }],
    });
  };
  let chatCalls = 0;
  let resolveChat;
  const readChat = () => {
    chatCalls += 1;
    if (chatCalls === 1) {
      return new Promise((resolve) => { resolveChat = resolve; });
    }
    return Promise.resolve({
      status: 'ready',
      records: [{ key: 'c2', title: 'chat2', details: '{"text":"hi"}' }],
    });
  };
  const app = createDeskApplication(ctx, {
    boot: async () => ({ ...session(), readHistory, readChat }),
  });
  const [boot, bootCmds] = app.init();
  const ready = await bootCmds[0](() => undefined, {});
  const [title0] = app.update(ready, boot);
  const [cosmos0] = app.update(enter, title0);
  assert.equal(cosmos0.screen, 'cosmos');

  // Open Records (Ctrl+P) and Chat (Ctrl+L) so both reads are pending.
  const [cosmos1, historyCmds] = app.update({ type: 'key', key: 'p', ctrl: true, alt: false, shift: false }, cosmos0);
  const [cosmos2, chatCmds] = app.update({ type: 'key', key: 'l', ctrl: true, alt: false, shift: false }, cosmos1);
  assert.equal(historyCmds.length, 1);
  assert.equal(chatCmds.length, 1);
  const pendingHistory = historyCmds[0](() => undefined, {});
  const pendingChat = chatCmds[0](() => undefined, {});
  assert.equal(historyCalls, 1);
  assert.equal(chatCalls, 1);

  // Return to title while both reads are still pending.
  const [withCommands] = app.update({ type: 'key', key: 'k', ctrl: true, alt: false, shift: false }, cosmos2);
  const [withReturnConfirm] = app.update(enter, withCommands);
  const [onTitle0] = app.update({ type: 'key', key: 'y', ctrl: false, alt: false, shift: false }, withReturnConfirm);
  assert.equal(onTitle0.screen, 'title');

  // Settle both reads while the title screen is active.
  resolveHistory({
    status: 'ready',
    records: [{ key: 'k1', title: 'first', details: '{"event":"run"}' }],
  });
  resolveChat({
    status: 'ready',
    records: [{ key: 'c1', title: 'chat1', details: '{"text":"hello"}' }],
  });
  const historyMsg = await pendingHistory;
  const chatMsg = await pendingChat;
  const [onTitle1] = app.update(historyMsg, onTitle0);
  const [onTitle2] = app.update(chatMsg, onTitle1);
  assert.equal(onTitle2.screen, 'title');

  // Re-enter cosmos; pending flags must be cleared so polling refreshes both panels.
  const [restored] = app.update(enter, onTitle2);
  assert.equal(restored.screen, 'cosmos');
  const [, pulseCmds] = app.update({ type: 'pulse', dt: 0.8 }, restored);
  for (const cmd of pulseCmds) await cmd(() => undefined, {});
  assert.ok(historyCalls >= 2, `expected Records refresh after restore, got ${historyCalls} calls`);
  assert.ok(chatCalls >= 2, `expected Chat refresh after restore, got ${chatCalls} calls`);
});

test('terminal.paste is blocked behind Commands, quit confirm, and return confirm modals', async (t) => {
  let receivePaste;
  const dispatched = [];
  const engine = {
    subscribeToDraft(handler) {
      handler({ type: 'draft.changed', text: '', revision: 0n });
      return { dispose() {} };
    },
    dispatch(action) { dispatched.push(action); },
  };
  const runtime = await launch(t, async () => ({
    engine,
    flybys: [],
    bunnySeed: 0,
    readPaste: (cb) => {
      receivePaste = cb;
      return { dispose() {} };
    },
  }));
  await runtime.settle();
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');

  // 1. Commands modal open
  await runtime.press('\x0b');
  receivePaste('blocked-in-commands');
  await runtime.settle();
  assert.equal(dispatched.length, 0, 'paste must not dispatch while Commands modal is open');
  await runtime.press('\x1b');

  // 2. Quit confirm modal open
  await runtime.press('\x03');
  receivePaste('blocked-in-quit');
  await runtime.settle();
  assert.equal(dispatched.length, 0, 'paste must not dispatch while quit confirm is open');
  await runtime.press('\x1b');

  // 3. Return-to-title confirm modal open
  await runtime.press('\x1b');
  receivePaste('blocked-in-return');
  await runtime.settle();
  assert.equal(dispatched.length, 0, 'paste must not dispatch while return confirm is open');
  await runtime.press('\x1b');

  // 4. With no modal open, paste reaches cosmos
  receivePaste('allowed-in-cosmos');
  await runtime.settle();
  assert.equal(dispatched.length, 1, 'paste should dispatch once modals are closed');
  assert.equal(dispatched[0]?.text, 'allowed-in-cosmos');
});

test('mouse input is blocked behind application modals over cosmos', async () => {
  const ctx = initDefaultContext();
  const app = createDeskApplication(ctx, { boot: async () => session() });
  const [boot, bootCmds] = app.init();
  const ready = await bootCmds[0](() => undefined, {});
  const [title] = app.update(ready, boot);
  const [sizedTitle] = app.update({ type: 'resize', columns: 80, rows: 24 }, title);
  const [cosmos] = app.update(enter, sizedTitle);
  assert.equal(cosmos.screen, 'cosmos');

  // Find the Chat button click position on the bottom row of cosmos.
  const cosmosFrame = app.view(cosmos);
  const bottomLine = row(cosmosFrame, 23);
  const chatCol = bottomLine.indexOf('Chat');
  assert.ok(chatCol >= 0, `expected Chat button on bottom bar, got: ${bottomLine}`);
  const clickChat = {
    type: 'mouse', button: 'left', action: 'press', col: chatCol, row: 23,
    shift: false, alt: false, ctrl: false,
  };

  // Sanity: clicking Chat in idle cosmos opens the chat drawer.
  const [openedDirectly] = app.update(clickChat, cosmos);
  assert.equal(openedDirectly.chat.open, true);

  // Behind Commands modal: mouse click must be blocked.
  const [withCommands] = app.update({ type: 'key', key: 'k', ctrl: true, alt: false, shift: false }, cosmos);
  const [afterCommandsClick] = app.update(clickChat, withCommands);
  assert.equal(afterCommandsClick.chat.open, false, 'mouse click must not toggle chat behind Commands');

  // Behind Quit confirm modal: mouse click must be blocked.
  const [withQuit] = app.update({ type: 'key', key: 'c', ctrl: true, alt: false, shift: false }, cosmos);
  const [afterQuitClick] = app.update(clickChat, withQuit);
  assert.equal(afterQuitClick.chat.open, false, 'mouse click must not toggle chat behind quit confirm');

  // Behind Return confirm modal: mouse click must be blocked.
  const [withReturn] = app.update({ type: 'key', key: 'escape', ctrl: false, alt: false, shift: false }, cosmos);
  const [afterReturnClick] = app.update(clickChat, withReturn);
  assert.equal(afterReturnClick.chat.open, false, 'mouse click must not toggle chat behind return confirm');
});

test('Esc forwards to the focused Jim editor instead of opening return confirm', async (t) => {
  const project = {
    async read() {
      return {
        files: [{ name: 'notes', path: 'notes.txt', source: 'hello', tick: 1, creator: 'human:local', owner: 'human:local', author: 'human:local', comments: [], revision: 1 }],
        history: [],
        ticks: [],
      };
    },
    async readAttachment() { return 'hello'; },
    async contribute() { return { files: [], history: [], ticks: [] }; },
    async transact() { return []; },
  };
  const openJim = async () => ({
    dispatch() {},
    pulse() {},
    view() { return { width: 10, height: 1, getRow: () => [] }; },
    source() { return 'hello'; },
    dispose() {},
  });
  const runtime = await launch(t, async () => ({
    ...session(),
    agents: { profiles: [], project, start() { return { dispose() {} }; } },
    openJim,
  }));
  await runtime.settle();
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');

  // Open Jim with F9 from an idle workspace.
  await runtime.press('\x1b[20~');
  await runtime.settle();
  assert.equal(runtime.model.focus.active, 'jim');

  // Escape must reach Jim (closing the file explorer) instead of opening return-to-title confirm.
  await runtime.press('\x1b');
  await runtime.settle();
  assert.equal(runtime.model.returnTitleConfirm, undefined);
  assert.doesNotMatch(screenText(runtime.frame), /Return to title screen\?/u);
  assert.notEqual(runtime.model.focus.active, 'jim');
});

test('returning to cosmos reapplies saved ambient mixer settings after restarting ambient audio', async (t) => {
  const events = [];
  const ambient = {
    available: true,
    start() { events.push({ op: 'start' }); },
    stop() { events.push({ op: 'stop' }); },
    setParams(params) { events.push({ op: 'setParams', params: { ...params } }); },
  };
  const runtime = await launch(t, async () => ({
    ...session(),
    ambient,
  }));
  await runtime.settle();
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');

  // Open Studio (F8), slide open, and adjust a mixer control to populate studio.mix.
  await runtime.press('\x1b[19~');
  await runtime.pulse(0.5);
  await runtime.press('\x1b[A');
  assert.ok(runtime.model.studio.mix !== undefined, 'expected studio.mix to be populated');
  const savedMix = { ...runtime.model.studio.mix };

  // Return to title (stops ambient), then re-enter cosmos (restarts ambient).
  events.length = 0;
  await runtime.press('\x0b');
  await runtime.press('\r');
  await runtime.press('y');
  assert.equal(runtime.model.screen, 'title');
  assert.deepEqual(events.map((e) => e.op), ['stop']);

  events.length = 0;
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');
  assert.equal(events[0]?.op, 'start');
  assert.equal(events[1]?.op, 'setParams');
  assert.deepEqual(events[1]?.params, savedMix);
});

test('Ctrl+C in the return confirm closes it and opens the quit confirm', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\r');
  await runtime.press('\x1b');
  assert.equal(runtime.model.returnTitleConfirm, true);
  assert.match(screenText(runtime.frame), /Return to title screen\?/u);

  await runtime.press('\x03');
  assert.equal(runtime.model.returnTitleConfirm, undefined);
  assert.equal(runtime.model.quitConfirm, true);
  assert.match(screenText(runtime.frame), /Quit\?/u);
  assert.doesNotMatch(screenText(runtime.frame), /Return to title screen\?/u);

  // Dismissing quit confirm returns cleanly to cosmos without re-showing return confirm.
  await runtime.press('\x1b');
  assert.equal(runtime.model.quitConfirm, undefined);
  assert.equal(runtime.model.returnTitleConfirm, undefined);
  assert.doesNotMatch(screenText(runtime.frame), /Return to title screen\?/u);
});

test('boot completion preserves an open quit confirm above the title screen', async () => {
  const ctx = initDefaultContext();
  let release;
  const pending = new Promise((resolve) => { release = resolve; });
  const app = createDeskApplication(ctx, { boot: () => pending });
  const [boot, commands] = app.init();

  // Open quit confirm while Desk is still booting.
  const [bootWithQuit] = app.update({ type: 'key', key: 'c', ctrl: true, alt: false, shift: false }, boot);
  assert.equal(bootWithQuit.quitConfirm, true);

  // Boot finishes while quit confirm is open.
  release(session());
  const ready = await commands[0](() => undefined, {});
  const [titleWithQuit] = app.update(ready, bootWithQuit);
  assert.equal(titleWithQuit.screen, 'title');
  assert.equal(titleWithQuit.quitConfirm, true);
  assert.match(screenText(app.view(titleWithQuit)), /Quit\?/u);

  // Enter confirms quitting rather than entering cosmos.
  const [afterEnter, quitCmds] = app.update(enter, titleWithQuit);
  assert.equal(afterEnter.screen, 'title');
  assert.equal(quitCmds.length, 1);

  // Esc dismisses the quit confirm and reveals the title screen underneath.
  const [afterDismiss] = app.update({ type: 'key', key: 'escape', ctrl: false, alt: false, shift: false }, titleWithQuit);
  assert.equal(afterDismiss.screen, 'title');
  assert.equal(afterDismiss.quitConfirm, undefined);
  assert.match(screenText(app.view(afterDismiss)), /Press Enter/u);
  assert.doesNotMatch(screenText(app.view(afterDismiss)), /Quit this app\?/u);
});

test('runDeskLifecycle aborts and awaits in-flight boot before closing history', async () => {
  let historyOpen = true;
  let abortedDuringBoot = false;
  let tickEmittedWhileOpen = false;
  let releaseBoot;
  const bootGate = new Promise((resolve) => { releaseBoot = resolve; });
  const events = [];

  const lifecycle = runDeskLifecycle(
    async (ports) => {
      // Trigger boot and exit immediately (simulating quit during boot).
      void ports.boot();
      events.push('app-exited');
    },
    async (signal) => {
      signal.addEventListener('abort', () => {
        abortedDuringBoot = true;
        releaseBoot();
      });
      await bootGate;
      events.push('boot-commit-tick');
      assert.equal(historyOpen, true, 'tick must commit while history is still open');
      tickEmittedWhileOpen = true;
      return session();
    },
    () => {
      events.push('cleanup');
    },
  );

  await lifecycle;
  historyOpen = false;
  events.push('history-closed');

  assert.equal(abortedDuringBoot, true);
  assert.equal(tickEmittedWhileOpen, true);
  assert.deepEqual(events, ['app-exited', 'boot-commit-tick', 'cleanup', 'history-closed']);
});

test('Esc closes Synth Stage opened from the F5 debug palette', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');

  // Open F5 debug palette and select the first item (Synth Stage).
  await runtime.press('\x1b[15~');
  assert.ok(runtime.model.palette !== undefined, 'expected F5 debug palette to open');
  await runtime.press('\r');
  assert.equal(runtime.model.studio.spec.visible, true);
  assert.equal(runtime.model.focus.active, 'studio', 'opening Synth Stage from F5 must focus studio');

  // Esc must close the focused Synth Stage instead of being a no-op.
  await runtime.press('\x1b');
  assert.equal(runtime.model.studio.spec.visible, false);
  assert.equal(runtime.model.returnTitleConfirm, undefined);
});

test('Esc opens return confirm when a drawer is open but focus moved back to main via Tab', async (t) => {
  const cases = [
    { name: 'Settings (F2)', open: '\x1bOQ', check: (m) => m.settings.open },
    { name: 'Records (Ctrl+P)', open: '\x10', check: (m) => m.history.open },
    { name: 'Chat (Ctrl+L)', open: '\x0c', check: (m) => m.chat.open },
    { name: 'Studio (F8)', open: '\x1b[19~', check: (m) => m.studio.spec.visible },
  ];
  for (const c of cases) {
    const runtime = await launch(t, async () => session());
    await runtime.settle();
    await runtime.press('\r');
    await runtime.press(c.open);
    assert.equal(c.check(runtime.model), true, `${c.name} should open`);
    // Tab moves focus back to main while keeping the drawer open.
    await runtime.press('\t');
    assert.equal(runtime.model.focus.active, 'main', `${c.name} + Tab should focus main`);
    await runtime.press('\x1b');
    assert.equal(
      runtime.model.returnTitleConfirm,
      true,
      `${c.name} + Tab + Esc must open return confirm instead of being a silent no-op`,
    );
    await runtime.teardown();
  }
});

test('returning to title aborts active TTS and suppresses background audio and speech over title', async (t) => {
  let emitAgent;
  let notifyDraft;
  const engine = {
    subscribeToDraft(handler) {
      notifyDraft = handler;
      handler({ type: 'draft.changed', text: '', revision: 0n });
      return { dispose() {} };
    },
    dispatch(action) {
      if (action.type === 'draft.replace') {
        notifyDraft?.({ type: 'draft.changed', text: action.text, revision: 1n });
      }
      if (action.type === 'prompt.submit') {
        const event = { type: 'prompt.submitted', text: action.text ?? '' };
        notifyDraft?.(event);
        return event;
      }
    },
  };
  const agents = {
    profiles: [{ id: 'codex', command: 'echo', args: [], input: 'stdin' }],
    start(_profile, _prompt, onEvent) {
      emitAgent = onEvent;
      return { dispose() {} };
    },
    toolShelf: async () => 'tools',
  };
  const ambientEvents = [];
  const ambient = {
    available: true,
    start() { ambientEvents.push('start'); },
    stop() { ambientEvents.push('stop'); },
    stopTrack() { ambientEvents.push('stopTrack'); },
    setParams(params) { ambientEvents.push(`setParams:${JSON.stringify(params)}`); },
    playTrack(_track, _onEnded) { ambientEvents.push('playTrack'); return true; },
  };
  const speakCalls = [];
  const speech = {
    engines: ['say'],
    canInstallKokoro: false,
    speak(_id, text, _engine, signal) {
      const record = { text, aborted: false };
      speakCalls.push(record);
      return new Promise((resolve) => {
        signal.addEventListener('abort', () => {
          record.aborted = true;
          resolve();
        }, { once: true });
      });
    },
  };

  const runtime = await launch(t, async () => ({
    engine,
    agents,
    ambient,
    speech,
    flybys: [],
    bunnySeed: 0,
  }));
  await runtime.settle();
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');

  // 1. Trigger a tool run reply that starts active TTS while in cosmos.
  await runtime.press('i');
  for (const ch of '@codex /tool first') await runtime.press(ch);
  await runtime.press('\r');
  await runtime.settle();
  emitAgent({ type: 'agent.ended', response: 'speaking in cosmos' });
  await Promise.resolve();
  assert.equal(speakCalls.length, 1);
  assert.equal(speakCalls[0].aborted, false);

  // Return to title while TTS is actively speaking: returnToTitle itself must abort TTS and stop ambient.
  ambientEvents.length = 0;
  await runtime.press('\x0b');
  await runtime.press('\r');
  await runtime.press('y');
  assert.equal(runtime.model.screen, 'title');
  assert.equal(speakCalls[0].aborted, true, 'returnToTitle must abort active TTS');
  assert.deepEqual(ambientEvents, ['stop']);

  // Re-enter cosmos, start a second tool run, and return to title before it completes.
  ambientEvents.length = 0;
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');
  assert.equal(runtime.model.flash?.speechId, undefined, 'aborted speechId must not remain pinned on flash');
  await runtime.press('i');
  for (const ch of '@codex /tool second') await runtime.press(ch);
  await runtime.press('\r');
  await runtime.settle();
  await runtime.press('\x0b');
  await runtime.press('\r');
  await runtime.press('y');
  assert.equal(runtime.model.screen, 'title');

  // Background reply finishes on title with speech + ambient.start + synth.play studio actions.
  ambientEvents.length = 0;
  emitAgent({
    type: 'agent.ended',
    response: 'finished on title',
    studioActions: [
      { type: 'ambient.start' },
      { type: 'synth.play', track: { name: 'BgTrack', patches: [{ waveform: 'sine', cutoffHz: 800 }], notes: [] } },
    ],
  });
  await runtime.settle();
  assert.equal(runtime.model.screen, 'title');
  assert.equal(speakCalls.length, 1, 'background reply on title must not fire speech.speak');
  assert.deepEqual(ambientEvents, [], 'background reply on title must not fire ambient/synth audio');

  // Re-entering cosmos restarts ambient at most once and never leaves customTrackPlaying stuck true.
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');
  assert.equal(ambientEvents.filter((e) => e === 'start').length, 1, 'ambient.start must fire once on restore');
  assert.notEqual(runtime.model.studio.customTrackPlaying, true, 'suppressed background synth.play must not leave customTrackPlaying=true');
});

test('returning to title clears custom Synth Studio track state while preserving ambient toggle', async (t) => {
  let emitAgent;
  let notifyDraft;
  const engine = {
    subscribeToDraft(handler) {
      notifyDraft = handler;
      handler({ type: 'draft.changed', text: '', revision: 0n });
      return { dispose() {} };
    },
    dispatch(action) {
      if (action.type === 'draft.replace') {
        notifyDraft?.({ type: 'draft.changed', text: action.text, revision: 1n });
      }
      if (action.type === 'prompt.submit') {
        const event = { type: 'prompt.submitted', text: action.text ?? '' };
        notifyDraft?.(event);
        return event;
      }
    },
  };
  const agents = {
    profiles: [{ id: 'codex', command: 'echo', args: [], input: 'stdin' }],
    start(_profile, _prompt, onEvent) {
      emitAgent = onEvent;
      return { dispose() {} };
    },
    toolShelf: async () => 'tools',
  };
  const ambientOps = [];
  const ambient = {
    available: true,
    start() { ambientOps.push('start'); },
    stop() { ambientOps.push('stop'); },
    stopTrack() { ambientOps.push('stopTrack'); },
    setParams() { ambientOps.push('setParams'); },
    playTrack(_track, _onEnded) {
      // Simulates real node-ambient: stop() suppresses onEnded without emitting studio.track_ended.
      ambientOps.push('playTrack');
      return true;
    },
  };

  const runtime = await launch(t, async () => ({
    engine,
    agents,
    ambient,
    flybys: [],
    bunnySeed: 0,
  }));
  await runtime.settle();
  await runtime.press('\r');

  // Play a custom Synth Studio track via agent reply.
  await runtime.press('i');
  for (const ch of '@codex /tool play') await runtime.press(ch);
  await runtime.press('\r');
  await runtime.settle();
  emitAgent({
    type: 'agent.ended',
    response: 'playing custom track',
    studioActions: [
      { type: 'synth.play', track: { name: 'Cosmic Drift', loop: true, patches: [{ waveform: 'saw', cutoffHz: 1200 }], notes: [] } },
    ],
  });
  await runtime.settle();
  assert.equal(runtime.model.studio.customTrackPlaying, true);
  assert.equal(runtime.model.studio.looping, true);

  // Return to title (stops custom track) and re-enter cosmos.
  ambientOps.length = 0;
  await runtime.press('\x0b');
  await runtime.press('\r');
  await runtime.press('y');
  assert.equal(runtime.model.screen, 'title');
  assert.deepEqual(ambientOps, ['stop']);

  ambientOps.length = 0;
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');
  assert.equal(runtime.model.studio.customTrackPlaying, false, 'customTrackPlaying must be cleared on return to title');
  assert.equal(runtime.model.studio.looping, false, 'looping must be cleared on return to title');

  // Focus Studio with F8 and press Space: must start ambient playback cleanly instead of a no-op stopTrack().
  await runtime.press('\x1b[19~');
  assert.equal(runtime.model.focus.active, 'studio');
  await runtime.press(' ');
  assert.deepEqual(ambientOps, ['start']);
});

test('submitted group-chat turn advances through debounce and typing timers while on the title screen', async (t) => {
  let emitAgent;
  let startedCount = 0;
  let notifyDraft;
  const engine = {
    subscribeToDraft(handler) {
      notifyDraft = handler;
      handler({ type: 'draft.changed', text: '', revision: 0n });
      return { dispose() {} };
    },
    dispatch(action) {
      if (action.type === 'draft.replace') {
        notifyDraft?.({ type: 'draft.changed', text: action.text, revision: 1n });
      }
      if (action.type === 'prompt.submit') {
        const event = { type: 'prompt.submitted', text: action.text ?? '' };
        notifyDraft?.(event);
        return event;
      }
    },
  };
  const agents = {
    profiles: [{ id: 'codex', command: 'echo', args: [], input: 'stdin' }],
    ...fakeRoomReceipts(),
    recordUserTurn: fakeTurnRecorder(),
    start(_profile, _prompt, onEvent) {
      startedCount += 1;
      emitAgent = onEvent;
      return { dispose() {} };
    },
  };
  const speakCalls = [];
  const speech = {
    engines: ['say'],
    canInstallKokoro: false,
    speak(_id, text) {
      speakCalls.push(text);
      return Promise.resolve();
    },
  };

  const runtime = await launch(t, async () => ({
    engine,
    agents,
    speech,
    flybys: [],
    bunnySeed: 0,
  }));
  await runtime.settle();
  await runtime.press('\r');

  // Submit a group-chat prompt.
  await runtime.press('i');
  for (const ch of '@codex hello from cosmos') await runtime.press(ch);
  await runtime.press('\r');
  await runtime.settle();
  assert.equal(startedCount, 0, 'turn should still be in debounce before timers advance');

  // Immediately return to title before debounce completes.
  await runtime.press('\x0b');
  await runtime.press('\r');
  await runtime.press('y');
  assert.equal(runtime.model.screen, 'title');

  // Pulse while on title: VirtualScheduler must dispatch the pending turn.
  for (let i = 0; i < 8 && startedCount === 0; i += 1) {
    await runtime.pulse(0.5);
  }
  assert.equal(startedCount, 1, 'retained room scheduler must advance on title so generation starts');

  // Complete the agent reply while still on title; speech must stay suppressed.
  emitAgent({ type: 'agent.ended', response: 'reply generated while on title' });
  await runtime.settle();
  assert.equal(speakCalls.length, 0, 'speech must stay suppressed while on title');

  // Re-enter cosmos and confirm the completed reply is visible in saved state.
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');
  assert.equal(runtime.model.agentRun?.running, false);
  assert.match(runtime.model.flash?.text ?? '', /reply generated while on title/u);
});

test('modified Ctrl+C in cosmos does not bypass quit confirmation', async () => {
  const ctx = initDefaultContext();
  const app = createDeskApplication(ctx, { boot: async () => session() });
  const [boot, bootCmds] = app.init();
  const ready = await bootCmds[0](() => undefined, {});
  const [title] = app.update(ready, boot);
  const [cosmos] = app.update(enter, title);
  assert.equal(cosmos.screen, 'cosmos');

  for (const mod of [
    { key: 'c', ctrl: true, shift: true, alt: false },
    { key: 'c', ctrl: true, shift: false, alt: true },
  ]) {
    const [next, cmds] = app.update({ type: 'key', ...mod }, cosmos);
    assert.equal(cmds.length, 0, `modified Ctrl+C (${JSON.stringify(mod)}) must not emit direct quit()`);
    assert.equal(next.screen, 'cosmos');
  }
});
