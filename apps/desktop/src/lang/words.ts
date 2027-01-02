// Says everything in the player's language. The English text is the key, and it's shown where a translation is
// missing. See docs/translations.md. Nothing here may need the browser, as node's tests read it too.
import type { Arg } from "../types/Arg.ts";
import type { Joint } from "../types/Joint.ts";
import type { Said } from "../types/Said.ts";

/** A text, or one for each form that a number asks for. */
export type Translation = string | Record<string, string>;
export type Words = Record<string, Translation>;
export type Values = Record<string, string | number>;

/** A made-up language for tests, which puts marks around every text that can be translated. */
export const MARKED = "x-marked";

let code = "en";
let words: Words = {};
let plural = new Intl.PluralRules("en");

const own = <Value>(from: Record<string, Value> | undefined, key: string) =>
  from && Object.hasOwn(from, key) ? from[key] : undefined;

export function use(language: string, itsWords: Words) {
  code = language;
  words = itsWords;
  plural = new Intl.PluralRules(language === MARKED ? "en" : language);
}

export const language = () => code;
const isEnglish = () => code === "en" || code === MARKED;
const shown = (text: string) => (code === MARKED && text ? `⟦${text}⟧` : text);

const numeral = (value: string | number) =>
  typeof value === "string" || isEnglish()
    ? String(value)
    : value.toLocaleString(code, { useGrouping: false, maximumFractionDigits: 20 });

/** With one digit after the point, or the comma: 4.5 or 4,5. */
export const decimal = (value: number) =>
  isEnglish() ? value.toFixed(1) : value.toLocaleString(code, { minimumFractionDigits: 1, maximumFractionDigits: 1 });

/** The marks are only around what's written here, so a name that's filled in without `name(…)` can be told. */
function pieces<Value>(template: string, values?: Record<string, Value>): (string | Value)[] {
  return template
    .split(/(\{\w+\})/)
    .filter((part) => part !== "")
    .map((part) => own(values, /^\{(\w+)\}$/.exec(part)?.[1] ?? "") ?? shown(part));
}
const filled = (template: string, values?: Values) => pieces(template, values).map(numeral).join("");

/** The text in the player's language, with its places still open and without marks. */
export function template(text: string): string {
  const found = own(words, text);
  return typeof found === "string" ? found : text;
}

/** `t("Raise {name}", { name })`. The text has to be written right there, as a tool collects them. */
export const t = (text: string, values?: Values) => filled(template(text), values);

/** For a word with two meanings: `tIn("paper", "Letter")`. */
export function tIn(context: string, text: string, values?: Values): string {
  const key = `${text} @${context}`;
  const found = template(key);
  return filled(found === key ? text : found, values);
}

/** What depends on a number: `tn(left, "{n} point left", "{n} points left")`. */
export function tn(n: number, one: string, many: string, values?: Values): string {
  const found = own(words, `${one} | ${many}`);
  const form = typeof found === "object" ? (own(found, plural.select(n)) ?? found.other) : undefined;
  return filled(form ?? (n === 1 ? one : many), { n, ...values });
}

/** The pieces of a sentence with more than text in it. Components use `rich` of lang/index.ts. */
export const piecesOf = <Value>(text: string, values: Record<string, Value>) => pieces(template(text), values);

/** Puts a text on the list of those to translate, for constants, which are made before the language is known.
    Where it's shown it needs `t(…)`. */
export const k = <Text extends string>(text: Text) => text;

/** The name of something in the book, which is English only so far. It's only for showing. */
export const name = (english: string) => shown(english);

function join(parts: string[], joint: Joint) {
  const comma = template(", ");
  const between = { comma, and: comma, or: template(" or "), sentences: template(". ") }[joint];
  const last = joint === "and" ? template(" and ") : between;
  return parts.reduce((text, part, at) => text + (at === parts.length - 1 ? last : between) + part);
}

/** Parts that are in the player's language already, with commas between them. */
export const listed = (parts: string[]) => (parts.length === 0 ? "" : join(parts, "comma"));
/** With a full stop between them, but none after the last one. */
export const sentences = (parts: string[]) => (parts.length === 0 ? "" : join(parts, "sentences"));

function part(arg: Arg): string | number {
  if (typeof arg !== "object") return arg;
  if ("english" in arg) return said(arg);
  if ("name" in arg) return name(arg.name);
  if ("word" in arg) return t(arg.word);
  return arg.list.length === 0 ? "" : join(arg.list.map((one) => numeral(part(one))), arg.with);
}

/** A message from Rust. */
export function said({ english, template, one, args = {} }: Said): string {
  if (code === "en" || !template) return english;
  const values: Values = {};
  for (const [place, arg] of Object.entries(args)) if (arg !== undefined) values[place] = part(arg);
  const { n } = values;
  return one && typeof n === "number" ? tn(n, one, template, values) : t(template, values);
}
