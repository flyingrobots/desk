import assert from 'node:assert/strict';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { lowerWorkspace } from '../dist/ui/bijou-workspace.js';
import { cursorAlpha, defaultCursor } from '../dist/ui/cursor-appearance.js';
import { createDeskInputNormalizer, normalizeDeskKeys } from '../dist/ui/terminal-keys.js';

test('modified terminal Enter encodings insert a newline and preserve normal Enter', () => {
  assert.equal(normalizeDeskKeys('a\x1b[13;2ub\x1b[27;2;13~c\r'), 'a\x0fb\x0fc\r');
  assert.equal(normalizeDeskKeys('\x1b[112;5u\x1b[13u'), '\x10\r');
});

test('the terminal adapter reassembles split mouse packets without delaying Escape', () => {
  const normalize = createDeskInputNormalizer();
  assert.equal(normalize('j\x1b[<65;'), 'j');
  assert.equal(normalize('44;5'), '');
  assert.equal(normalize('M\x1b[<0;44;5M'), '\x1b[<65;44;5M\x1b[<0;44;5M');
  assert.equal(normalize('\x1b'), '\x1b');
});

test('the composer caps its visible rows while retaining a long draft and cursor', () => {
  const ctx = initDefaultContext();
  const draft = Array.from({ length: 900 }, (_, i) => `line ${i}`).join('\n');
  const screen = lowerWorkspace()(ctx, 30, 18, { draft }, draft.length);
  assert.equal(screen.get(0, 11).bg, ctx.surface('primary').bg);
  assert.equal(screen.get(0, 12).char, '>');
  assert.match(screen.getRow(17).map(({ char }) => char).join(''), /line 899▏/u);
});

test('the composer wraps whole words and splits only tokens wider than a row', () => {
  const ctx = initDefaultContext();
  const render = lowerWorkspace();
  const line = (screen, y) => screen.getRow(y).map(({ char }) => char).join('').trimEnd();
  const draft = 'hello galaxy';
  const wrapped = render(ctx, 11, 6, { draft }, draft.length);
  assert.equal(line(wrapped, 4), '> hello');
  assert.equal(line(wrapped, 5), '  galaxy▏');

  const fullWidth = 'hi abcdefghi';
  const middle = render(ctx, 11, 6, { draft: fullWidth }, 6);
  assert.equal(line(middle, 4), '> hi');
  assert.equal(line(middle, 5), '  abcdefghi');

  const long = 'abcdefghijklmnop';
  const split = render(ctx, 11, 6, { draft: long }, long.length);
  assert.equal(line(split, 4), '> abcdefghi');
  assert.equal(line(split, 5), '  jklmnop▏');

  const explicit = 'abcdefghi \nlast';
  const withNewline = render(ctx, 11, 6, { draft: explicit }, explicit.length);
  assert.equal(line(withNewline, 4), '> abcdefghi');
  assert.equal(line(withNewline, 5), '  last▏');

  const wide = 'four 世界';
  const graphemes = render(ctx, 10, 6, { draft: wide }, wide.length);
  assert.equal(line(graphemes, 4), '> four');
  assert.match(line(graphemes, 5), /^  世 ?界 ?▏$/u);
});

test('submit clears the prompt and the centered confirmation fades', async (t) => {
  const ctx = initDefaultContext();
  let updateDraft;
  const sent = [];
  const engine = {
    subscribeToDraft(handler) {
      updateDraft = handler;
      return { dispose() {} };
    },
    dispatch(command) {
      if (command.type === 'prompt.submit') {
        sent.push(command.text);
        return { type: 'prompt.submitted', text: command.text };
      }
      updateDraft({ type: 'draft.changed', text: command.text, revision: 1n });
    },
  };
  const runtime = await testRuntime(createDeskApp(ctx, engine), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(80, 24);
  await runtime.press('i');
  await runtime.press('A');
  await runtime.press(normalizeDeskKeys('\x1b[13;2u'));
  await runtime.press('B');
  assert.deepEqual(sent, []);
  assert.equal(runtime.model.text, 'A\nB');
  await runtime.press('\r');
  assert.deepEqual(sent, ['A\nB']);
  assert.equal(runtime.model.text, '');
  assert.equal(runtime.frame.get(39, 11).char, 'A');
  const ink = runtime.frame.get(39, 11).fg;
  await runtime.pulse(1.7);
  assert.notEqual(runtime.frame.get(39, 11).fg, ink);
  await runtime.pulse(0.8);
  assert.equal(runtime.model.flash, undefined);
});

test('cursor shapes and blink easing are distinct', () => {
  const ctx = initDefaultContext();
  const render = lowerWorkspace();
  const state = { draft: '' };
  const underline = render(ctx, 30, 8, state, 0, undefined, { ...defaultCursor, shape: 'underscore' });
  const box = render(ctx, 30, 8, state, 0, undefined, { ...defaultCursor, shape: 'box' });
  assert.equal(underline.get(2, 7).char, '▁');
  assert.notEqual(box.get(2, 7).bg, ctx.surface('secondary').bg);
  assert.equal(cursorAlpha(defaultCursor, 9), 1);
  assert.equal(cursorAlpha({ ...defaultCursor, blinkRate: 1, effect: 'alpha ease-in' }, 0), 0);
  assert.equal(cursorAlpha({ ...defaultCursor, blinkRate: 1, effect: 'alpha ease-out' }, 0), 1);
});
