import assert from 'node:assert/strict';
import test from 'node:test';
import { parseAgentTurn } from '../dist/agent-protocol.js';
import { routeAgentTurn } from '../dist/node-pure-tools.js';

const line = record => JSON.stringify(record);
const wire = (...records) => records.map(line).join('\n');
const reply = { type: 'reply', display: 'A **test**.', spoken: 'It works.', subtitles: 'Test.' };
const tool = (name, when) => ({ type: 'tool', name, args: { input: [1, { flag: true }] }, when });

test('ordered JSONL preserves distinct display, speech, tool arguments and inert routing data', () => {
  const records = [
    reply, tool('check', 'immediate'), { type: 'context', lookback: 5, query: { agent: 'codex', contains: 'ambyte' } },
    { type: 'context', op: 'eject', ids: ['m1'], label: 'Intro' },
    { type: 'context', op: 'fetch', handle: 'p1', purpose: 'Find source' },
    { type: 'context', op: 'pin', ids: ['m2'], turns: 2 },
    { type: 'message', to: 'codex', body: 'Private' }, { type: 'handoff', to: 'agy', reason: 'Next' },
  ];
  const stream = '\n```jsonl\r\n' + records.map(line).join('\r\n \r\n') + '\r\n```\n';
  assert.deepEqual(parseAgentTurn(stream), records);
  assert.deepEqual(parseAgentTurn('{"type":"pass"}'), [{ type: 'pass' }]);
  const bid = { type: 'bid', score: 10, reply: 'a'.repeat(4096) };
  assert.deepEqual(parseAgentTurn(line(bid)), [bid]);
});

for (const [name, stream] of [
  ['unknown tag', '{"type":"studio"}'],
  ['unknown field', line({ ...reply, action: 'use' })],
  ['wrong spoken type', line({ ...reply, spoken: 1 })],
  ['empty display', line({ ...reply, display: '  ' })],
  ['bad subtitles', line({ ...reply, subtitles: [] })],
  ['unknown timing', line(tool('check', 'later'))],
  ['array arguments', line({ ...tool('check', 'immediate'), args: [] })],
  ['bad name', line(tool('/unsafe', 'immediate'))],
  ['excessive nesting', line({ ...tool('check', 'immediate'), args: { x: 'x' } }).replace('"x":"x"', '"x":' + '['.repeat(64) + ']'.repeat(64))],
  ['overflowing number', '{"type":"tool","name":"check","args":{"n":1e999},"when":"immediate"}'],
  ['empty message', '{"type":"message","to":"agy","body":""}'],
  ['target syntax', '{"type":"handoff","to":"*","reason":"Next"}'],
  ['unbounded lookback', '{"type":"context","lookback":100000}'],
  ['bad query', '{"type":"context","query":{"agent":[]}}'],
  ['invalid handle', '{"type":"context","op":"fetch","handle":"","purpose":"Why"}'],
  ['empty pass with fields', '{"type":"pass","score":7}'],
  ['reply plus pass', wire(reply, { type: 'pass' })],
  ['multiple dispositions', wire({ type: 'pass' }, { type: 'pass' })],
  ['fractional bid', '{"type":"bid","score":2.5,"reply":"No"}'],
  ['bid without answer', '{"type":"bid","score":8}'],
  ['oversized answer', line({ type: 'bid', score: 10, reply: 'a'.repeat(4097) })],
  ['mixed prefix', 'prose\n' + line(reply)],
  ['mixed array', 'prose\n[' + line(reply) + ']'],
  ['mixed escaped key', 'prose\n{"\\u0074ype":"reply","display":"hidden"}'],
  ['mixed truncation', 'prose\n{"ty'],
  ['bare fenced legacy bid', '```\n{"score":8,"reply":"No."}\n```'],
  ['mixed suffix', line(reply) + '\nprose'],
  ['array of directives', line([reply])],
  ['unclosed fence', '```jsonl\n' + line(reply)],
  ['bad JSON', '{"type":"reply",}'],
  ['duplicate field', '{"type":"message","type":"reply","display":"leak"}'],
  ['oversized line', line({ ...reply, display: '界'.repeat(5500) })],
  ['oversized stream', (line({ ...reply, display: '界'.repeat(5000) }) + '\n').repeat(7)],
  ['too many records', (line(reply) + '\n').repeat(65)],
]) {
  test('rejects ' + name + ' without a plain-text fallback', () => {
    assert.throws(() => parseAgentTurn(stream), /invalid.*JSONL/iu);
  });
}

