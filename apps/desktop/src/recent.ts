import { t } from "./lang/words.ts";

/** A campaign that was open before. Only its file knows more, and it may be gone by now. */
export type Recent = { name: string; path: string };

const MOST = 3;
const KEY = "dataslab-recent";

/** What makes no sense is left out. Fails if it's damaged. */
export function parse(text: string | null): Recent[] {
  const kept: unknown = JSON.parse(text ?? "[]");
  if (!Array.isArray(kept)) return [];
  return kept
    .filter((one): one is Recent => typeof one?.name === "string" && typeof one?.path === "string")
    .slice(0, MOST)
    .map(({ name, path }) => ({ name, path }));
}

/** The path tells them apart, as two may have the same name. */
export const without = (list: Recent[], path: string) => list.filter((one) => one.path !== path);

export const withRecent = (list: Recent[], { name, path }: Recent): Recent[] =>
  [{ name, path }, ...without(list, path)].slice(0, MOST);

export function loadRecent(): Recent[] {
  try {
    return parse(localStorage.getItem(KEY));
  } catch (cause) {
    throw new Error(t("The list of recent campaigns can't be read, so it starts anew. {why}", { why: String(cause) }), { cause });
  }
}

/** Fails if it can't be kept for the next time. */
export const keepRecent = (list: Recent[]) => localStorage.setItem(KEY, JSON.stringify(list));
