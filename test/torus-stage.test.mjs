import assert from 'node:assert/strict';
import { test } from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { createWorkspaceSurface } from '../dist/ui/bijou-workspace.js';
import { defaultKnotAppearance, drawKittenStage, stageSlots } from '../dist/ui/torus-knot.js';

test('stageSlots centers 1, 2, or 3 agents cleanly within screen bounds', () => {
  const one = stageSlots(100, 30, 1);
  assert.equal(one.length, 1);
  assert.equal(one[0]?.left, 18);
  assert.equal(one[0]?.width, 64);

  const two = stageSlots(100, 30, 2);
  assert.equal(two.length, 2);
  assert.ok((two[0]?.left ?? 0) + (two[0]?.width ?? 0) < (two[1]?.left ?? 0));

  const three = stageSlots(120, 30, 3);
  assert.equal(three.length, 3);
  assert.ok((three[0]?.left ?? 0) + (three[0]?.width ?? 0) < (three[1]?.left ?? 0));
  assert.ok((three[1]?.left ?? 0) + (three[1]?.width ?? 0) < (three[2]?.left ?? 0));
});

test('drawKittenStage renders 1-agent, 2-agent, and 3-agent stages with @id badges', () => {
  const ctx = initDefaultContext();
  for (const ids of [['local'], ['codex', 'agy'], ['codex', 'agy', 'local']]) {
    const surface = createWorkspaceSurface(ctx, 120, 30);
    const profiles = ids.map((id) => ({
      id,
      command: 'cat',
      args: [],
      input: 'stdin',
    }));
    drawKittenStage(ctx, surface, 1.2, defaultKnotAppearance, [0, 0], { turn: 0, level: 0 }, profiles);
    const rows = [];
    for (let y = 0; y < surface.height; y += 1) {
      let line = '';
      for (let x = 0; x < surface.width; x += 1) line += surface.get(x, y).char;
      rows.push(line);
    }
    const text = rows.join('\n');
    for (const id of ids) assert.match(text, new RegExp(`@${id}`, 'u'));
  }
});
