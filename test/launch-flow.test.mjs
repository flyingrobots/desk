import assert from 'node:assert/strict';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskLaunch } from '../dist/desk-launch.js';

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
  const runtime = await testRuntime(createDeskLaunch(ctx, boot), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(80, 24);
  return runtime;
}

test('launch shows the boot screen until Desk finishes starting', async () => {
  const ctx = initDefaultContext();
  let release;
  const pending = new Promise((resolve) => { release = resolve; });
  const app = createDeskLaunch(ctx, () => pending);
  const [boot, commands] = app.init();
  assert.equal(boot.screen, 'boot');
  const bootFrame = app.view(boot);
  assert.match(screenText(bootFrame), /Booting/u);
  assert.doesNotMatch(screenText(bootFrame), /Press Enter/u);
  const [stillBoot] = app.update(enter, boot);
  assert.equal(stillBoot.screen, 'boot');
  release(session());
  const ready = await commands[0](() => undefined, {});
  const [title] = app.update(ready, stillBoot);
  assert.equal(title.screen, 'title');
  assert.match(screenText(app.view(title)), /Press Enter/u);
});

test('Enter on the title screen opens cosmos', async (t) => {
  const runtime = await launch(t, async () => session());
  await runtime.settle();
  assert.equal(runtime.model.screen, 'title');
  assert.match(screenText(runtime.frame), /DESK/u);
  assert.match(screenText(runtime.frame), /Press Enter/u);
  await runtime.press('i');
  assert.equal(runtime.model.screen, 'title');
  await runtime.press('\r');
  assert.equal(runtime.model.screen, 'cosmos');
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
  assert.equal(runtime.model.cosmos.settings.open, true);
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
