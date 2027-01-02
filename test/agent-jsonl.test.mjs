import assert from 'node:assert/strict';
import { cli } from './agent-cli-fixture.mjs';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { parsePreparedBid } from '../dist/node-agents.js';
import { bidPromptWithContext, promptWithContext } from '../dist/node-chat.js';

async function run(t, output, required = false) {
  const { agents, history } = await cli(t, output);
  const events = [];
  const ended = await new Promise(resolve => agents.start(agents.profiles[0], 'Hello', event => {
    if (event.type === 'agent.ended') resolve(event);
    else events.push(event);
  }, undefined, required));
  return { events, ended, history: await history() };
}

test('speaker and bidder prompts request distinct JSONL records', () => {
  const chat = promptWithContext('Hi', [], 'local', undefined, false, '');
  assert.match(chat, /JSONL/u);
  assert.match(chat, /"type":"reply".*"display".*"spoken".*"subtitles"/u);
  assert.match(chat, /"type":"pass"/u);
  assert.match(chat, /before_reply.*immediate.*after_reply/u);
  assert.match(bidPromptWithContext([], 'local'), /"type":"bid".*"score".*"reply"/u);
});

test('a prepared bid carries exactly one bounded answer and a positive integer score', () => {
  assert.deepEqual(parsePreparedBid('{"type":"pass"}', 'local'), { pass: true, score: 0 });
  assert.deepEqual(parsePreparedBid('{"type":"bid","score":9,"reply":"Here."}', 'local'),
    { pass: false, score: 9, prepared: 'Here.' });
  assert.deepEqual(parsePreparedBid('{"score":8,"reply":"Legacy."}', 'local'),
    { pass: false, score: 8, prepared: 'Legacy.' });
  assert.ok(parsePreparedBid('{"type":"bid","score":8.5,"reply":"No."}', 'local').error);
  assert.ok(parsePreparedBid('{"type":"other","score":9,"reply":"No."}', 'local').error);
});

