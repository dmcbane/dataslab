import assert from "node:assert/strict";
import { test } from "node:test";
import { contrast } from "./colours.ts";
import { use } from "./lang/words.ts";
import { COLOURS, type Colours, copyOf, familyOf, isUsable, type OwnTheme, parseOwn, problemsOf, propertiesOf } from "./themes.ts";

const night: Colours = {
  ground: "#0a1620", panel: "#11222d", ink: "#e4ece8", quiet: "#a9bdc2", line: "#29424f", edge: "#6f888c",
  accent: "#6fd6e6", "on-accent": "#0a1620", bad: "#f0936c", "bad-ground": "#3a221a", good: "#86c997", allowed: "#c0a6ea",
};
const day: Colours = {
  ground: "#e9efe9", panel: "#fbfdfa", ink: "#14262b", quiet: "#4d6066", line: "#c3cfc9", edge: "#75878a",
  accent: "#14525f", "on-accent": "#ffffff", bad: "#a23a12", "bad-ground": "#fbe9e0", good: "#2a6a3c", allowed: "#6a4d99",
};
const own = (id: number, name: string, colours = night, picture = true, font: OwnTheme["font"] = null): OwnTheme => ({
  id: `own-${id}`,
  name,
  colours,
  picture,
  font,
});
const look = { colours: night, picture: true, font: null };

test("a copy has a name and an id of its own", () => {
  const first = copyOf("Dark", look, []);
  assert.deepEqual(first, own(1, "Dark (copy)"));
  const second = copyOf("Dark", look, [first]);
  assert.deepEqual([second.id, second.name], ["own-2", "Dark (copy 2)"]);
  // Of a copy, and after another was deleted.
  assert.deepEqual(copyOf("Dark (copy 2)", { ...look, picture: false, font: "mono" }, [second]), own(3, "Dark (copy)", night, false, "mono"));
  // It's a copy, so changing one leaves the other alone.
  first.colours.ink = "#ffffff";
  assert.equal(night.ink, "#e4ece8");
});

test("own themes are read again, and what makes no sense in them is replaced", () => {
  const kept = [own(1, "Mine", day, false), own(4, "")];
  assert.deepEqual(parseOwn(JSON.parse(JSON.stringify(kept)), night), kept);
  for (const odd of [undefined, null, 3, {}, [null], [{ name: "No id" }], [{ id: "dark", name: "Not own" }], [{ id: "own-x", name: "" }]]) {
    assert.deepEqual(parseOwn(odd, night), [], JSON.stringify(odd));
  }
  assert.deepEqual(parseOwn([{ id: "own-1", name: "Half", colours: { ink: "#ABCDEF", panel: "red", more: "#000000" } }], night), [
    own(1, "Half", { ...night, ink: "#abcdef" }),
  ]);
  // Two with one id couldn't be told apart.
  assert.deepEqual(parseOwn([own(1, "A"), own(1, "B")], night), [own(1, "A")]);
});

test("a theme can have a font, of the app or of the computer", () => {
  for (const font of ["system", "mono", "dyslexic", "family:Comic Neue"] as const) {
    assert.deepEqual(parseOwn([own(1, "A", night, true, font)], night)[0]!.font, font);
  }
  for (const font of ["serif", "family:", "family:a\nb", `family:${"x".repeat(101)}`, 3]) {
    assert.equal(parseOwn([{ ...own(1, "A"), font }], night)[0]!.font, null, String(font));
  }
  assert.equal(familyOf("family:Comic Neue"), '"Comic Neue", system-ui, sans-serif');
  // It can't end the name early.
  assert.equal(familyOf('family:A"; x\\'), '"A\\"; x\\\\", system-ui, sans-serif');
});

test("a dark theme looks the same everywhere", () => {
  const made = propertiesOf(own(1, "Mine", { ...night, accent: "#ff8800" }), night);
  assert.equal(made["--panels"], "dark");
  assert.equal(made["color-scheme"], "dark");
  assert.equal(made["--accent"], "light-dark(#ff8800, #ff8800)");
  assert.equal(Object.keys(made).length, COLOURS.length + 2);
});

