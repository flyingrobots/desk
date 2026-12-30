import assert from 'node:assert/strict';
import { appendFile, mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { mousePress, mouseWheel, testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { DESK_CHARCOAL } from '../dist/ui/desk-theme.js';
import { readParleyHistory } from '../dist/parley-history.js';

const rowText = (frame, row) => frame.getRow(row).map(({ char }) => char).join('');
const entry = (event) => JSON.stringify({ event, _schema: { id: event, version: '1.0.0' } });
const record = (number) => ({ key: String(number), title: `record-${number}`, details: entry(`record-${number}`) });

test('reads newest complete records across history segments and sees subsequent appends', async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-history-test-'));
  const previous = process.env.PARLEY_VOUS_HISTORY;
  t.after(async () => {
    if (previous === undefined) delete process.env.PARLEY_VOUS_HISTORY;
    else process.env.PARLEY_VOUS_HISTORY = previous;
    await rm(root, { recursive: true, force: true });
  });
  process.env.PARLEY_VOUS_HISTORY = join(root, 'missing');
  assert.deepEqual(await readParleyHistory(), { status: 'missing' });
  process.env.PARLEY_VOUS_HISTORY = root;
  const older = join(root, '2026-12-15.jsonl');
  const newer = join(root, '2026-12-16.jsonl');
  await writeFile(older, `${entry('older')}\ninvalid\n`);
  await writeFile(newer, `${entry('committed')}\n${entry('partial')}`);
  const first = await readParleyHistory();
  assert.deepEqual(first.records.map(({ title }) => title), ['committed', 'older']);

  await appendFile(newer, '\n{"event":"exact","integer":9007199254740993,"producer":{"tool":"desk","v":"0.1.0","hostname":"test"}}\n');
  const next = await readParleyHistory();
  assert.deepEqual(next.records.map(({ title }) => title), ['exact · desk', 'partial', 'committed', 'older']);
  assert.equal(next.records[2].key, first.records[0].key);
  assert.match(next.records[0].details, /9007199254740993/u);

  const state = process.env.XDG_STATE_HOME;
  t.after(() => {
    if (state === undefined) delete process.env.XDG_STATE_HOME;
    else process.env.XDG_STATE_HOME = state;
  });
  process.env.XDG_STATE_HOME = root;
  process.env.PARLEY_VOUS_HISTORY = 'off';
  const fallback = join(root, 'parley-vous', 'history');
  await mkdir(fallback, { recursive: true });
  await writeFile(join(fallback, '2026-12-16.jsonl'), entry('enabled') + '\n');
  assert.equal((await readParleyHistory()).records[0].title, 'enabled');
});

test('preserves legacy top-level tool and trims empty or whitespace tool values before falling back to producer.tool', async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-history-tool-test-'));
  const previous = process.env.PARLEY_VOUS_HISTORY;
  t.after(async () => {
    if (previous === undefined) delete process.env.PARLEY_VOUS_HISTORY;
    else process.env.PARLEY_VOUS_HISTORY = previous;
    await rm(root, { recursive: true, force: true });
  });
  process.env.PARLEY_VOUS_HISTORY = root;
  const lines = [
    JSON.stringify({ event: 'legacy-top', tool: 'legacy-desk' }),
    JSON.stringify({ event: 'top-wins', tool: 'legacy-desk', producer: { tool: 'desk', v: '0.1.0', hostname: 'test' } }),
    JSON.stringify({ event: 'empty-top', tool: '', producer: { tool: 'desk', v: '0.1.0', hostname: 'test' } }),
    JSON.stringify({ event: 'ws-top', tool: '   ', producer: { tool: ' desk ', v: '0.1.0', hostname: 'test' } }),
    JSON.stringify({ event: 'ws-only', tool: '   ', producer: { tool: '   ', v: '0.1.0', hostname: 'test' } }),
  ];
  await writeFile(join(root, '2026-12-16.jsonl'), `${lines.join('\n')}\n`);
  const snapshot = await readParleyHistory();
  assert.equal(snapshot.status, 'ready');
  assert.deepEqual(snapshot.records.map(({ title }) => title), [
    'ws-only',
    'ws-top · desk',
    'empty-top · desk',
    'top-wins · legacy-desk',
    'legacy-top · legacy-desk',
  ]);
});

