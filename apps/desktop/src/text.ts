import type { Total } from "./types/Total.ts";

const MINUS = "−";

export const signed = (value: number) => (value < 0 ? `${MINUS}${-value}` : `+${value}`);

/** Such as "16 base − 1 level". */
export const explain = (total: Total) =>
  total.parts
    .map(({ source, value }, at) => {
      const sign = value < 0 ? MINUS : "+";
      if (at === 0) return `${value < 0 ? MINUS : ""}${Math.abs(value)} ${source}`;
      return `${sign} ${Math.abs(value)} ${source}`;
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

/** A name for a file that Windows accepts too. */
export function fileName(name: string) {
  const safe = name.trim().replace(/[\\/:*?"<>|\u0000-\u001f]/g, "-").replace(/[. ]+$/, "");
  return safe === "" ? "campaign" : safe;
}
