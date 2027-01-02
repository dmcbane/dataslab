import { said, t } from "./lang/words.ts";
import type { Paper } from "./types/Paper.ts";
import type { Total } from "./types/Total.ts";

const MINUS = "−";

export const signed = (value: number) => (value < 0 ? `${MINUS}${-value}` : `+${value}`);

/** Such as "16 base − 1 level". */
export const explain = (total: Total) =>
  total.parts
    .map(({ source, value }, at) => {
      const sign = value < 0 ? MINUS : "+";
      if (at === 0) return `${value < 0 ? MINUS : ""}${Math.abs(value)} ${said(source)}`;
      return `${sign} ${Math.abs(value)} ${said(source)}`;
    })
    .join(" ");

/** The book's text marks names of techniques and foci with asterisks. */
export function emphasis(text: string): { text: string; strong: boolean }[] {
  return text
    .split(/(\*[^*\s](?:[^*\n]*[^*\s])?\*)/)
    .filter((part) => part !== "")
    .map((part) =>
      part.length > 2 && part.startsWith("*") && part.endsWith("*")
        ? { text: part.slice(1, -1), strong: true }
        : { text: part, strong: false },
    );
}

/** A name for a file that Windows accepts too, and that Obsidian can link to. */
export function fileName(name: string, otherwise = t("campaign")) {
  const safe = name.trim().replace(/[\\/:*?"<>|#^[\]\u0000-\u001f]/g, "-").replace(/[. ]+$/, "");
  return safe === "" ? otherwise : safe;
}

/** What printers hold in most places where that language is spoken. */
export const paperFor = (language: string): Paper =>
  /-(US|CA|MX|PH|CL|CO|CR|GT|PA|PR|SV|VE)\b/i.test(language) ? "letter" : "a4";
