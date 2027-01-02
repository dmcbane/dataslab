import { fromComputed } from "./colours.ts";
import { paperFor } from "./text.ts";
import {
  COLOURS,
  type Colours,
  familyOf,
  type Font,
  isInstalled,
  isUsable,
  type Look,
  type OwnId,
  type OwnTheme,
  parseOwn,
  propertiesOf,
} from "./themes.ts";
import type { Paper } from "./types/Paper.ts";

export type BuiltIn = "system" | "light" | "dark" | "contrast" | "red-green" | "blue-yellow";
export type Theme = BuiltIn | OwnId;
export type Size = "s" | "m" | "l" | "xl";

/** How one person likes the app, on this computer. Nothing of it is in a campaign. */
export type Preferences = {
  theme: Theme;
  font: Font;
  size: Size;
  /** `null` for that of the country, until one is chosen. */
  paper: Paper | null;
  /** The themes somebody made. */
  own: OwnTheme[];
};

type Choices<Key> = { value: Key; label: string; hint?: string }[];

export const THEMES: Choices<BuiltIn> = [
  { value: "system", label: "Like the system", hint: "Light or dark, whichever the computer is set to" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
  { value: "contrast", label: "High contrast", hint: "White on black, without the picture" },
  { value: "red-green", label: "No red and green", hint: "For deuteranopia and protanopia" },
  { value: "blue-yellow", label: "No blue and yellow", hint: "For tritanopia" },
];
export const FONTS: Choices<Font> = [
  { value: "system", label: "The system font", hint: "The one that's set on this computer" },
  { value: "mono", label: "Monospace" },
  { value: "dyslexic", label: "OpenDyslexic", hint: "Made for people with dyslexia" },
];
export const SIZES: Choices<Size> = [
  { value: "s", label: "Small" },
  { value: "m", label: "Medium" },
  { value: "l", label: "Large" },
  { value: "xl", label: "Very large" },
];
export const PAPERS: Choices<Paper> = [
  { value: "a4", label: "A4" },
  { value: "letter", label: "Letter" },
];

export const DEFAULTS: Preferences = { theme: "system", font: "system", size: "m", paper: null, own: [] };

const GREY = Object.fromEntries(COLOURS.map(({ value }) => [value, "#808080"])) as Colours;

/** What makes no sense counts as not chosen, such as a theme of a newer version. Fails if it's damaged.
    Colours that are missing in an own theme are those of `otherwise`. */
export function parse(text: string | null, otherwise: Colours = GREY): Preferences {
  const kept: unknown = JSON.parse(text ?? "null");
  const all = (typeof kept === "object" && kept !== null ? kept : {}) as Record<string, unknown>;
  const one = <Key extends string, Other>(choices: Choices<Key>, value: unknown, otherwise: Other) =>
    choices.find((choice) => choice.value === value)?.value ?? otherwise;
  const own = parseOwn(all.own, otherwise);
  return {
    theme: own.find(({ id }) => id === all.theme)?.id ?? one(THEMES, all.theme, DEFAULTS.theme),
    font: one(FONTS, all.font, DEFAULTS.font),
    size: one(SIZES, all.size, DEFAULTS.size),
    paper: one(PAPERS, all.paper, DEFAULTS.paper),
    own,
  };
}

const KEY = "dataslab-preferences";
let now = DEFAULTS;
const listeners = new Set<() => void>();

/** The change that takes an own theme away. If it's the one that's shown, the default takes its place. */
export const withoutTheme = ({ theme, own }: Preferences, id: OwnId): Pick<Preferences, "theme" | "own"> => ({
  theme: theme === id ? DEFAULTS.theme : theme,
  own: own.filter((one) => one.id !== id),
});

/** The colours of the built-in dark theme, which own themes need on the picture. */
let night = GREY;

/** The styles for the preferences themselves, if the theme would make them unusable: those of the dark theme. */
export function rescue({ theme, own }: Preferences): Record<string, string> | undefined {
  const shown = own.find(({ id }) => id === theme);
  return shown && !isUsable(shown.colours) ? propertiesOf({ ...shown, colours: night }, night) : undefined;
}

/** The styles of built-in themes are in style.css. Those of own ones are set here. */
const dress = (theme: Theme) => {
  const { dataset, style } = document.documentElement;
  const own = now.own.find(({ id }) => id === theme);
  dataset.theme = own ? "own" : theme;
  dataset.picture = own?.picture === false ? "none" : "shown";
  const properties = own ? propertiesOf(own, night) : {};
  const font = own?.font ?? now.font;
  if (isInstalled(font)) properties["font-family"] = familyOf(font);
  dataset.font = isInstalled(font) ? "installed" : font;
  for (const name of ["--panels", "color-scheme", "font-family", ...COLOURS.map(({ value }) => `--${value}`)]) {
    const value = properties[name];
    if (value === undefined) style.removeProperty(name);
    else style.setProperty(name, value);
  }
};
const show = () => {
  dress(now.theme);
  document.documentElement.dataset.size = now.size;
};

/** How a theme looks in its panels right now. Nobody sees the change, as nothing is drawn in between. */
export function looksOf(theme: BuiltIn): Look {
  dress(theme);
  const probe = document.createElement("div");
  probe.className = "panel";
  document.body.append(probe);
  try {
    const colours = COLOURS.map(({ value }) => {
      probe.style.setProperty("color", `var(--${value})`);
      return [value, fromComputed(getComputedStyle(probe).color)];
    });
    return {
      colours: Object.fromEntries(colours) as Colours,
      picture: getComputedStyle(document.body, "::before").content !== "none",
      font: null,
    };
  } finally {
    probe.remove();
    dress(now.theme);
  }
}

/** Before anything is drawn, so the window doesn't change its looks. Returns what went wrong, as the app works without them. */
export function loadPreferences(): Error | null {
  let trouble = null;
  try {
    night = looksOf("dark").colours;
    now = parse(localStorage.getItem(KEY), night);
  } catch (cause) {
    trouble = new Error(`Your preferences can't be read, so choose them again. ${cause}`, { cause });
  }
  show();
  return trouble;
}

/** They count at once. Fails if they can't be kept for the next time. */
export function prefer(change: Partial<Preferences>) {
  now = { ...now, ...change };
  show();
  for (const tell of listeners) tell();
  localStorage.setItem(KEY, JSON.stringify(now));
}

export const preferences = () => now;
export const onPreferences = (tell: () => void) => {
  listeners.add(tell);
  return () => void listeners.delete(tell);
};

export const paperOf = ({ paper }: Preferences) => paper ?? paperFor(navigator.language);