test('the real CLI reply projects only display to Desk and only spoken to speech', { timeout: 5000 }, async t => {
  const { agents, history } = await cli(t, [
    '{"type":"reply","display":"**Four.**","spoken":"Two plus two.","subtitles":"4"}',
    '{"type":"message","to":"agy","body":"private"}',
    '{"type":"reply","display":"Next.","spoken":"Next up!"}',
  ].join('\n'));
  const ctx = initDefaultContext();
  const engine = {
    subscribeToDraft(receive) { this.receive = receive; return { dispose() {} }; },
    dispatch(command) {
      if (command.type === 'prompt.submit') return { type: 'prompt.submitted', text: command.text };
      this.receive({ type: 'draft.changed', text: command.text, revision: 1n });
    },
  };
  const events = [];
  const speech = [];
  const finished = Promise.withResolvers();
  const runtime = await testRuntime(createDeskApp(ctx, engine, undefined, {
    ...agents,
    start(profile, prompt, emit, prior, required) {
      return agents.start(profile, prompt, event => {
        emit(event);
        if (event.type === 'agent.ended') finished.resolve(event);
        else events.push(event);
      }, prior, required);
    },
  }, undefined, {
    canInstallKokoro: false, engines: ['test'],
    async speak(_id, words) { speech.push(words); },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  for (const key of 'i@local Hello\r') await runtime.press(key);
  await runtime.pulse(3.5);
  const ended = await finished.promise;
  await runtime.settle();
  assert.equal(ended.error, undefined);
  assert.equal(runtime.model.flash.text, '[AI] local\n**Four.**\nNext.');
  assert.deepEqual(speech, ['Two plus two. Next up!']);
  assert.deepEqual(events.map(event => event.text), ['**Four.**', '\nNext.']);
  assert.doesNotMatch(JSON.stringify(events), /private|spoken|message/u);
  assert.equal(ended.subtitles, '4 Next up!');
  const saved = (await history()).at(-1);
  assert.equal(saved.text, '**Four.**\nNext.');
  assert.equal(saved.spoken, 'Two plus two. Next up!');
  assert.doesNotMatch(JSON.stringify(saved), /private/u);
});

test('a structured pass records a decline without output', async t => {
  const { events, ended, history } = await run(t, '{"type":"pass"}');
  assert.equal(ended.declined, true);
  assert.deepEqual(events, []);
  assert.equal(history.at(-1).disposition, 'declined');
});

test('structured display remains literal even if it contains a legacy action', async t => {
  const display = 'Notes.\n```desk-studio\n{"op":"synth.stop"}\n```';
  const { ended } = await run(t, JSON.stringify({ type: 'reply', display }));
  assert.equal(ended.response, display);
  assert.equal(ended.studioActions, null);
});

test('an invalid Studio configure using its type alias keeps the indexed refusal', async t => {
  const wire = 'Note\n```desk-studio\n{"type":"studio.configure","visible":true}\n```';
  const { events, ended } = await run(t, wire);
  assert.deepEqual(ended.studioRefusal, { index: 0, path: 'spec', code: 'invalid_field' });
  assert.equal(ended.response, 'Note');
  assert.deepEqual(events, []);
});

for (const [name, wire, expected] of [
  ['truncated frame', '{"type":"reply","display":"hidden"', /invalid.*JSONL/iu],
  ['invalid tail', '{"type":"reply","display":"hidden"}\n{"type":"unknown"}', /invalid.*JSONL/iu],
  ['mixed stream', 'Not a tool\n{"type":"tool","name":"test","args":{},"when":"immediate"}', /invalid.*JSONL/iu],
  ['legacy escape', 'DESK_CHAT_SEARCH {"query":"x"}\n{"type":"pass"}', /invalid.*JSONL/iu],
  ['trailing malformed search', 'DESK_CHAT_SEARCH {"query":"x"}{"type":"pass"}', /invalid.*search/iu],
  ['typed search escape', 'DESK_CHAT_SEARCH {"type":"tool","query":"x"}', /invalid.*search/iu],
  ['mixed Studio action', 'Note\n```desk-studio\n{"type":"tool","op":"synth.stop"}\n```', /invalid.*JSONL/iu],
  ['private frame before truncated fence', 'Note\n{"type":"message","to":"codex","body":"hidden"}\n```desk-studio\n{', /invalid.*JSONL/iu],
  ['ungranted tool', '{"type":"reply","display":"hidden"}\n{"type":"tool","name":"std-files","args":{},"when":"after_reply"}', /unavailable/iu],
  ['misplaced bid', '{"type":"bid","score":8,"reply":"hidden"}', /invalid.*JSONL/iu],
]) {
  test(name + ' cannot emit raw output, publish or reach legacy controls', async t => {
    const { events, ended, history } = await run(t, wire);
    assert.deepEqual(events, []);
    assert.match(ended.error ?? '', expected);
    assert.equal(ended.response, undefined);
    assert.deepEqual(history.map(entry => entry.role), ['user']);
  });
}

for (const [name, chunks, display] of [
  ['legacy word boundaries', ['hello', ' ', 'world'], 'hello world'],
  ['a fenced reply', ['`', '``jsonl\n', '{', '"type":"reply","display":"Hi 🌎."}\n', '```'], 'Hi 🌎.'],
  ['a split private frame', ['{', '"type":"message","body":"private"'], undefined],
  ['mixed input after a search', ['DESK_CHAT_SEARCH {"query":"x"}\n', '{"typ'], undefined],
]) {
  test('HTTP output keeps only public text for ' + name, async t => {
    const { agents } = await cli(t, '');
    const content = chunks.map(chunk =>
      'data: ' + JSON.stringify({ choices: [{ delta: { content: chunk } }] }) + '\n\n').join('');
    const provider = t.mock.method(globalThis, 'fetch', async () =>
      new Response(content + 'data: [DONE]\n\n', { headers: { 'content-type': 'text/event-stream' } }));
    const events = [];
    const profile = { ...agents.profiles[0], transport: 'openai', baseUrl: 'http://provider.invalid' };
    const ended = await new Promise(resolve => agents.start(profile, 'Hello', event => {
      if (event.type === 'agent.ended') resolve(event);
      else events.push(event);
    }));
    assert.equal(provider.mock.callCount(), 1);
    assert.equal(ended.response, display);
    assert.equal(events.map(event => event.text).join(''), display ?? '');
    assert.equal(Boolean(ended.error), display === undefined);
    assert.doesNotMatch(JSON.stringify(events), /private|jsonl|display/u);
  });
}

for (const [name, status, type, payload] of [
  ['HTTP error', 400, 'application/json', '{"error":"private"}'],
  ['broken envelope', 200, 'application/json', 'private'],
  ['broken SSE', 200, 'text/event-stream', 'data: private\n\n'],
]) {
  test(name + ' cannot quote rejected provider bytes in the public error', async t => {
    const { agents } = await cli(t, '');
    t.mock.method(globalThis, 'fetch', async () => new Response(payload, { status, headers: { 'content-type': type } }));
    const profile = { ...agents.profiles[0], transport: 'openai', baseUrl: 'http://provider.invalid' };
    const ended = await new Promise(resolve => agents.start(profile, 'Hello', event => {
      if (event.type === 'agent.ended') resolve(event);
    }));
    assert.ok(ended.error);
    assert.doesNotMatch(ended.error, /private/u);
    assert.equal(ended.response, undefined);
  });
}

test('a terminal stream marker cannot hide a late malformed or duplicate frame after a Studio request', async t => {
  const { agents } = await cli(t, '');
  const content = '```desk-studio\n{"op":"ambient.stop"}\n```';
  const frame = 'data: ' + JSON.stringify({ choices: [{ delta: { content } }] }) + '\n\n';
  const profile = { ...agents.profiles[0], transport: 'openai', baseUrl: 'http://provider.invalid' };
  for (const tail of ['data: broken\n\n', 'data: broken', 'data: [DONE]\n\n']) {
    await t.test(JSON.stringify(tail), async t => {
      t.mock.method(globalThis, 'fetch', async () => new Response(frame + 'data: [DONE]\n\n' + tail,
        { headers: { 'content-type': 'text/event-stream' } }));
      const ended = await new Promise(resolve => agents.start(profile, 'Cue', event => {
        if (event.type === 'agent.ended') resolve(event);
      }));
      assert.match(ended.error ?? '', /invalid|incomplete/iu);
      assert.equal(ended.studioActions, undefined);
      assert.equal(ended.response, undefined);
    });
  }
});

test('interrupting an immediate Studio request before completion publishes no plan or speech', async t => {
  const { agents } = await cli(t, '');
  const waiting = Promise.withResolvers();
  const release = Promise.withResolvers();
  const first = '{"type":"tool","name":"studio","args":{"actions":[{"op":"ambient.stop"}]},"when":"immediate"}';
  const frame = content => Buffer.from('data: ' + JSON.stringify({ choices: [{ delta: { content } }] }) + '\n\n');
  let sent = false;
  const body = new ReadableStream({
    async pull(controller) {
      if (!sent) {
        sent = true;
        controller.enqueue(frame(first));
      } else {
        waiting.resolve();
        await release.promise;
        controller.enqueue(frame('\n{"type":"reply","display":"Ready."}'));
        controller.enqueue(Buffer.from('data: [DONE]\n\n'));
        controller.close();
      }
    },
  }, { highWaterMark: 0 });
  t.mock.method(globalThis, 'fetch', async () => new Response(body, { headers: { 'content-type': 'text/event-stream' } }));
  const profile = { ...agents.profiles[0], transport: 'openai', baseUrl: 'http://provider.invalid' };
  const events = [];
  const run = agents.start(profile, 'Cue', event => events.push(event));
  await waiting.promise;
  assert.deepEqual(events, []);
  run.dispose();
  release.resolve();
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(events, [{ type: 'agent.ended', error: 'Stopped' }]);
  t.diagnostic(JSON.stringify({ label: 'interrupted after immediate prefix', dispatch: [], speech: [], terminal: 'Stopped' }));
});
