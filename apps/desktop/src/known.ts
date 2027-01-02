import { t } from "./lang/words.ts";
import { named } from "./names.ts";
import type { KnownFocus } from "./types/KnownFocus.ts";
import type { Points } from "./types/Points.ts";
import type { Snapshot } from "./types/Snapshot.ts";

const NONE: Points = { general: 0, expert: 0, psychic: 0, training: {}, credit: {} };

export type PointField = {
  label: string;
  /** `null` while nothing is known. */
  value: number | null;
  with: (value: number) => Points;
};

/** Which skill a focus is for. If there's only one it could be for, it's that one without asking. */
export const skillOf = (focus: KnownFocus, choices: string[] = []): string | null =>
  focus.skill ?? (choices.length === 1 ? choices[0] : null);

/** The kinds of saved skill points the character can have, or has. `choices` are the skills each focus could be for. */
export function pointFields(snapshot: Snapshot, choices: string[][]): PointField[] {
  const points = snapshot.unspent ?? NONE;
  const { training, credit } = points;
  const known = <Value>(value: Value) => (snapshot.unspent === null ? null : value);
  const can = (kind: string) => snapshot.class?.includes(kind) ?? false;
  const trained = snapshot.foci.flatMap((focus, at) => {
    const skill = skillOf(focus, choices[at]);
    return focus.name === "Psychic Training" && skill !== null ? [skill] : [];
  });
  const fields: PointField[] = [
    { label: t("For anything"), value: known(points.general), with: (general) => ({ ...points, general }) },
  ];
  if (can("expert") || points.expert > 0) {
    fields.push({
      label: t("For skills that are neither combat nor psychic"),
      value: known(points.expert),
      with: (expert) => ({ ...points, expert }),
    });
  }
  if (can("psychic") || points.psychic > 0) {
    fields.push({
      label: t("For psychic skills and techniques"),
      value: known(points.psychic),
      with: (psychic) => ({ ...points, psychic }),
    });
  }
  for (const name of new Set([...Object.keys(training), ...trained])) {
    fields.push({
      label: t("For {skill} and its techniques", { skill: named(name) }),
      value: known(training[name] ?? 0),
      with: (left) => ({ ...points, training: { ...training, [name]: left } }),
    });
  }
  for (const name of Object.keys(credit)) {
    fields.push({
      label: t("For raising {what}", { what: named(name) }),
      value: known(credit[name] ?? 0),
      with: (left) => ({ ...points, credit: { ...credit, [name]: left } }),
    });
  }
  return fields;
}

export const without = <Value>(all: Record<string, Value>, name: string): Record<string, Value> =>
  Object.fromEntries(Object.entries(all).filter(([key]) => key !== name));
