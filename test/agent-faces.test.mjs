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

test('working and waiting agents keep separate faces across animation frames', () => {
  const status = { working: 'codex', queued: 'agy' };
  const line = badges(status);
  assert.ok(line.includes('ᕕ( ᐛ )ᕗ') && line.includes('☝ ( -_-)旦~'), line);
  assert.equal(badges(status, 1.5), line);
});

test('the reply face leaves with the reply', () => {
  assert.ok(badges({ replying: 'codex' }).includes('(☞ﾟ∀ﾟ)☞'));
  assert.equal(badges({}).trim(), '');
});

test('an agent handing over to its partner reacts differently from a solo reply', () => {
  const status = { replying: 'codex', turn: 1 };
  assert.ok(badges(status).includes('ʕ•ᴥ•ʔ'));
  assert.ok(badges({ ...status, queued: 'agy' }).includes('(づ ￣ ³￣)づ'));
});

test('narrow slots retain the queue marker without a partial face', () => {
  assert.equal(badges({ queued: 'agy' }, 0, 18).trim(), '☝');
});

function output(overrides, width = 80) {
  const run = { id: 'codex', running: false, tool: 'agent', output: '{"valid":false}', ...overrides };
  return stripAnsi(surfaceToString(drawAgentOutput(ctx, width, 5, run, 0), ctx.style)).split('\n').map(line => line.trim());
}

test('a completed tool gets a reaction only in its header', () => {
  const lines = output({});
  assert.equal(lines[0], '[AI] codex · Finished  (•̀ᴗ•́)و ̑̑');
  assert.equal(lines[2], '{"valid":false}');
});

test('failure and cancellation have distinct reactions', () => {
  assert.equal(output({ error: 'Invalid input' })[0], '[AI] codex · Invalid input  ಠ_ಠ');
  assert.equal(output({ error: 'Stopped' })[0], '[AI] codex · Stopped  (¬_¬)');
});

test('status takes priority over decoration and the shelf stays neutral', () => {
  assert.equal(output({}, 24)[0], '[AI] codex · Finished');
  assert.equal(output({ tool: 'shelf', id: 'Desk tools' })[0], 'Desk tools · Finished');
});