test('animates the history panel beside the editor and keeps older records anchored during live updates', async (t) => {
  const ctx = initDefaultContext();
  const engine = { subscribeToDraft: () => ({ dispose() {} }) };
  let records = Array.from({ length: 12 }, (_, index) => record(index));
  const runtime = await testRuntime(createDeskApp(ctx, engine, async () => ({ status: 'ready', records })), {
    ctx, width: 100, height: 24, pulseFps: false,
  });
  t.after(() => runtime.teardown());

  await runtime.resize(100, 24);
  await runtime.press('\x10');
  assert.equal(runtime.model.palette, undefined);
  assert.equal(runtime.model.history.open, true);
  await runtime.press('\x1b[15~');
  assert.ok(runtime.model.palette);
  for (const key of 'parley') await runtime.press(key);
  await runtime.press('\r');
  await runtime.settle();
  await runtime.pulse(0.125);
  assert.equal(runtime.frame.get(75, 0).char, '│');
  await runtime.pulse(0.125);
  assert.equal(runtime.frame.get(50, 0).char, '│');
  assert.match(rowText(runtime.frame, 1), /Records/u);
  assert.match(rowText(runtime.frame, 4), /record-0/u);

  assert.equal(runtime.frame.get(52, 3).char, '┌');
  assert.equal(runtime.frame.get(98, 8).char, '┘');
  await runtime.press('j');
  assert.equal(runtime.frame.get(52, 3).char, ' ');
  assert.equal(runtime.frame.get(52, 10).char, '┌');
  assert.match(rowText(runtime.frame, 11), /record-1/u);
  await runtime.step(mouseWheel('down', 20, 10));
  assert.match(rowText(runtime.frame, 4), /record-1/u);
  assert.equal(runtime.frame.get(52, 3).char, '┌');
  await runtime.step(mouseWheel('down', 20, 10));
  assert.match(rowText(runtime.frame, 4), /record-2/u);
  assert.equal(runtime.model.history.selected, 1);
  assert.equal(runtime.frame.get(52, 3).char, ' ');
  await runtime.resize(100, 25);
  assert.match(rowText(runtime.frame, 4), /record-2/u);
  await runtime.resize(100, 24);
  await runtime.step(mouseWheel('up', 20, 10));
  await runtime.step(mouseWheel('up', 20, 10));
  assert.equal(runtime.frame.get(52, 10).char, '┌');
  await runtime.press('j');
  assert.equal(runtime.frame.get(52, 17).char, '┌');
  assert.match(rowText(runtime.frame, 18), /record-2/u);
  const payload = rowText(runtime.frame, 19);
  await runtime.press('l');
  assert.notEqual(rowText(runtime.frame, 19).slice(53, 98), payload.slice(53, 98));
  await runtime.press('\x1b[D');
  assert.equal(rowText(runtime.frame, 19).slice(53, 98), payload.slice(53, 98));

  records = [record(12), ...records];
  await runtime.pulse(0.75);
  await runtime.settle();
  assert.match(rowText(runtime.frame, 18), /record-2/u);
  assert.equal(runtime.frame.get(52, 17).char, '┌');

  await runtime.step(mousePress('left', 80, 11));
  assert.equal(runtime.frame.get(52, 10).char, '┌');
  await runtime.press('k');
  assert.equal(runtime.frame.get(52, 3).char, '┌');
  await runtime.press('\x1b[F');
  assert.match(rowText(runtime.frame, 18), /record-11/u);
  assert.equal(runtime.frame.get(52, 22).char, '└');
  await runtime.press('\x1b[H');
  assert.match(rowText(runtime.frame, 4), /record-12/u);
  await runtime.step(mouseWheel('down', 20, 10));
  const firstVisible = rowText(runtime.frame, 4).match(/record-\d+/u)[0];
  records = [record(13), ...records];
  await runtime.pulse(0.75);
  await runtime.settle();
  assert.match(rowText(runtime.frame, 4), new RegExp(firstVisible, 'u'));
  assert.equal(records[runtime.model.history.selected].key, '12');

  await runtime.press('\t');
  await runtime.press('i');
  await runtime.pulse(0.25);
  assert.equal(runtime.frame.get(49, 22).bg, DESK_CHARCOAL.surface.secondary.bg);
  assert.equal(runtime.frame.get(50, 23).char, '│');
  await runtime.press('\x1b');
  await runtime.press('\t');
  await runtime.press('\x1b');
  await runtime.pulse(0.25);
  assert.doesNotMatch(rowText(runtime.frame, 1), /Records/u);
  await runtime.press('i');
  await runtime.pulse(0.25);
  assert.equal(runtime.frame.get(99, 22).bg, DESK_CHARCOAL.surface.secondary.bg);
});

