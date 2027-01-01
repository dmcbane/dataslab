import type { AdvanceStep } from "./types/AdvanceStep";
import type { Area } from "./types/Area";
import type { Attribute } from "./types/Attribute";
import type { ClassChoice } from "./types/ClassChoice";
import type { EncumbranceLevel } from "./types/EncumbranceLevel";
import type { Health } from "./types/Health";
import type { Place } from "./types/Place";
import type { Status } from "./types/Status";
import type { Step } from "./types/Step";
import type { Until } from "./types/Until";

export const STEPS: Record<Step, string> = {
  attributes: "Attributes",
  background: "Background",
  class: "Class",
  foci: "Foci",
  powers: "Psychic powers",
  free_skill: "Free skill",
  hit_points: "Hit points",
  equipment: "Equipment",
  identity: "Name and goal",
};

export const AREAS: Record<Area, string> = {
  identity: "Who it is",
  attributes: "Attributes",
  skills: "Skills",
  foci: "Foci",
  powers: "Psychic powers",
  hit_points: "Hit points",
  equipment: "Equipment",
};

export const ADVANCE_STEPS: Record<AdvanceStep, string> = {
  hit_points: "Hit points",
  focus: "Focus",
  points: "Skill points",
  harm: "Attribute points",
};

export const HEALTH: Record<Health, string> = {
  well: "Up and about",
  unconscious: "Unconscious",
  dying: "Mortally wounded",
  frail: "Stabilized, but frail",
  dead: "Dead",
};

export const PLACES: Record<Place, string> = { readied: "Readied", stowed: "Stowed", elsewhere: "Elsewhere" };

export const LOADS: Record<EncumbranceLevel, string> = {
  unencumbered: "Unencumbered",
  light: "Lightly encumbered",
  heavy: "Heavily encumbered",
  too_much: "More than anybody can carry",
};

export const UNTIL: Record<Until, string> = {
  in_use: "While it's in use",
  scene: "For the scene",
  day: "For the day",
};

export const STATUS: Record<Status, string> = {
  to_do: "To do",
  unfinished: "Unfinished",
  breaks_rule: "Breaks a rule",
  allowed: "Allowed",
  done: "Done",
  optional: "Optional",
};

/** In the order of the scores. */
export const ATTRIBUTES: Attribute[] = ["Strength", "Dexterity", "Constitution", "Intelligence", "Wisdom", "Charisma"];

const EXPERT = "a free focus that isn't for combat, and an extra skill point each level";
const WARRIOR = "a free combat focus, 2 extra hit points each level and a better attack bonus";

export const CLASSES: Record<ClassChoice, { name: string; what: string }> = {
  expert: { name: "Expert", what: `Rerolls a failed skill check once per scene. Gains ${EXPERT}.` },
  psychic: { name: "Psychic", what: "Begins with two psychic skills, or one of them at level 1, and can learn them all." },
  warrior: {
    name: "Warrior",
    what: `Once per scene, turns a miss into a hit or a hit taken into a miss. Gains ${WARRIOR}.`,
  },
  expert_psychic: { name: "Adventurer: Expert and Psychic", what: `Has one psychic skill only. Gains ${EXPERT}.` },
  expert_warrior: { name: "Adventurer: Expert and Warrior", what: `Gains ${EXPERT}. Also ${WARRIOR}.` },
  psychic_warrior: { name: "Adventurer: Psychic and Warrior", what: `Has one psychic skill only. Gains ${WARRIOR}.` },
};
