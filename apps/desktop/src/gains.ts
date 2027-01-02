import { t } from "./lang/words.ts";
import { named } from "./names.ts";
import type { Event } from "./types/Event.ts";
import type { FocusChoice } from "./types/FocusChoice.ts";
import type { Gain } from "./types/Gain.ts";
import type { Points } from "./types/Points.ts";

/** A level-up or training that isn't recorded yet. Training has no dice. */
export type Draft = { dice: (number | null)[] | null; gains: Gain[]; accepted: { [key in string]?: string } };

export const asEvent = ({ dice, gains, accepted }: Draft): Event =>
  dice === null ? { training: { gains, accepted } } : { level_up: { dice, gains, accepted } };

/** Whether throwing it away would lose anything. */
export const isStarted = ({ dice, gains }: Draft) => gains.length > 0 || (dice ?? []).some((die) => die !== null);

export const isFocus = (gain: Gain) => "focus" in gain.what;

/** Exchanges the first focus, or adds one at the end. */
export function withFocus(gains: Gain[], focus: FocusChoice | null): Gain[] {
  const at = gains.findIndex(isFocus);
  if (focus === null) return at === -1 ? gains : gains.toSpliced(at, 1);
  const gain: Gain = { what: { focus }, picks: {} };
  return at === -1 ? [...gains, gain] : gains.with(at, gain);
}

export const earlier = (gains: Gain[], at: number): Gain[] =>
  at === 0 ? gains : gains.toSpliced(at - 1, 2, gains[at], gains[at - 1]);

export function withChoice(gains: Gain[], at: number, key: string, choice: string | null): Gain[] {
  const { [key]: _, ...others } = gains[at].picks;
  return gains.with(at, { ...gains[at], picks: choice === null ? others : { ...others, [key]: choice } });
}

/** What saved points can be spent on, in words. */
export function pointsLeft({ general, expert, psychic, training, credit }: Points): string[] {
  const all: [n: number | undefined, text: (n: number) => string][] = [
    [general, (n) => t("{n} for anything", { n })],
    [expert, (n) => t("{n} for skills that are neither combat nor psychic", { n })],
    [psychic, (n) => t("{n} for psychic skills and techniques", { n })],
  ];
  for (const [name, left] of Object.entries(training)) {
    all.push([left, (n) => t("{n} for {skill} and its techniques", { n, skill: named(name) })]);
  }
  for (const [name, left] of Object.entries(credit)) {
    all.push([left, (n) => t("{n} for raising {what}", { n, what: named(name) })]);
  }
  return all.flatMap(([n, text]) => (n ? [text(n)] : []));
}
