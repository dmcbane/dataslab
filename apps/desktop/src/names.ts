import { k, name, t } from "./lang/words.ts";
import type { AdvanceStep } from "./types/AdvanceStep.ts";
import type { Area } from "./types/Area.ts";
import type { Attribute } from "./types/Attribute.ts";
import type { ClassChoice } from "./types/ClassChoice.ts";
import type { EncumbranceLevel } from "./types/EncumbranceLevel.ts";
import type { Health } from "./types/Health.ts";
import type { Place } from "./types/Place.ts";
import type { Status } from "./types/Status.ts";
import type { Step } from "./types/Step.ts";
import type { Until } from "./types/Until.ts";

// English, as constants are made before the language is known. Where they're shown, they need `t(…)`.

export const STEPS: Record<Step, string> = {
  attributes: k("Attributes"),
  background: k("Background"),
  class: k("Class"),
  foci: k("Foci"),
  powers: k("Psychic powers"),
  free_skill: k("Free skill"),
  hit_points: k("Hit points"),
  equipment: k("Equipment"),
  identity: k("Name and goal"),
};

export const AREAS: Record<Area, string> = {
  identity: k("Who it is"),
  attributes: k("Attributes"),
  skills: k("Skills"),
  foci: k("Foci"),
  powers: k("Psychic powers"),
  hit_points: k("Hit points"),
  equipment: k("Equipment"),
};

export const ADVANCE_STEPS: Record<AdvanceStep, string> = {
  hit_points: k("Hit points"),
  focus: k("Focus"),
  points: k("Skill points"),
  harm: k("Attribute points"),
};

export const HEALTH: Record<Health, string> = {
  well: k("Up and about"),
  unconscious: k("Unconscious"),
  dying: k("Mortally wounded"),
  frail: k("Stabilized, but frail"),
  dead: k("Dead"),
};

export const PLACES: Record<Place, string> = { readied: k("Readied"), stowed: k("Stowed"), elsewhere: k("Elsewhere") };

/** The same within a line. */
export const PLACED: Record<Place, string> = { readied: k("readied"), stowed: k("stowed"), elsewhere: k("elsewhere") };

/** How much it is, and how far somebody gets with it. */
export const LOADS: Record<EncumbranceLevel, string> = {
  unencumbered: k("Unencumbered, 10 m with a Move action."),
  light: k("Lightly encumbered, 7 m with a Move action."),
  heavy: k("Heavily encumbered, 5 m with a Move action."),
  too_much: k("More than anybody can carry."),
};

export const UNTIL: Record<Until, string> = {
  in_use: k("While it's in use"),
  scene: k("For the scene"),
  day: k("For the day"),
};

/** The same within a line. */
export const LASTING: Record<Until, string> = {
  in_use: k("while it's in use"),
  scene: k("for the scene"),
  day: k("for the day"),
};

export const STATUS: Record<Status, string> = {
  to_do: k("To do"),
  unfinished: k("Unfinished"),
  breaks_rule: k("Breaks a rule"),
  allowed: k("Allowed"),
  done: k("Done"),
  optional: k("Optional"),
};

/** In the order of the scores. */
export const ATTRIBUTES: Attribute[] = [
  k("Strength"),
  k("Dexterity"),
  k("Constitution"),
  k("Intelligence"),
  k("Wisdom"),
  k("Charisma"),
];

/** Something to choose, by its English name: an attribute, or something in the book. */
export const named = (english: string) =>
  ATTRIBUTES.some((attribute) => attribute === english) ? t(english) : name(english);

export const CLASSES: Record<ClassChoice, { name: string; what: string }> = {
  expert: {
    name: k("Expert"),
    what: k(
      "Rerolls a failed skill check once per scene. Gains a free focus that isn't for combat, and an extra skill point each level.",
    ),
  },
  psychic: {
    name: k("Psychic"),
    what: k("Begins with two psychic skills, or one of them at level 1, and can learn them all."),
  },
  warrior: {
    name: k("Warrior"),
    what: k(
      "Once per scene, turns a miss into a hit or a hit taken into a miss. Gains a free combat focus, 2 extra hit points each level and a better attack bonus.",
    ),
  },
  expert_psychic: {
    name: k("Adventurer: Expert and Psychic"),
    what: k(
      "Has one psychic skill only. Gains a free focus that isn't for combat, and an extra skill point each level.",
    ),
  },
  expert_warrior: {
    name: k("Adventurer: Expert and Warrior"),
    what: k(
      "Gains a free focus that isn't for combat, and an extra skill point each level. Also a free combat focus, 2 extra hit points each level and a better attack bonus.",
    ),
  },
  psychic_warrior: {
    name: k("Adventurer: Psychic and Warrior"),
    what: k(
      "Has one psychic skill only. Gains a free combat focus, 2 extra hit points each level and a better attack bonus.",
    ),
  },
};