test('classification leaves ordinary prose and legacy controls to their existing parsers', () => {
  assert.equal(parseAgentTurn('Hello\n---DESK SPEECH---\nHi.'), undefined);
  assert.equal(parseAgentTurn('[PASS]'), undefined);
  assert.equal(parseAgentTurn('DESK_TOOL abc {"action":"use","name":"check","bytesHex":"ff"}'), undefined);
  assert.equal(parseAgentTurn('Here.\n```desk-studio\n{"op":"synth.stop"}\n```'), undefined);
});

test('JSONL reply round trips across generated escaping and multibyte boundaries', () => {
  const alphabet = ['a', '\r', '\n', '\t', '"', '\\', 'é', '界', '🤖'];
  for (const left of alphabet) for (const right of alphabet) {
    const record = { type: 'reply', display: left + 'Ok' + right };
    const raw = line(record);
    assert.deepEqual(parseAgentTurn(raw), [record], raw);
    assert.throws(() => parseAgentTurn(raw.slice(0, -1)), /invalid.*JSONL/iu, raw);
  }
});

test('the same routing path orders tools around confirmed publication and retains wire order within a phase', async () => {
  const events = [];
  const confirmed = Promise.withResolvers();
  const publishing = Promise.withResolvers();
  const routed = routeAgentTurn(wire(
    tool('deferred', 'after_reply'), tool('first', 'immediate'), reply,
    tool('early', 'before_reply'), tool('last', 'immediate'),
  ), {
    async execute(call) { events.push(call.name); },
    async publish(value) {
      events.push(value.display);
      publishing.resolve();
      await confirmed.promise;
      events.push('published');
    },
  }, new AbortController().signal);
  await Promise.race([routed, publishing.promise]);
  assert.deepEqual(events, ['first', 'early', 'A **test**.']);
  confirmed.resolve();
  assert.equal(await routed, 'published');
  assert.deepEqual(events, ['first', 'early', 'A **test**.', 'published', 'deferred', 'last']);
});

for (const [name, stream, reason] of [
  ['a malformed tail', wire(tool('bad', 'immediate'), reply) + '\n{', /invalid.*JSONL/iu],
  ['a pass', wire(tool('bad', 'after_reply'), { type: 'pass' }), /invalid.*JSONL/iu],
  ['no reply', line(tool('bad', 'after_reply')), /invalid.*JSONL/iu],
]) {
  test(name + ' cannot schedule any tool or publication', async () => {
    const events = [];
    await assert.rejects(routeAgentTurn(stream, {
      async publish() { events.push('published'); },
      async execute() { events.push('ran tool'); },
    }, new AbortController().signal), reason);
    assert.deepEqual(events, []);
  });
}

for (const failure of ['refusal', 'cancellation']) {
  test(failure + ' during publication fences after_reply tools', async () => {
    const controller = new AbortController();
    const events = [];
    await assert.rejects(routeAgentTurn(wire(reply, tool('bad', 'after_reply')), {
      async publish() {
        events.push('attempt');
        if (failure === 'refusal') throw new Error('denied');
        controller.abort();
      },
      async execute() { events.push('ran tool'); },
    }, controller.signal), /denied|aborted/iu);
    assert.deepEqual(events, ['attempt']);
  });
}
