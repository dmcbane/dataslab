import assert from "node:assert/strict";
import { test } from "node:test";
import { assign, withPick } from "./picks.ts";

test("a pick goes to its place", () => {
  assert.deepEqual(withPick({}, "free skill", 0, "Sneak"), { "free skill": ["Sneak"] });
  assert.deepEqual(withPick({ g: ["Wisdom", "Charisma"] }, "g", 1, "Wisdom"), { g: ["Wisdom", "Wisdom"] });
});

test("there are no holes, and nothing is left of an empty choice", () => {
  assert.deepEqual(withPick({}, "g", 1, "Wisdom"), { g: ["Wisdom"] });
  assert.deepEqual(withPick({ g: ["Wisdom", "Charisma"] }, "g", 0, ""), { g: ["Charisma"] });
  assert.deepEqual(withPick({ g: ["Wisdom"], other: ["x"] }, "g", 0, ""), { other: ["x"] });
});

test("assigning a score of the array swaps it with its old place", () => {
  assert.deepEqual(assign([14, 12, null, null, null, null], 2, 14), [null, 12, 14, null, null, null]);
  assert.deepEqual(assign([14, 12, null, null, null, null], 1, 14), [12, 14, null, null, null, null]);
  assert.deepEqual(assign([14, 12, null, null, null, null], 0, null), [null, 12, null, null, null, null]);
});
