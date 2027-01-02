import { paperFor } from "./text.ts";
import type { Paper } from "./types/Paper.ts";

export type Theme = "system" | "light" | "dark" | "contrast" | "red-green" | "blue-yellow";
export type Font = "system" | "mono" | "dyslexic";
export type Size = "s" | "m" | "l" | "xl";

/** How one person likes the app, on this computer. Nothing of it is in a campaign. */
export type Preferences = {
  theme: Theme;
  font: Font;
  size: Size;
  /** `null` for that of the country, until one is chosen. */
  paper: Paper | null;
};

type Choices<Key> = { value: Key; label: string; hint?: string }[];

export const THEMES: Choices<Theme> = [
  { value: "system", label: "Like the system", hint: "Light or dark, whichever the computer is set to" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
  { value: "contrast", label: "High contrast", hint: "White on black, without the picture" },
  { value: "red-green", label: "No red and green", hint: "For deuteranopia and protanopia" },
  { value: "blue-yellow", label: "No blue and yellow", hint: "For tritanopia" },
];
export const FONTS: Choices<Font> = [
  { value: "system", label: "The system's" },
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

export const DEFAULTS: Preferences = { theme: "system", font: "system", size: "m", paper: null };

/** What makes no sense counts as not chosen, such as a theme of a newer version. Fails if it's damaged. */
export function parse(text: string | null): Preferences {
  const kept: unknown = JSON.parse(text ?? "null");
  const all = (typeof kept === "object" && kept !== null ? kept : {}) as Record<string, unknown>;
  const one = <Key extends string, Other>(choices: Choices<Key>, value: unknown, otherwise: Other) =>
    choices.find((choice) => choice.value === value)?.value ?? otherwise;
  return {
    theme: one(THEMES, all.theme, DEFAULTS.theme),
    font: one(FONTS, all.font, DEFAULTS.font),
    size: one(SIZES, all.size, DEFAULTS.size),
    paper: one(PAPERS, all.paper, DEFAULTS.paper),
  };
}

const KEY = "dataslab-preferences";
let now = DEFAULTS;
const listeners = new Set<() => void>();

const show = () => {
  // The styles are in style.css.
  Object.assign(document.documentElement.dataset, { theme: now.theme, font: now.font, size: now.size });
};

/** Before anything is drawn, so the window doesn't change its looks. Returns what went wrong, as the app works without them. */
export function loadPreferences(): Error | null {
  let trouble = null;
  try {
    now = parse(localStorage.getItem(KEY));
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
