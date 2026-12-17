import assert from 'node:assert/strict';
import test from 'node:test';
import { createSurface, stripAnsi, surfaceToString } from '@flyingrobots/bijou';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { defaultKnotAppearance, drawKnotPair } from '../dist/ui/torus-knot.js';
import { drawAgentOutput } from '../dist/ui/agent-output.js';

const ctx = initDefaultContext();

function badges(status, seconds = 0, width = 100) {
  const screen = createSurface(width, 24);
  drawKnotPair(ctx, screen, seconds, defaultKnotAppearance, [0, 0], { level: 0, turn: 0, ...status });
  return stripAnsi(surfaceToString(screen, ctx.style)).split('\n')[5];
}

test('a queued agent keeps a speech bubble even in a narrow slot', () => {
  for (const width of [18, 100]) assert.equal(badges({ queued: 'agy' }, 0, width).trim(), '💬');
});

test('most replies stay quiet and a brief expression animates then disappears', () => {
  const replies = Array.from({ length: 20 }, (_, turn) => ({ replying: 'codex', turn, reactionAge: 0 }));
  const expressive = replies.filter(status => badges(status).trim());
  assert.equal(expressive.length, 4);
  const status = expressive[0];
  assert.notEqual(badges(status), badges({ ...status, reactionAge: 0.35 }));
  assert.equal(badges({ ...status, reactionAge: 0.9 }).trim(), '');
  assert.equal(badges({ ...status, reactionAge: undefined }).trim(), '');
});

test('working and preparing keep their own indicators without a second expression', () => {
  assert.equal(badges({ working: 'codex', turn: 2, reactionAge: 0 }).trim(), '');
  assert.equal(badges({ preparing: 'agy', replying: 'agy', turn: 2, reactionAge: 0 }).trim(), '⠋');
});

function output(overrides, age, width = 80) {
  const run = { id: 'codex', running: false, tool: 'agent', output: '{"valid":false}', ...overrides };
  const screen = drawAgentOutput(ctx, width, 5, run, 0, undefined, 2, age);
  return stripAnsi(surfaceToString(screen, ctx.style)).split('\n').map(line => line.trim());
}

test('tool status survives a transient reaction and the result stays verbatim', () => {
  for (const [error, label] of [[undefined, 'Finished'], ['Stopped', 'Stopped'], ['Invalid input', 'Invalid input']]) {
    const header = '[AI] codex · ' + label;
    const lines = output({ error }, 0);
    assert.ok(lines[0].startsWith(header + '  '));
    assert.equal(lines[2], '{"valid":false}');
    assert.equal(output({ error }, 1)[0], header);
  }
});

test('status takes priority over decoration and the shelf stays neutral', () => {
  assert.equal(output({}, 0, 24)[0], '[AI] codex · Finished');
  assert.equal(output({ tool: 'shelf', id: 'Desk tools' }, 0)[0], 'Desk tools · Finished');
});
