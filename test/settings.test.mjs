import assert from 'node:assert/strict';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { parseKey, testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { createSettingsView } from '../dist/ui/settings.js';

test('opens Bijou settings with F2 and dismisses it with Escape', () => {
  const settings = createSettingsView(initDefaultContext(), () => {});
  const [initial] = settings.init();
  assert.equal(initial.settingsOpen, false);
  const [opened] = settings.update(parseKey('\x1bOQ'), initial);
  assert.equal(opened.settingsOpen, true);
  const [closed] = settings.update(parseKey('\x1b'), opened);
  assert.equal(closed.settingsOpen, false);
});

test('the settings drawer changes cursor blink rate, shape and effect', async (t) => {
  const ctx = initDefaultContext();
  const engine = { subscribeToDraft: () => ({ dispose() {} }) };
  const runtime = await testRuntime(createDeskApp(ctx, engine), { ctx, pulseFps: false, drainTimers: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 30);
  await runtime.press('\x1bOQ');
  await runtime.press('\x1b[B');
  await runtime.press('\r');
  assert.equal(runtime.model.settings.pageModels.workspace.blinkRate, 0.1);
  await runtime.press('\x1b[B');
  await runtime.press('\r');
  assert.equal(runtime.model.settings.pageModels.workspace.shape, 'box');
  await runtime.press('\x1b[B');
  await runtime.press('\r');
  assert.equal(runtime.model.settings.pageModels.workspace.effect, 'alpha ease-in');
});
