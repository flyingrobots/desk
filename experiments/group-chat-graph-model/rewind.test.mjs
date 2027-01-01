import test from "node:test";
import assert from "node:assert/strict";
import { precedingAward, reverseTail, ratePlan } from "./rewind.mjs";

test("only an earlier contested award on the current branch can be inspected", () => {
  const win = cut_index => ({ cut_index, milestone_tag: "round_resolved_winner" });
  const history = {
    cursor_worldline_id: "b", cursor_cut_index: 6,
    branches: [
      { worldline_id: "a", cuts: [win(5)] },
      { worldline_id: "b", cuts: [win(2), { cut_index: 4, milestone_tag: "direct_request" }, win(6)] },
    ],
  };
  assert.equal(precedingAward(history).cut_index, 2);
  assert.equal(precedingAward({ ...history, cursor_cut_index: 2 }), undefined);
  assert.equal(precedingAward({ ...history, cursor_worldline_id: "c" }), undefined);
});

test("stereo tail excludes future frames and preserves channel order and source", () => {
  const left = Float32Array.of(1, 2, 3, 4, 5);
  const right = Float32Array.of(-2, -4, -6, -8, -10);
  assert.deepEqual(reverseTail([left, right], 4, 3), [
    Float32Array.of(4, 3, 2), Float32Array.of(-8, -6, -4),
  ]);
  assert.deepEqual(left, Float32Array.of(1, 2, 3, 4, 5));
  assert.deepEqual(right, Float32Array.of(-2, -4, -6, -8, -10));
  assert.deepEqual(reverseTail([left], 0, 3), [new Float32Array()]);
  assert.throws(() => reverseTail([left], 6, 3), RangeError);
  assert.throws(() => reverseTail([left], -1, 3), RangeError);
  assert.throws(() => reverseTail([left], 3, 0.5), RangeError);
});

test("the playback rate ramps traverse the whole source within the transition", () => {
  for (const seconds of [0.01, 0.5, 1.18, 1.6, 3]) {
    const { duration, edge, peak } = ratePlan(seconds);
    assert.ok(duration <= 1.18 && edge > 0 && peak > edge);
    assert.ok(Math.abs(duration * (edge + peak) / 2 - seconds) < 1e-10);
  }
});
