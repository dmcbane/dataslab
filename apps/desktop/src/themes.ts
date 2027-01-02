import { contrast, lighten, luminance } from "./colours.ts";

/** The colours of a theme, by their names in style.css. */
export const COLOURS = [
  { value: "ink", label: "Text" },
  { value: "quiet", label: "Less important text" },
  { value: "panel", label: "Panels" },
  { value: "ground", label: "Background" },
  { value: "accent", label: "Buttons and links" },
  { value: "on-accent", label: "Text on buttons" },
  { value: "edge", label: "Edges of buttons and fields" },
  { value: "line", label: "Lines" },
  { value: "good", label: "Done" },
  { value: "allowed", label: "Allowed by the GM" },
  { value: "bad", label: "Warnings" },
  { value: "bad-ground", label: "Behind warnings" },
] as const;
export type Colour = (typeof COLOURS)[number]["value"];
export type Colours = Record<Colour, string>;

/** Those that the app has styles for. */
export const BUILT_IN_FONTS = ["system", "mono", "dyslexic"] as const;
export type Font = (typeof BUILT_IN_FONTS)[number];
/** One that's installed on the computer, by its name. */
export type Installed = `family:${string}`;

export const isInstalled = (font: unknown): font is Installed =>
  typeof font === "string" && /^family:[^\p{Cc}]{1,100}$/u.test(font);
const isFont = (font: unknown): font is Font | Installed => BUILT_IN_FONTS.some((one) => one === font) || isInstalled(font);

export const nameOfFont = (font: Installed) => font.slice("family:".length);
/** For the style sheet. If it's gone, the system's takes its place. */
export const familyOf = (font: Installed) => `"${nameOfFont(font).replace(/["\\]/g, "\\$&")}", system-ui, sans-serif`;

export type OwnId = `own-${number}`;
export type OwnTheme = {
  id: OwnId;
  name: string;
  /** Each as "#rrggbb". */
  colours: Colours;
  /** Whether the picture is behind it. */
  picture: boolean;
  /** `null` for the one in the preferences. */
  font: Font | Installed | null;
};
export type Look = Pick<OwnTheme, "colours" | "picture" | "font">;

/** Which colour has to be readable on which, the contrast that WCAG asks for (of text, and of edges), and what it's for. */
export const PAIRS: [Colour, Colour, number, string][] = [
  ["ink", "panel", 4.5, "Text on panels"],
  ["quiet", "panel", 4.5, "Less important text on panels"],
  ["accent", "panel", 4.5, "Links on panels"],
  ["bad", "panel", 4.5, "Warnings on panels"],
  ["good", "panel", 4.5, "“Done” on panels"],
  ["allowed", "panel", 4.5, "“Allowed by the GM” on panels"],
  ["ink", "bad-ground", 4.5, "Text of warnings"],
  ["on-accent", "accent", 4.5, "Text on buttons"],
  ["on-accent", "bad", 4.5, "Text on buttons that delete"],
  ["ink", "ground", 4.5, "Text on the background"],
  ["quiet", "ground", 4.5, "Less important text on the background"],
  ["edge", "panel", 3, "Edges of buttons and fields"],
  ["accent", "ground", 3, "Filled part of bars"],
  ["bad", "ground", 3, "Filled part of bars that warn"],
];

export const isHex = (text: unknown): text is string => typeof text === "string" && /^#[0-9a-f]{6}$/i.test(text);

/** A copy to change, with a name that none of the others has. */
export function copyOf(name: string, { colours, picture, font }: Look, others: OwnTheme[]): OwnTheme {
  const base = name.replace(/ \(copy( \d+)?\)$/, "");
  let free = `${base} (copy)`;
  for (let number = 2; others.some((other) => other.name === free); number++) free = `${base} (copy ${number})`;
  const last = Math.max(0, ...others.map(({ id }) => Number(id.slice(4))));
  return { id: `own-${last + 1}`, name: free, colours: { ...colours }, picture, font };
}

/** Takes what makes sense. Colours that are missing are those of `otherwise`. */
export function parseOwn(kept: unknown, otherwise: Colours): OwnTheme[] {
  const found: OwnTheme[] = [];
  for (const one of Array.isArray(kept) ? (kept as unknown[]) : []) {
    const { id, name, colours, picture, font } = (one ?? {}) as Record<string, unknown>;
    if (typeof id !== "string" || !/^own-[1-9]\d{0,8}$/.test(id) || typeof name !== "string") continue;
    if (found.some((other) => other.id === id)) continue;
    const given = (colours ?? {}) as Record<string, unknown>;
    const all = COLOURS.map(({ value }) => {
      const colour = given[value];
      return [value, isHex(colour) ? colour.toLowerCase() : otherwise[value]];
    });
    found.push({
      id: id as OwnId,
      name,
      colours: Object.fromEntries(all) as Colours,
      picture: picture !== false,
      font: isFont(font) ? font : null,
    });
  }
  return found;
}

/** The styles of an own theme, for the whole page. `night` has the colours of the built-in dark theme. */
export function propertiesOf({ colours, picture }: OwnTheme, night: Colours): Record<string, string> {
  // Some systems draw some fields themselves, light or dark, with the text of the theme on them.
  const scheme = luminance(colours.ink) > luminance(colours.panel) ? "dark" : "light";
  // The picture is dark. So what's directly on it can't have the colours of a light theme.
  const onPicture: Colours =
    scheme === "dark" ? colours : { ...night, accent: lighten(colours.accent, [night.ground, night["on-accent"]], 4.5) };
  return {
    "--panels": scheme,
    "color-scheme": scheme === "light" && !picture ? "light" : "dark",
    ...Object.fromEntries(COLOURS.map(({ value }) => [`--${value}`, `light-dark(${colours[value]}, ${onPicture[value]})`])),
  };
}

/** What's hard to read. It's allowed, as everybody sees differently. */
export function problemsOf({ colours, picture }: Pick<Look, "colours" | "picture">): string[] {
  return PAIRS.flatMap(([ink, ground, wanted, what]) => {
    // Text is only directly on the background when the picture isn't. Bars have it in the panels too.
    if (picture && ground === "ground" && (ink === "ink" || ink === "quiet")) return [];
    const found = contrast(colours[ink], colours[ground]);
    if (found >= wanted) return [];
    // Rounded down, so it never says that it has what it needs.
    const shown = (Math.floor(found * 10) / 10).toFixed(1);
    return [`${what}: contrast ${shown}, better ${wanted} or more`];
  });
}

/** Whether somebody could still find the way to change them back: text, buttons under the mouse, and those that delete. */
export const isUsable = (colours: Colours) =>
  contrast(colours.ink, colours.panel) >= 3 &&
  contrast(colours.accent, colours.panel) >= 3 &&
  contrast(colours["on-accent"], colours.bad) >= 3;
