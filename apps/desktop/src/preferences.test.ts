import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { DEFAULTS, FONTS, parse, SIZES, THEMES } from "./preferences.ts";

test("what was kept is read again", () => {
  const kept = { theme: "contrast", font: "dyslexic", size: "xl", paper: "letter" };
  assert.deepEqual(parse(JSON.stringify(kept)), kept);
  assert.deepEqual(parse(null), DEFAULTS);
});

test("what makes no sense is left out, and the rest counts", () => {
  assert.deepEqual(parse('{"theme":"neon","font":"mono","size":7,"paper":null,"more":1}'), { ...DEFAULTS, font: "mono" });
  for (const odd of ["null", "[]", "3", '"light"', '{"theme":"toString"}']) assert.deepEqual(parse(odd), DEFAULTS, odd);
});

test("what's damaged isn't taken for nothing", () => {
  for (const damaged of ["", "{", "light"]) assert.throws(() => parse(damaged), SyntaxError, damaged);
});

// The colours, as they're in the style sheet.

const css = readFileSync(new URL("./style.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
type Colours = Record<string, string>;
type Scheme = "light" | "dark";

const block = (selector: string): Colours => {
  const at = css.indexOf(`${selector} {`);
  assert.notEqual(at, -1, `no styles for ${selector}`);
  const body = css.slice(css.indexOf("{", at) + 1, css.indexOf("}", at));
  return Object.fromEntries([...body.matchAll(/--([\w-]+):\s*([^;]+);/g)].map(([, name, value]) => [name!, value!]));
};

/** The colours of the panels in each scheme that a theme can have. */
const looks = THEMES.flatMap(({ value: theme }) => {
  const own = theme === "system" ? {} : block(`:root[data-theme="${theme}"]`);
  const all: Colours = { ...block(":root"), ...own };
  const schemes = all.panels!.split(" ") as Scheme[];
  return schemes.map((scheme) => ({
    name: `${theme}, ${scheme}`,
    theme,
    scheme,
    colour: (name: string) => {
      const pair = all[name]!.match(/^light-dark\((#\w{6}), (#\w{6})\)$/);
      return pair ? pair[scheme === "light" ? 1 : 2]! : all[name]!;
    },
  }));
});

type Rgb = [number, number, number];
const linear = (hex: string) =>
  [1, 3, 5].map((at) => {
    const part = parseInt(hex.slice(at, at + 2), 16) / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  }) as Rgb;
const luminance = (hex: string) => {
  const [r, g, b] = linear(hex);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const contrast = (a: string, b: string) => {
  const [low, high] = [luminance(a), luminance(b)].sort((x, y) => x - y) as [number, number];
  return (high + 0.05) / (low + 0.05);
};

test("everything can be read in every theme", () => {
  assert.equal(looks.length, THEMES.length + 1);
  for (const { name, theme, colour } of looks) {
    // What WCAG asks of text at levels AA and AAA, and of the edges of buttons and fields.
    const least = theme === "contrast" ? 7 : 4.5;
    const pairs: [string, string, number][] = [
      ...["ink", "quiet", "accent", "bad", "good", "allowed"].map((of): [string, string, number] => [of, "panel", least]),
      ["ink", "bad-ground", least],
      ["on-accent", "accent", least],
      ["on-accent", "bad", least],
      ["edge", "panel", 3],
      ["accent", "ground", 3],
      ["bad", "ground", 3],
    ];
    for (const [ink, ground, wanted] of pairs) {
      const found = contrast(colour(ink), colour(ground));
      assert.ok(found >= wanted, `${name}: ${ink} on ${ground} has ${found.toFixed(2)}, not ${wanted}`);
    }
  }
});

/** How colours look to people without one kind of cone: Machado, Oliveira and Fernandes, 2009. */
const WITHOUT: Record<string, Rgb[]> = {
  protanopia: [
    [0.152286, 1.052583, -0.204868],
    [0.114503, 0.786281, 0.099216],
    [-0.003882, -0.048116, 1.051998],
  ],
  deuteranopia: [
    [0.367322, 0.860646, -0.227968],
    [0.280085, 0.672501, 0.047413],
    [-0.01182, 0.04294, 0.968881],
  ],
  tritanopia: [
    [1.255528, -0.076749, -0.178779],
    [-0.078411, 0.930809, 0.147602],
    [0.004733, 0.691367, 0.3039],
  ],
};
const seen = (colour: Rgb, as: Rgb[]) =>
  as.map((row) => Math.min(1, Math.max(0, row.reduce((sum, part, at) => sum + part * colour[at]!, 0)))) as Rgb;
const lab = ([r, g, b]: Rgb) => {
  const f = (t: number) => (t > 216 / 24389 ? Math.cbrt(t) : (t * 24389) / 27 / 116 + 16 / 116);
  const x = f((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.9505);
  const y = f(0.2126 * r + 0.7152 * g + 0.0722 * b);
  const z = f((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.089);
  return [116 * y - 16, 500 * (x - y), 200 * (y - z)];
};
const distance = (a: string, b: string, as: Rgb[]) => {
  const [p, q] = [a, b].map((hex) => lab(seen(linear(hex), as))) as [number[], number[]];
  return Math.hypot(...p.map((part, at) => part - q[at]!));
};

test("colours with a meaning differ for those the theme is for", () => {
  const made: [string, string[]][] = [
    ["red-green", ["protanopia", "deuteranopia"]],
    ["blue-yellow", ["tritanopia"]],
  ];
  for (const [theme, kinds] of made) {
    const { colour } = looks.find((look) => look.theme === theme)!;
    const names = ["good", "bad", "allowed"];
    for (const kind of kinds) {
      for (const [at, one] of names.entries()) {
        for (const other of names.slice(at + 1)) {
          const apart = distance(colour(one), colour(other), WITHOUT[kind]!);
          assert.ok(apart >= 25, `${theme}, ${kind}: ${one} and ${other} are ${apart.toFixed(0)} apart`);
        }
      }
    }
  }
});

test("every font and size has its styles", () => {
  for (const { value } of FONTS) if (value !== DEFAULTS.font) assert.ok(css.includes(`:root[data-font="${value}"] {`), value);
  for (const { value } of SIZES) if (value !== DEFAULTS.size) assert.ok(css.includes(`:root[data-size="${value}"] {`), value);
});
