import assert from "node:assert/strict";
import test from "node:test";
import { parse, withRecent, without } from "./recent.ts";

const campaign = (name: string, path = `/games/${name}.slab`) => ({ name, path });
const [a, b, c, d] = ["A", "B", "C", "D"].map((name) => campaign(name));

test("the last three are kept, the newest first", () => {
  let list = withRecent([], a);
  for (const next of [b, c, d]) list = withRecent(list, next);
  assert.deepEqual(list, [d, c, b]);
});

test("one that's opened again is there once, with its present name", () => {
  assert.deepEqual(withRecent([a, b, c], c), [c, a, b]);
  assert.deepEqual(withRecent([a, b], { ...b, name: "New" }), [{ ...b, name: "New" }, a]);
  // Two campaigns may have the same name.
  assert.deepEqual(withRecent([a], campaign("A", "/else/A.slab")), [campaign("A", "/else/A.slab"), a]);
});

test("only the name and the path are kept", () => {
  assert.deepEqual(withRecent([], { ...a, characters: [] } as typeof a), [a]);
});

test("one can be taken off the list", () => {
  assert.deepEqual(without([a, b, c], b.path), [a, c]);
});

test("what makes no sense is left out, and what's damaged is said", () => {
  assert.deepEqual(parse(null), []);
  assert.deepEqual(parse(JSON.stringify([a, b])), [a, b]);
  assert.deepEqual(parse(JSON.stringify([a, 3, null, { name: "X" }, { name: 1, path: "/x" }, b, c, d])), [a, b, c]);
  for (const odd of ["{}", "3", "null"]) assert.deepEqual(parse(odd), [], odd);
  assert.throws(() => parse("["), SyntaxError);
});
