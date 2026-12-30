import assert from 'node:assert/strict';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { drawSettings, initialSettings, settingsContext } from '../dist/ui/settings.js';
import { createDeskApp } from '../dist/desk-app.js';

const row = (frame, y) => frame.getRow(y).map(({ char }) => char).join('');

test('F2 slides in a left drawer while the starfield and FPS meter stay live', async (t) => {
  const ctx = initDefaultContext();
  const engine = { subscribeToDraft: () => ({ dispose() {} }) };
  const runtime = await testRuntime(createDeskApp(ctx, engine), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 30);
  assert.equal(runtime.model.settings.open, false);
  await runtime.press('\x1bOQ');
  assert.equal(runtime.model.settings.open, true);
  await runtime.pulse(0.125);
  assert.equal(runtime.frame.get(17, 0).char, '│');
  await runtime.pulse(0.125);
  assert.equal(runtime.frame.get(35, 0).char, '│');
  assert.match(row(runtime.frame, 0), /^ Settings/u);
  assert.ok(runtime.frame.getRow(0).every(({ bg }) => bg === '#242424'));
  const sky = runtime.model.starTime;
  const background = runtime.frame.getRow(15).slice(36);

  await runtime.press('~');
  for (let i = 0; i < 6; i++) await runtime.pulse(0.1);
  assert.ok(runtime.model.starTime > sky);
  assert.notDeepEqual(runtime.frame.getRow(15).slice(36), background);
  assert.ok(runtime.model.fps > 0);
  assert.match(row(runtime.frame, 0), /FPS [1-9]/u);
  assert.ok(runtime.frame.getRow(0).every(({ bg }) => bg === '#242424'));

  await runtime.press('\x10');
  await runtime.pulse(0.25);
  assert.match(row(runtime.frame, 0), /^ Settings.*FPS [1-9].*History Stream/u);
  await runtime.press('\x10');

  await runtime.press('\t');
  assert.equal(runtime.model.focus.active, 'main');
  assert.match(row(runtime.frame, 0), /^ Settings/u);
  await runtime.press('\t');
  await runtime.press('\x1b');
  await runtime.pulse(0.25);
  assert.equal(runtime.model.settings.open, false);
  assert.doesNotMatch(row(runtime.frame, 0), /Settings/u);
  assert.match(row(runtime.frame, 0), /FPS [1-9]/u);
  await runtime.press('~');
  assert.doesNotMatch(row(runtime.frame, 0), /FPS/u);
});

test('the settings drawer changes theme and cursor appearance', async (t) => {
  const ctx = initDefaultContext();
  const engine = { subscribeToDraft: () => ({ dispose() {} }) };
  const runtime = await testRuntime(createDeskApp(ctx, engine), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 30);
  await runtime.press('\x1bOQ');
  await runtime.pulse(0.25);
  await runtime.press('\r');
  assert.equal(runtime.model.settings.light, true);
  assert.equal(runtime.frame.get(99, 0).bg, '#fcf5f2');

  await runtime.press('\x1b[B');
  await runtime.press('\r');
  assert.equal(runtime.model.settings.cursor.blinkRate, 0.1);
  await runtime.press('\x1b[B');
  await runtime.press('\r');
  assert.equal(runtime.model.settings.cursor.shape, 'box');
  await runtime.press('\x1b[B');
  await runtime.press('\r');
  assert.equal(runtime.model.settings.cursor.effect, 'alpha ease-in');
});

test('settings glyphs use themed ink and continuous row backgrounds in both themes', () => {
  for (const light of [false, true]) {
    const ctx = settingsContext(initDefaultContext(), light);
    const screen = drawSettings(ctx, { ...initialSettings, light }, 42, 25, true);
    const checkText = (text, fg, bg) => {
      const y = Array.from({ length: screen.height }, (_, index) => index)
        .find((index) => row(screen, index).includes(text));
      assert.notEqual(y, undefined, text);
      const x = row(screen, y).indexOf(text);
      for (const cell of screen.getRow(y).slice(x, x + text.length)) {
        if (cell.char !== ' ') assert.equal(cell.fg, fg, text);
        assert.equal(cell.bg, bg, text);
      }
    };
    const overlay = ctx.surface('overlay');
    checkText('Cursor Appearance', ctx.ui('sectionHeader').hex, overlay.bg);
    checkText('Shell theme', overlay.hex, ctx.surface('muted').bg);
    checkText('Blink rate', overlay.hex, overlay.bg);
    checkText('0 is solid.', ctx.semantic('muted').hex, overlay.bg);
    checkText('0.0', ctx.semantic('accent').hex, overlay.bg);
  }
});

