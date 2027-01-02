import { fakeRoomReceipts, fakeTurnRecorder, pulseRoom } from './turn-recorder.mjs';
import assert from 'node:assert/strict';
import test from 'node:test';
import { plainSpeech, splitAgentReply } from '../dist/agent-reply.js';
import { createSurface } from '@flyingrobots/bijou';
import { drawPromptFlash } from '../dist/ui/prompt-flash.js';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { lowerWorkspace } from '../dist/ui/bijou-workspace.js';
import { cursorAlpha, defaultCursor } from '../dist/ui/cursor-appearance.js';
import { createDeskInputNormalizer, createDeskPasteReader, normalizeDeskKeys } from '../dist/ui/terminal-keys.js';

test('modified terminal Enter encodings insert a newline and preserve normal Enter', () => {
  assert.equal(normalizeDeskKeys('a\x1b[13;2ub\x1b[27;2;13~c\r'), 'a\x0fb\x0fc\r');
  assert.equal(normalizeDeskKeys('\x1b[112;5u\x1b[13u'), '\x10\r');
  assert.equal(normalizeDeskKeys('\x1b[96;2u\x1b[27;2;96~'), '~~');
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
  assert.equal(screen.get(0, 9).bg, ctx.surface('primary').bg);
  assert.equal(screen.get(0, 11).char, ':');
  assert.match(screen.getRow(16).map(({ char }) => char).join(''), /line 899▏/u);
});

test('the composer wraps whole words and splits only tokens wider than a row', () => {
  const ctx = initDefaultContext();
  const render = lowerWorkspace();
  const line = (screen, y) => screen.getRow(y).map(({ char }) => char).join('').trimEnd();
  const draft = 'hello galaxy';
  const wrapped = render(ctx, 12, 6, { draft }, draft.length);
  assert.equal(line(wrapped, 3), ':: hello');
  assert.equal(line(wrapped, 4), '   galaxy▏');

  const fullWidth = 'hi abcdefghi';
  const middle = render(ctx, 12, 6, { draft: fullWidth }, 6);
  assert.equal(line(middle, 3), ':: hi');
  assert.equal(line(middle, 4), '   abcdefghi');

  const long = 'abcdefghijklmnop';
  const split = render(ctx, 12, 6, { draft: long }, long.length);
  assert.equal(line(split, 3), ':: abcdefghi');
  assert.equal(line(split, 4), '   jklmnop▏');

  const explicit = 'abcdefghi \nlast';
  const withNewline = render(ctx, 12, 6, { draft: explicit }, explicit.length);
  assert.equal(line(withNewline, 3), ':: abcdefghi');
  assert.equal(line(withNewline, 4), '   last▏');

  const wide = 'four 世界';
  const graphemes = render(ctx, 11, 6, { draft: wide }, wide.length);
  assert.equal(line(graphemes, 3), ':: four');
  assert.match(line(graphemes, 4), /^   世 ?界 ?▏$/u);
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
        sent.push(command);
        return { type: 'prompt.submitted', text: command.text };
      }
      updateDraft({ type: 'draft.changed', text: command.text, revision: 1n, basis: 'observed:' + command.text });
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
  assert.deepEqual(sent, [{ type: 'prompt.submit', text: 'A\nB', basis: 'observed:A\nB', clearDraft: true }]);
  assert.equal(runtime.model.text, '');
  assert.equal(runtime.frame.get(39, 11).char, 'A');
  const fill = runtime.frame.get(39, 11).bg;
  for (const [x, y] of [[39, 10], [38, 11], [40, 11], [39, 13]]) {
    const padding = runtime.frame.get(x, y);
    assert.equal(padding.char, ' ');
    assert.equal(padding.bg, fill);
  }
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
  assert.equal(underline.get(3, 6).char, '▁');
  assert.notEqual(box.get(3, 6).bg, ctx.surface('secondary').bg);
  assert.equal(cursorAlpha(defaultCursor, 9), 1);
  assert.equal(cursorAlpha({ ...defaultCursor, blinkRate: 1, effect: 'alpha ease-in' }, 0), 0);
  assert.equal(cursorAlpha({ ...defaultCursor, blinkRate: 1, effect: 'alpha ease-out' }, 0), 1);
});

