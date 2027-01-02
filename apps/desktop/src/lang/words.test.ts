import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";
import * as w from "./words.ts";

const words = {
  Shut: "Zu",
  "Open @door": "Auf",
  "Needs {what}": "Braucht {what}",
  ", ": "; ",
  " or ": " oder ",
  " and ": " und ",
  "{n} point left | {n} points left": { one: "Noch {n} Punkt", other: "Noch {n} Punkte" },
};

beforeEach(() => w.use("en", {}));

test("English is what's written in the code", () => {
  assert.equal(w.t("Raise {name}", { name: "Juggling" }), "Raise Juggling");
  assert.equal(w.tIn("door", "Open"), "Open");
  assert.equal(w.tn(1, "{n} point left", "{n} points left"), "1 point left");
  assert.equal(w.tn(12345, "{n} point left", "{n} points left"), "12345 points left");
  assert.equal(w.decimal(3), "3.0");
  assert.equal(w.listed(["a", "b"]), "a, b");
  assert.equal(w.sentences(["One", "Two"]), "One. Two");
});

test("another language says it with its words and numbers", () => {
  w.use("de", words);
  assert.equal(w.t("Shut"), "Zu");
  assert.equal(w.tIn("door", "Open"), "Auf");
  assert.equal(w.t("Open"), "Open");
  assert.equal(w.tn(1, "{n} point left", "{n} points left"), "Noch 1 Punkt");
  assert.equal(w.tn(2, "{n} point left", "{n} points left"), "Noch 2 Punkte");
  assert.equal(w.t("Costs {x}", { x: 1234.5 }), "Costs 1234,5");
  assert.equal(w.decimal(3), "3,0");
  assert.equal(w.listed(["a", "b"]), "a; b");
});

test("what's filled in is never read again", () => {
  assert.equal(w.t("{a} and {b}", { a: "{b}", b: "2" }), "{b} and 2");
  assert.equal(w.t("{a} and {c}", { a: 1 }), "1 and {c}");
  assert.equal(w.t("{toString}", {}), "{toString}");
});

test("messages from Rust are said with their parts", () => {
  const needs = {
    english: "Needs Juggling, Baking or Shut",
    template: "Needs {what}",
    args: { what: { list: [{ name: "Juggling" }, { name: "Baking" }, { word: "Shut" }], with: "and" as const } },
  };
  const left = (n: number) => ({ english: `${n} left`, template: "{n} points left", one: "{n} point left", args: { n } });
  assert.equal(w.said(needs), "Needs Juggling, Baking or Shut");
  w.use("de", words);
  assert.equal(w.said(needs), "Braucht Juggling; Baking und Zu");
  assert.equal(w.said({ ...needs, args: { what: { ...needs.args.what, with: "or" } } }), "Braucht Juggling oder Baking oder Zu");
  assert.equal(w.said(left(1)), "Noch 1 Punkt");
  assert.equal(w.said({ english: "Zu", template: "{it}", args: { it: { word: "Shut" } } }), "Zu");
  // Nothing but English is known of it.
  assert.equal(w.said({ english: "As it is" }), "As it is");
});

test("the marked language marks everything that goes through here", () => {
  w.use(w.MARKED, {});
  assert.equal(w.t("Raise {name}", { name: w.name("Juggling") }), "⟦Raise ⟧⟦Juggling⟧");
  assert.equal(w.t("Raise {name}", { name: "Mine" }), "⟦Raise ⟧Mine");
  assert.equal(w.tn(2, "{n} point", "{n} points"), "2⟦ points⟧");
  assert.equal(w.t(""), "");
  const said = { english: "Needs Mine", template: "Needs {what}", args: { what: "Mine" } };
  assert.equal(w.said(said), "⟦Needs ⟧Mine");
});

test("a sentence can be filled with more than text", () => {
  const span = { a: 1 };
  assert.deepEqual(w.piecesOf("Costs {x} now", { x: span }), ["Costs ", span, " now"]);
});
