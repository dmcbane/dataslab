import assert from "node:assert/strict";
import { test } from "node:test";
import { check } from "./check.mjs";
import { countedKey, fromRust, fromTypeScript, fromTypst, isKey } from "./collect.mjs";

const keysOf = (found) => found.keys.map((k) => k.key);

test("the texts in TypeScript are found", () => {
  const found = fromTypeScript(
    "a.tsx",
    `const L = k("Light");
     const A = () => <p title={t("Raise {name}", { name })}>
       {t(open ? "Open" : "Shut")} {tn(n, "{n} point", "{n} points")} {rich("Costs {x}", { x: <b /> })}
       {tIn("door", "Open")} {t(theme.label)}
     </p>;`,
  );
  assert.deepEqual(keysOf(found), ["Light", "Raise {name}", "Open", "Shut", "{n} point | {n} points", "Costs {x}", "Open @door"]);
  assert.deepEqual(found.problems, []);
});

test("texts put together and places without a value are wrong", () => {
  const found = fromTypeScript("a.ts", "t(`Raise ${name}`);\nt('a' + b);\nt('Raise {name}', { nme: 1 });\nt('Raise {name}');");
  assert.deepEqual(found.problems.map((p) => p.split(":")[1]), ["1", "2", "3", "4"]);
});

test("what's shown without being translatable is wrong", () => {
  const wrong = (code) => fromTypeScript("a.tsx", `const A = () => ${code};`).problems.length;
  assert.equal(wrong("<p>Raise it</p>"), 1);
  assert.equal(wrong('<p title="Raise it" />'), 1);
  assert.equal(wrong('<Field label={open ? "Open" : t("Shut")} />'), 1);
  assert.equal(wrong('<p>{open && "Open"}</p>'), 1);
  assert.equal(wrong("<p>{`Level ${n}`}</p>"), 1);
  assert.equal(wrong('<p className="quiet">← {name}: <b key="it">{t("Shut")}</b>{" "}</p>'), 0);
  assert.equal(wrong("<h1>Dataslab</h1>"), 0);
});

test("the texts in Rust are found, but not those of comments and tests", () => {
  const found = fromRust(
    "a.rs",
    `// say!("No")
     let a = say!("Skill \\"{name}\\" at \\
        {n}", name = f("x, y"), n);
     say_n!(left(1, 2), "{n} point", "{n} points");
     let c = '"'; text.t("Body");
     const X: &str = k("Magic"); Said::untranslated(e); block("no");
#[cfg(test)]
mod tests { fn a() { say!("Nor this"); } }`,
  );
  assert.deepEqual(keysOf(found).sort(), ["Body", "Magic", 'Skill "{name}" at {n}', "{n} point | {n} points"]);
});

test("the words of the printed sheet are found", () => {
  const found = fromTypst("a.typ", '#let a = word("Hit points")\n// word("No")\n#word("Say \\"it\\"")');
  assert.deepEqual(keysOf(found), ["Hit points", 'Say "it"']);
});

test("what has nothing to translate isn't a text", () => {
  assert.deepEqual(["{name}-{level}", "{n} × {name}", "{n} m", ", ", "Shut"].map(isKey), [false, false, true, true, true]);
});

test("a language's files are compared with the texts", () => {
  const keys = new Map(["A {x}", "B", "C", countedKey("{n} one", "{n} many")].map((k) => [k, ["a.ts:1"]]));
  const good = { "a.json": { "A {x}": "{x} a", B: "b" }, "b.json": { B: "b", "{n} one | {n} many": { one: "eins", other: "{n}" } } };
  assert.deepEqual(check("de", good, keys), { problems: [], missing: ["C"] });
  const bad = { "a.json": { "A {x}": "{y} a", B: "", D: "d", "{n} one | {n} many": { other: "x" } }, "b.json": { "A {x}": "{x}" } };
  assert.equal(check("de", bad, keys).problems.length, 5);
});
