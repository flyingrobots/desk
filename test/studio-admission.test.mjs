import assert from 'node:assert/strict';
import test from 'node:test';
import { StringDecoder } from 'node:string_decoder';
import { previewReply, SentenceQueue } from '../dist/agent-reply.js';
import { routeCompletedTurn } from '../dist/node-pure-tools.js';
import { cli } from './agent-cli-fixture.mjs';

const operations = [{ op: 'ambient.stop' }, { op: 'studio.configure', spec: { title: 'Réglage 🎚' } }];
const plan = [{ type: 'ambient.stop' }, { type: 'studio.configure', spec: { title: 'Réglage 🎚' } }];
const fence = '```desk-studio\n' + JSON.stringify(operations) + '\n```';
const control = JSON.stringify({ type: 'tool', name: 'studio', args: { actions: operations }, when: 'immediate' });
const reply = JSON.stringify({ type: 'reply', display: 'Ready.' });
const structured = control + '\n' + reply;

test('completed CLI turns produce the same plan while structured release remains unavailable', async t => {
  for (const [raw, format] of [[fence, 'standalone'], [structured, 'structured']]) {
    await t.test(format, async t => {
      const { agents } = await cli(t, raw);
      const ended = await new Promise(resolve => agents.start(agents.profiles[0], 'Cue', event => {
        if (event.type === 'agent.ended') resolve(event);
      }));
      assert.equal(ended.error, undefined);
      assert.deepEqual(format === 'structured' ? ended.studioProposal : ended.studioActions, plan);
      if (format === 'structured') {
        assert.equal(ended.studioActions, null);
        assert.match(ended.studioError, /verified.*unavailable/iu);
      }
    });
  }
});

test('every wire split quarantines Studio controls from the speech port and admits only a complete plan', async t => {
  const matrix = [
    ['standalone', fence, true, ''],
    ['structured', structured, true, 'Ready.'],
    ['mixed', 'Example.\n' + fence, false, 'Example.'],
    ['bad fence', 'Example.\n```desk-studio\n{broken}\n```', false, 'Example.'],
    ['unclosed fence', '```desk-studio\n{"op":', false, ''],
    ['trailing prose', fence + '\nAfter.', false, ''],
    ['quoted', '> ' + fence, false, ''],
    ['bad JSONL tail', structured + '\n{', false, ''],
    ['pass', control + '\n{"type":"pass"}', false, ''],
    ['interrupted', structured, false, ''],
    ['spoken control', JSON.stringify({ type: 'reply', display: 'Ready.', spoken: fence }), false, ''],
  ];
  for (const [label, raw, expectedPlan, words] of matrix) {
    const bytes = Buffer.from(raw);
    for (let split = 0; split <= bytes.length; split++) {
      const decoder = new StringDecoder();
      const prefix = decoder.write(bytes.subarray(0, split));
      const complete = prefix + decoder.end(bytes.subarray(split));
      const narration = [];
      const queue = new SentenceQueue(1, new AbortController().signal, async text => { narration.push(text); });
      queue.append(previewReply(prefix));
      const proposals = [];
      const dispatch = [];
      const signal = label === 'interrupted' ? AbortSignal.abort() : new AbortController().signal;
      try {
        const route = await routeCompletedTurn(complete, {
          async execute(call) { dispatch.push(call); },
          async publish(value, admission) {
            if (admission?.kind === 'proposal') proposals.push(admission.actions);
            await queue.finish(value.display, value.spoken);
          },
        }, signal);
        if (typeof route === 'object') {
          if (route.kind === 'proposal') proposals.push(route.actions);
          await queue.finish(route.display, route.spoken);
        }
      } catch (error) {
        if (!['bad JSONL tail', 'pass', 'interrupted', 'unclosed fence', 'quoted', 'trailing prose'].includes(label)) throw error;
        assert.match(error.message, /aborted|Invalid Desk JSONL turn/u);
      }
      const witness = label + ' split ' + split;
      assert.deepEqual(dispatch, [], witness);
      assert.deepEqual(proposals, expectedPlan ? [plan] : [], witness);
      assert.equal(narration.join(' ').trim(), words, witness);
    }
    t.diagnostic(JSON.stringify({ label, splits: bytes.length + 1, proposals: Number(expectedPlan), dispatch: [], speech: words }));
  }
});
