/** Puts a choice in its place among the picks of a slot. An empty one is taken out. */
export function withPick(picks: { [key in string]?: string[] }, key: string, at: number, choice: string) {
  const chosen = [...(picks[key] ?? [])];
  if (choice === "") chosen.splice(at, 1);
  else if (at < chosen.length) chosen[at] = choice;
  else chosen.push(choice);
  const { [key]: _, ...others } = picks;
  return chosen.length > 0 ? { ...others, [key]: chosen } : others;
}

export type Scores = [number | null, number | null, number | null, number | null, number | null, number | null];

/** Gives an attribute a score of the array. Whoever had it gets this one's old score. */
export function assign(scores: Scores, at: number, score: number | null): Scores {
  const next: Scores = [...scores];
  const before = score === null ? -1 : scores.indexOf(score);
  if (before !== -1) next[before] = scores[at];
  next[at] = score;
  return next;
}
