import assert from "node:assert/strict";
import { test } from "node:test";
import { pointFields, skillOf, without } from "./known.ts";
import type { Snapshot } from "./types/Snapshot.ts";

const snapshot: Snapshot = {
  name: "", goal: "", notes: "", background: null, class: null, level: 3, scores: [null, null, null, null, null, null],
  boosts: null, skills: {}, unspent: null, foci: [], techniques: [], hit_points: null, items: [], credits: null,
};
const labels = (changes: Partial<Snapshot>) => pointFields({ ...snapshot, ...changes }, []).map((field) => field.label);

test("only points the character can have are asked for", () => {
  assert.deepEqual(labels({}), ["For anything"]);
  assert.deepEqual(labels({ class: "warrior" }), ["For anything"]);
  assert.deepEqual(labels({ class: "expert_psychic" }), [
    "For anything",
    "For skills that are neither combat nor psychic",
    "For psychic skills and techniques",
  ]);
  const foci = [{ name: "Psychic Training", level: 1, skill: "Telepathy" }, { name: "Alert", level: 1, skill: null }];
  assert.deepEqual(labels({ class: "warrior", foci }), ["For anything", "For Telepathy and its techniques"]);
});

test("a focus that can only be for one skill is for that one", () => {
  const foci = [{ name: "Alert", level: 1, skill: null }, { name: "Psychic Training", level: 1, skill: null }];
  const labels = (choices: string[][]) => pointFields({ ...snapshot, foci }, choices).map((field) => field.label);
  assert.deepEqual(labels([[], ["Telepathy"]]), ["For anything", "For Telepathy and its techniques"]);
  assert.deepEqual(labels([[], ["Telepathy", "Precognition"]]), ["For anything"]);
  assert.equal(skillOf(foci[1], ["Telepathy"]), "Telepathy");
  assert.equal(skillOf({ ...foci[1], skill: "Precognition" }, ["Telepathy"]), "Precognition");
});

test("points that are there are always shown", () => {
  const unspent = { general: 0, expert: 2, psychic: 0, training: { Metapsionics: 1 }, credit: { Stab: 1 } };
  const fields = pointFields({ ...snapshot, class: "warrior", unspent }, []);
  assert.deepEqual(fields.map(({ label, value }) => [label, value]), [
    ["For anything", 0],
    ["For skills that are neither combat nor psychic", 2],
    ["For Metapsionics and its techniques", 1],
    ["For raising Stab", 1],
  ]);
});

test("one number changes and the others stay, or are none", () => {
  const [general, expert] = pointFields({ ...snapshot, class: "expert" }, []);
  assert.equal(general.value, null);
  assert.deepEqual(general.with(2), { general: 2, expert: 0, psychic: 0, training: {}, credit: {} });
  assert.deepEqual(expert.with(1), { general: 0, expert: 1, psychic: 0, training: {}, credit: {} });
  const unspent = { general: 1, expert: 0, psychic: 0, training: { Telepathy: 2, Precognition: 1 }, credit: {} };
  const [, telepathy] = pointFields({ ...snapshot, unspent }, []);
  assert.deepEqual(telepathy.with(0), { ...unspent, training: { Telepathy: 0, Precognition: 1 } });
});

test("a name is taken out of a list of levels", () => {
  assert.deepEqual(without({ Stab: 1, Shoot: 0 }, "Stab"), { Shoot: 0 });
});