test('the padded composer slides up and reverses smoothly on dismissal', async (t) => {
  const ctx = initDefaultContext();
  const engine = { subscribeToDraft: () => ({ dispose() {} }) };
  const runtime = await testRuntime(createDeskApp(ctx, engine), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(80, 24);
  const bottom = () => runtime.frame.get(0, 22).bg;
  const sky = bottom();

  await runtime.press('i');
  assert.equal(bottom(), sky);
  await runtime.pulse(0.125);
  assert.notEqual(bottom(), sky);
  assert.equal(runtime.frame.get(0, 21).bg, sky);
  await runtime.pulse(0.125);
  assert.equal(runtime.frame.get(0, 21).char, ':');
  assert.equal(runtime.frame.get(1, 21).char, ':');

  await runtime.press('\x1b');
  assert.notEqual(bottom(), sky);
  await runtime.pulse(0.125);
  assert.notEqual(bottom(), sky);
  assert.equal(runtime.frame.get(0, 21).bg, sky);
  await runtime.pulse(0.125);
  assert.equal(bottom(), sky);
});

test('subtitle playback can reach the final page in a short caption area', () => {
  const ctx = initDefaultContext();
  const screen = createSurface(22, 12);
  const text = 'First\nSecond\nThird\nFourth\nFifth\nLast line';
  const render = (progress) => {
    drawPromptFlash(ctx, screen, text, 0, 8, 12, progress);
    return Array.from({ length: 4 }, (_, row) => screen.getRow(row + 8).map(({ char }) => char).join('')).join('\n');
  };
  assert.match(render(0), /First/u);
  assert.doesNotMatch(render(0), /Last line/u);
  assert.match(render(0.6), /Third/u);
  assert.match(render(1), /Last line/u);
});

test('Bijou renders Markdown captions while speech has a separate plain-text channel', () => {
  const ctx = { ...initDefaultContext(), mode: 'interactive' };
  const screen = createSurface(50, 12);
  const reply = splitAgentReply('**150** stars\n---DESK SPEECH---\nOne fifty stars.');
  assert.equal(reply.spoken, 'One fifty stars.');
  assert.equal(plainSpeech('**Bright** [star](https://example.com)'), 'Bright star');
  drawPromptFlash(ctx, screen, reply.display, 0, 7, 12, 0, undefined, 'success');
  const rows = Array.from({ length: 5 }, (_, index) => screen.getRow(7 + index).map(({ char }) => char).join(''));
  assert.match(rows.join('\n'), /150 stars/u);
  assert.doesNotMatch(rows.join('\n'), /\*\*|One fifty/u);
});

test('split bracketed paste enters a multiline draft without sending it', async (t) => {
  const ctx = initDefaultContext();
  const commands = [];
  let publishDraft;
  let publishPaste;
  const engine = {
    subscribeToDraft(receive) {
      publishDraft = receive;
      return { dispose() {} };
    },
    dispatch(command) {
      commands.push(command);
      if (command.type === 'draft.replace') publishDraft({ type: 'draft.changed', text: command.text, revision: 1n });
    },
  };
  const runtime = await testRuntime(createDeskApp(ctx, engine, undefined, undefined, undefined, undefined, 0, undefined,
    (receive) => {
      publishPaste = receive;
      return { dispose() {} };
    }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  const keys = [];
  const reader = createDeskPasteReader((text) => keys.push(text), publishPaste);
  t.after(() => reader.dispose());
  const lines = Array.from({ length: 114 }, (_, index) => `line ${index}`);
  reader.write('\x1b');
  reader.write('[20');
  reader.write('0~' + lines.slice(0, 57).join('\r\n') + '\r');
  reader.write('\n' + lines.slice(57).join('\r\n') + '\x1b[2');
  reader.write('01~');
  await runtime.settle();
  assert.deepEqual(keys, []);
  assert.equal(runtime.model.text, lines.join('\n'));
  assert.equal(runtime.model.typingAgent, undefined);
  assert.deepEqual(commands.map(({ type }) => type), ['draft.replace']);
  reader.write('\r');
  assert.deepEqual(keys, ['\r']);
});

test('Ctrl+X aborts speech and cancels pending debounced or typing turns', async (t) => {
  const ctx = initDefaultContext();
  let publishDraft;
  let emitAgent;
  let signal;
  let starts = 0;
  const engine = {
    subscribeToDraft(receive) {
      publishDraft = receive;
      return { dispose() {} };
    },
    dispatch(command) {
      if (command.type === 'draft.replace') publishDraft({ type: 'draft.changed', text: command.text, revision: 1n });
      else return { type: 'prompt.submitted', text: command.text };
    },
  };
  const agents = {
    profiles: ['codex', 'agy'].map((id) => ({ id, command: id, args: [], input: 'stdin' })),
    ...fakeRoomReceipts(),
    recordUserTurn: fakeTurnRecorder(),
    defaultAgent: 'codex',
    start(_profile, _prompt, emit) {
      starts += 1;
      emitAgent = emit;
      return { dispose() {} };
    },
  };
  const speech = {
    engines: ['test'], canInstallKokoro: false,
    speak(_source, text, _engine, cancellation, _level, caption) {
      signal = cancellation;
      caption(text);
      return new Promise((resolve) => signal.addEventListener('abort', resolve, { once: true }));
    },
  };
  const runtime = await testRuntime(createDeskApp(ctx, engine, undefined, agents, undefined, speech),
    { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.press('i');
  await runtime.press('a');
  await runtime.press('\r');
  await pulseRoom(runtime, 4.5);
  emitAgent({ type: 'agent.ended', response: 'Speaking.' });
  await runtime.settle();
  assert.ok(signal);
  assert.equal(signal.aborted, false);
  await runtime.press('\x18');
  assert.equal(signal.aborted, true);
  await runtime.press('i');
  await runtime.press('b');
  await runtime.press('\r');
  await runtime.press('\x18');
  emitAgent({ type: 'agent.ended', response: 'Late reply.' });
  await pulseRoom(runtime, 5);
  assert.equal(runtime.model.flash, undefined);
  assert.equal(starts, 1);
});

test('burst input uses the latest accepted draft while publications are queued', () => {
  let publish;
  let revision = 0n;
  const engine = {
    subscribeToDraft(handler) {
      publish = handler;
      return { dispose() {} };
    },
    dispatch(command) {
      assert.equal(command.basis, revision ? String(revision) : undefined);
      revision++;
      publish({ type: 'draft.changed', text: command.text, revision, basis: String(revision) });
    },
  };
  const app = createDeskApp(initDefaultContext(), engine);
  const [initial, commands] = app.init();
  const pending = [];
  const subscription = commands[0](event => pending.push(event));
  let model = initial;
  for (const text of ['i', ' want ', 'music']) {
    const [next, effects] = app.update({ type: 'terminal.paste', text }, model);
    model = next;
    for (const effect of effects) effect(event => pending.push(event));
  }
  for (const event of pending) [model] = app.update(event, model);
  subscription.dispose();
  assert.equal(model.text, 'i want music');
  assert.equal(model.cursor, model.text.length);
});
