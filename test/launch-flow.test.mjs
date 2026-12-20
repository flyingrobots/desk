import assert from 'node:assert/strict';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { createDeskApplication } from '../dist/desk-application.js';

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
