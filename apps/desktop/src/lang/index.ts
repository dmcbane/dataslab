// The languages of the app. How to add a text or a language: docs/translations.md
import { createElement, Fragment, type ReactNode, useEffect } from "react";
import languages from "./languages.json";
import { language, MARKED, piecesOf, use, type Words } from "./words";

export { decimal, k, listed, name, said, sentences, t, tIn, tn } from "./words";

const files = import.meta.glob<Words>("./*/*.json", { eager: true, import: "default" });

/** Each by its own name, so that it's found in whatever language the app is. */
export const LANGUAGES: { code: string; name: string }[] = [
  { code: "en", name: "English" },
  ...languages,
  ...(import.meta.env.DEV ? [{ code: MARKED, name: "⟦Marked⟧" }] : []),
];

const wordsOf = (code: string): Words =>
  Object.assign({}, ...Object.entries(files).flatMap(([path, words]) => (path.startsWith(`./${code}/`) ? [words] : [])));

/** A newer version may have known more of them. */
export const spoken = (wanted: string) =>
  wanted === MARKED || LANGUAGES.some(({ code }) => code === wanted) ? wanted : "en";

/** Has everything said in this language from here on. Only for what everything else is in. */
export function useLanguage(wanted: string) {
  const code = spoken(wanted);
  // Before anything in it is drawn, so nothing is shown in two languages.
  if (language() !== code) use(code, wordsOf(code));
  useEffect(() => {
    document.documentElement.lang = code === MARKED ? "en" : code;
  }, [code]);
}

/** A sentence with elements in it: `rich("Costs {price} now", { price: <b>5</b> })`. */
export const rich = (text: string, values: Record<string, ReactNode>): ReactNode =>
  piecesOf(text, values).map((piece, at) => createElement(Fragment, { key: at }, piece));