test("a light theme stays readable on the dark picture", () => {
  const made = propertiesOf(own(1, "Mine", { ...day, accent: "#7a0000" }), night);
  assert.equal(made["--panels"], "light");
  assert.equal(made["color-scheme"], "dark");
  assert.equal(made["--ink"], "light-dark(#14262b, #e4ece8)");
  const [, inside, outside] = /^light-dark\((#\w{6}), (#\w{6})\)$/.exec(made["--accent"]!)!;
  assert.equal(inside, "#7a0000");
  assert.ok(contrast(outside!, night.ground) >= 4.5 && contrast(outside!, night["on-accent"]) >= 4.5, outside);
  // Still its own colour, and not that of the built-in theme.
  const [r, g, b] = [1, 3, 5].map((at) => parseInt(outside!.slice(at, at + 2), 16)) as [number, number, number];
  assert.ok(r > g && g === b, outside);
});

test("a light theme without the picture is light everywhere", () => {
  const made = propertiesOf(own(1, "Mine", day, false), night);
  assert.deepEqual([made["--panels"], made["color-scheme"]], ["light", "light"]);
});

test("colours that are hard to read are named", () => {
  assert.deepEqual(problemsOf(own(1, "Mine")), []);
  assert.deepEqual(problemsOf(own(1, "Mine", day)), []);
  const [problem, behind, ...more] = problemsOf(own(1, "Mine", { ...night, quiet: "#33444d" }, false));
  assert.deepEqual(more, []);
  assert.match(behind!, /^Less important text on the background: /);
  assert.match(problem!, /^Less important text on panels: contrast 1\.\d, better 4\.5 or more$/);
  // Headings are directly on it when there's no picture.
  assert.match(problemsOf(own(1, "Mine", { ...night, ground: night.ink }, false)).join("\n"), /^Text on the background: /m);
  // In words that make sense for each of them.
  const all = problemsOf(own(1, "Mine", Object.fromEntries(COLOURS.map(({ value }) => [value, "#808080"])) as Colours)).join("\n");
  assert.match(all, /^Text of warnings: /m);
  assert.match(all, /^Text on buttons: /m);
});

test("nothing is said about a background that's behind the picture", () => {
  for (const colours of [night, day]) {
    const same = { ...colours, ground: colours.ink };
    const about = (picture: boolean) => problemsOf(own(1, "Mine", same, picture)).filter((one) => one.includes("text on the background") || one.startsWith("Text on the background"));
    assert.deepEqual(about(true), []);
    assert.equal(about(false).length, 2);
  }
  // Bars have it too, and those are in the panels.
  for (const picture of [true, false]) {
    assert.match(problemsOf(own(1, "Mine", { ...night, ground: night.accent }, picture)).join("\n"), /^Filled part of bars: /m);
  }
});

test("a theme is dark if its text is lighter than its panels, as the system draws some fields itself", () => {
  const scheme = (panel: string, ink: string) => propertiesOf(own(1, "Mine", { ...night, panel, ink }), night)["--panels"];
  assert.equal(scheme("#767676", "#ffffff"), "dark");
  assert.equal(scheme("#808080", "#ffffff"), "dark");
  assert.equal(scheme("#757575", "#000000"), "light");
});

test("with some colours, the preferences couldn't be used to change them back", () => {
  for (const colours of [night, day, { ...night, quiet: night.panel }]) assert.ok(isUsable(colours));
  assert.ok(!isUsable({ ...night, ink: night.panel }));
  // Buttons have this one under the mouse.
  assert.ok(!isUsable({ ...night, accent: night.panel }));
  assert.ok(!isUsable({ ...night, "on-accent": night.bad }));
});

test("a copy is called one in every language", () => {
  use("de", { "{name} (copy)": "Kopie von {name}", "{name} (copy {n})": "Kopie {n} von {name}" });
  const first = copyOf("Dunkel", look, []);
  const second = copyOf(first.name, look, [first]);
  const third = copyOf(second.name, look, [first, second]);
  use("en", {});
  assert.deepEqual([first.name, second.name, third.name], ["Kopie von Dunkel", "Kopie 2 von Dunkel", "Kopie 3 von Dunkel"]);
});
