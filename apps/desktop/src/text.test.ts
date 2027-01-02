import assert from "node:assert/strict";
import { test } from "node:test";
import { emphasis, explain, fileName, paperFor, signed } from "./text.ts";

test("numbers with their sign", () => {
  assert.deepEqual([2, 0, -1].map(signed), ["+2", "+0", "−1"]);
});

test("totals say what they are made of", () => {
  const parts = [{ source: { english: "base" }, value: 16 }, { source: { english: "level" }, value: -1 }, { source: { english: "Dexterity" }, value: 1 }];
  assert.equal(explain({ value: 16, parts }), "16 base − 1 level + 1 Dexterity");
  assert.equal(explain({ value: -2, parts: [{ source: { english: "untrained" }, value: -2 }] }), "−2 untrained");
  assert.equal(explain({ value: 0, parts: [] }), "");
});

test("emphasis becomes parts, and HTML stays text", () => {
  assert.deepEqual(emphasis("See *Oracle* and <b>*Psychic Succor*</b>."), [
    { text: "See ", strong: false },
    { text: "Oracle", strong: true },
    { text: " and <b>", strong: false },
    { text: "Psychic Succor", strong: true },
    { text: "</b>.", strong: false },
  ]);
  assert.deepEqual(emphasis("2 * 3"), [{ text: "2 * 3", strong: false }]);
});

test("file names have nothing a system refuses", () => {
  assert.equal(fileName(" Long: Haul/2? "), "Long- Haul-2-");
  assert.equal(fileName("..."), "campaign");
  assert.equal(fileName("", "character"), "character");
  // Obsidian can't link to names with these.
  assert.equal(fileName("Vela #2 [old]|^"), "Vela -2 -old---");
});

test("the paper of the language's country", () => {
  assert.deepEqual(["en-US", "fr-CA", "en-GB", "de", "en"].map(paperFor), ["letter", "letter", "a4", "a4", "a4"]);
});
