import assert from "node:assert/strict";
import { test } from "node:test";
import { roll } from "./dice.ts";

test("every side comes up about as often", () => {
  const counts = new Map<number, number>();
  for (let i = 0; i < 24000; i++) {
    const [side] = roll(1, 6);
    counts.set(side, (counts.get(side) ?? 0) + 1);
  }
  assert.deepEqual([...counts.keys()].sort(), [1, 2, 3, 4, 5, 6]);
  // 4000 each, with a standard deviation of 58.
  for (const count of counts.values()) assert.ok(Math.abs(count - 4000) < 400, String(count));
});

test("bytes that would favour low sides are thrown away", () => {
  const bytes = [255, 252, 251];
  assert.deepEqual(roll(1, 6, () => bytes.shift()!), [251 % 6 + 1]);
});