test('Enter opens one exact JSON record and routes scrolling to it until Escape', async (t) => {
  const ctx = initDefaultContext();
  const engine = { subscribeToDraft: () => ({ dispose() {} }) };
  const details = '{"number":9007199254740993,"nested":{"empty":[],"raw":"[,]"},"values":['
    + Array.from({ length: 40 }, (_, index) => index).join(',') + '],"last":"end"}';
  let entries = [
    record(0), { key: 'tick', title: 'desk.echo.tick · #4', details },
    ...Array.from({ length: 7 }, (_, index) => record(index + 2)),
  ];
  const runtime = await testRuntime(createDeskApp(ctx, engine, async () => ({ status: 'ready', records: entries })), {
    ctx, width: 100, height: 24, pulseFps: false,
  });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  await runtime.press('\x10');
  await runtime.settle();
  await runtime.pulse(0.3);
  await runtime.press('j');
  await runtime.step(mouseWheel('down', 80, 10));
  await runtime.press('\r');
  assert.match(rowText(runtime.frame, 1), /desk.echo.tick · #4/u);
  assert.equal(runtime.frame.get(52, 3).char, '┌');
  assert.equal(runtime.frame.get(52, 23).char, '└');
  assert.match(rowText(runtime.frame, 5), /"number": 9007199254740993,/u);
  assert.match(rowText(runtime.frame, 7), /    "empty": \[\],/u);
  assert.match(rowText(runtime.frame, 8), /"raw": "\[[,]\]"/u);

  await runtime.step(mouseWheel('down', 80, 10));
  assert.equal(runtime.model.history.offset, 1);
  assert.equal(runtime.model.history.selected, 1);
  assert.match(rowText(runtime.frame, 4), /"number": 9007199254740993,/u);
  await runtime.press('\x1b[6~');
  assert.ok(runtime.model.history.detail.top > 1);
  await runtime.press('\x1b[F');
  assert.match(rowText(runtime.frame, 21), /"last": "end"/u);
  await runtime.step(mousePress('left', 80, 11));
  assert.equal(runtime.model.history.selected, 1);

  entries = [record(10), ...entries];
  await runtime.pulse(0.75);
  await runtime.settle();
  assert.equal(runtime.model.history.offset, 1);
  await runtime.press('\x1b');
  assert.equal(runtime.model.history.detail, undefined);
  assert.equal(runtime.model.history.offset, 2);
  assert.match(rowText(runtime.frame, 4), /desk.echo.tick · #4/u);
  assert.equal(runtime.frame.get(52, 3).char, '┌');
});

test('Tab cycles focus without closing history detail, the composer, or shell overlays', async (t) => {
  const ctx = initDefaultContext();
  let onDraft;
  const engine = {
    subscribeToDraft(handler) {
      onDraft = handler;
      return { dispose() {} };
    },
    dispatch(command) {
      if (command.type === 'draft.replace') onDraft({ ...command, type: 'draft.changed', revision: 1n });
    },
  };
  const records = [record(0), record(1)];
  const runtime = await testRuntime(createDeskApp(ctx, engine, async () => ({ status: 'ready', records })), {
    ctx, width: 100, height: 24, pulseFps: false,
  });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  await runtime.press('i');
  await runtime.press('A');
  await runtime.press('\x10');
  await runtime.settle();
  await runtime.pulse(0.3);
  assert.equal(runtime.model.focus.active, 'history');
  await runtime.press('\r');
  const detail = runtime.model.history.detail;
  assert.ok(detail);

  await runtime.press('\t');
  assert.equal(runtime.model.focus.active, 'main');
  assert.match(rowText(runtime.frame, 1), /record-0/u);
  await runtime.press('B');
  assert.equal(runtime.model.text, 'AB');
  assert.equal(runtime.model.history.detail, detail);
  await runtime.press('\t');
  assert.equal(runtime.model.focus.active, 'history');

  await runtime.press('\x1b[15~');
  assert.equal(runtime.model.focus.active, 'palette');
  await runtime.press('\x1b[Z');
  assert.equal(runtime.model.focus.active, 'main');
  assert.ok(runtime.model.palette);
  await runtime.press('\t');
  assert.equal(runtime.model.focus.active, 'palette');
  await runtime.press('\x1b');
  assert.equal(runtime.model.focus.active, 'history');

  await runtime.press('\x1bOQ');
  assert.equal(runtime.model.focus.active, 'settings');
  await runtime.press('\t');
  assert.equal(runtime.model.focus.active, 'history');
  assert.equal(runtime.model.settings.open, true);
  await runtime.press('\x1b[Z');
  assert.equal(runtime.model.focus.active, 'settings');
  await runtime.press('\x1b');
  assert.equal(runtime.model.focus.active, 'history');
  await runtime.press('\x10');
  assert.equal(runtime.model.focus.active, 'main');
  assert.equal(runtime.model.history.open, false);
  assert.equal(runtime.model.text, 'AB');
});

test('the bottom Chat control opens a drawer with the reusable scrollable log', async (t) => {
  const ctx = { ...initDefaultContext(), mode: 'interactive' };
  const engine = { subscribeToDraft: () => ({ dispose() {} }) };
  const records = Array.from({ length: 8 }, (_, index) => ({
    key: String(index), title: `Message ${index}`, details: `**Chat body ${index}**\n\n- A list item\n\n${'Follow-up paragraph.\n\n'.repeat(12)}Last formatted line.`, format: 'markdown',
  }));
  const runtime = await testRuntime(createDeskApp(ctx, engine, undefined, undefined, undefined, undefined, 0,
    async () => ({ status: 'ready', records })), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 38);
  assert.match(rowText(runtime.frame, 37), /Chat/u);
  await runtime.step(mousePress('left', 3, 37));
  await runtime.pulse(0.25);
  assert.equal(runtime.model.focus.active, 'chat');
  assert.match(rowText(runtime.frame, 20), /Chat log/u);
  assert.match(rowText(runtime.frame, 25), /Chat body 0/u);
  assert.doesNotMatch(rowText(runtime.frame, 25), /\*\*/u);
  await runtime.press('\x1b[B');
  assert.equal(runtime.model.chat.selected, 1);
  await runtime.press('\r');
  assert.match(rowText(runtime.frame, 24), /Chat body 1/u);
  assert.doesNotMatch(rowText(runtime.frame, 24), /\*\*/u);
  await runtime.press('\x1b[F');
  assert.ok(Array.from({ length: 38 }, (_, row) => rowText(runtime.frame, row)).some((row) => row.includes('Last formatted line.')));
  await runtime.press('\x1b');
  await runtime.press('i');
  assert.equal(runtime.model.focus.active, 'main');
  assert.equal(runtime.frame.get(0, 18).char, ':');
});