test('torus controls change distance, all three angles, mesh color and light color', async (t) => {
  const ctx = initDefaultContext();
  const engine = { subscribeToDraft: () => ({ dispose() {} }) };
  const runtime = await testRuntime(createDeskApp(ctx, engine), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 30);
  await runtime.press('\x1bOQ');
  await runtime.pulse(0.25);
  for (let i = 0; i < 4; i++) await runtime.press('\x1b[B');
  await runtime.pulse(2);
  const before = row(runtime.frame, 15).slice(36);
  await runtime.press('\x1b[C');
  assert.equal(runtime.model.settings.knot.distance, 5.0);
  assert.notEqual(row(runtime.frame, 15).slice(36), before);
  for (let i = 0; i < 5; i++) {
    await runtime.press('\x1b[B');
    await runtime.press('\x1b[C');
  }
  assert.deepEqual(runtime.model.settings.knot, {
    distance: 5.0, yaw: 35, pitch: 46, tilt: 15, meshColor: 'success', lightColor: 'success', glowColor: 'accent',
  });
  assert.match(row(runtime.frame, 29), /Light color.*success/u);
  await runtime.press('\x1b[D');
  assert.equal(runtime.model.settings.knot.lightColor, 'neutral');
  await runtime.press('\x1b[B');
  await runtime.press('\x1b[C');
  assert.equal(runtime.model.settings.knot.glowColor, 'warning');
});

test('the Display setting and tilde toggle the same FPS meter', async (t) => {
  const ctx = initDefaultContext();
  const engine = { subscribeToDraft: () => ({ dispose() {} }) };
  const runtime = await testRuntime(createDeskApp(ctx, engine), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 30);
  await runtime.press('\x1bOQ');
  await runtime.pulse(0.25);
  await runtime.press('\x1b[F');
  await runtime.press('\r');
  assert.equal(runtime.model.settings.fpsVisible, true);
  assert.match(row(runtime.frame, 0), /FPS/u);
  await runtime.press('~');
  assert.equal(runtime.model.settings.fpsVisible, false);
  assert.doesNotMatch(row(runtime.frame, 0), /FPS/u);
});

test('F2 Agents section lists room agents and per-agent model choices with no Local preview mode', async (t) => {
  const ctx = initDefaultContext();
  const engine = { subscribeToDraft: () => ({ dispose() {} }) };
  const profiles = [
    { id: 'codex', command: 'codex', args: ['-m', '{model}'], input: 'stdin', models: ['gpt-5', 'gpt-5-mini'] },
    { id: 'local', command: '', args: [], input: 'stdin', transport: 'openai', models: ['qwen-7b', 'llama-8b'] },
  ];
  const runtime = await testRuntime(createDeskApp(ctx, engine, undefined, {
    profiles,
    start() { return { dispose() {} }; },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 48);
  await runtime.press('\x1bOQ');
  await runtime.pulse(0.25);

  const allText = () => Array.from({ length: 48 }, (_, y) => row(runtime.frame, y)).join('\n');
  assert.doesNotMatch(allText(), /Local preview/u);
  assert.doesNotMatch(allText(), /Agent for new prompts/u);
  assert.match(allText(), /codex, local/u);
  assert.match(allText(), /@codex model/u);
  assert.match(allText(), /@local model/u);

  // Navigate down to @codex model (row 12) and @local model (row 13) and cycle both.
  for (let i = 0; i < 12; i += 1) await runtime.press('\x1b[B');
  await runtime.press('\x1b[C');
  assert.equal(runtime.model.settings.modelChoices?.get('codex'), 'gpt-5-mini');
  await runtime.press('\x1b[B');
  await runtime.press('\x1b[C');
  assert.equal(runtime.model.settings.modelChoices?.get('local'), 'llama-8b');
});
