import assert from "node:assert/strict";
import { test } from "node:test";
import { type Draft, earlier, isStarted, pointsLeft, withChoice, withFocus } from "./gains.ts";
import type { Gain } from "./types/Gain.ts";

const skill = (name: string): Gain => ({ what: { skill: name }, picks: {} });
const focus = (name: string): Gain => ({ what: { focus: { name, again: false } }, picks: {} });

test("a focus keeps its place when it's exchanged", () => {
  const gains = [skill("Shoot"), focus("Alert"), skill("Stab")];
  assert.deepEqual(withFocus(gains, { name: "Gunslinger", again: false }), [skill("Shoot"), focus("Gunslinger"), skill("Stab")]);
  assert.deepEqual(withFocus(gains, null), [skill("Shoot"), skill("Stab")]);
  assert.deepEqual(withFocus([skill("Shoot")], { name: "Alert", again: false }), [skill("Shoot"), focus("Alert")]);
  assert.deepEqual(withFocus([skill("Shoot")], null), [skill("Shoot")]);
});

test("a gain moves before the one above it", () => {
  const [a, b, c] = ["a", "b", "c"].map(skill);
  assert.deepEqual(earlier([a, b, c], 2), [a, c, b]);
  assert.deepEqual(earlier([a, b, c], 0), [a, b, c]);
});

test("a choice goes to its gain, and an empty one is taken out", () => {
  const gains = [skill("a"), skill("b")];
  const made = withChoice(gains, 1, "technique/Telepathy/1", "Facile Mind");
  assert.deepEqual(made[1].picks, { "technique/Telepathy/1": "Facile Mind" });
  assert.deepEqual(gains[1].picks, {});
  assert.deepEqual(withChoice(made, 1, "technique/Telepathy/1", null), gains);
});

test("only a started draft is worth asking about", () => {
  const empty: Draft = { dice: [null, null], gains: [], accepted: {} };
  assert.equal(isStarted(empty), false);
  assert.equal(isStarted({ ...empty, dice: [null, 3] }), true);
  assert.equal(isStarted({ ...empty, gains: [skill("Shoot")] }), true);
  assert.equal(isStarted({ ...empty, dice: null }), false);
});

test("points are listed by what they're for", () => {
  const none = { general: 0, expert: 0, psychic: 0, training: {}, credit: {} };
  assert.deepEqual(pointsLeft(none), []);
  assert.deepEqual(pointsLeft({ general: 2, expert: 1, psychic: 1, training: { Telepathy: 3 }, credit: { Stab: 1 } }), [
    "2 for anything",
    "1 for skills that are neither combat nor psychic",
    "1 for psychic skills and techniques",
    "3 for Telepathy and its techniques",
    "1 for raising Stab",
  ]);
});
