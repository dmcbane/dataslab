//! Making a character by the book's steps.
//!
//! A [`Creation`] holds only what was chosen and rolled. [`review`] works out everything else: how far each
//! step is, what can still be chosen, and the sheet. It never fails, as half-finished characters are normal.

pub(crate) mod picks;
mod random;
pub(crate) mod review;
pub(crate) mod sheet;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Attribute, Class, Discipline, Mix};

pub use picks::{Slot, SlotKind};
pub use random::at_random;
pub use review::{ARRAY, Note, Review, Status, Step, StepReport, review};
pub use sheet::{Attack, AttributeLine, FocusLine, Item, Sheet, SkillLine};

/// The choices and rolls a character is made of. Any of them may be missing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(default, deny_unknown_fields)]
pub struct Creation {
    pub name: String,
    pub goal: String,
    pub attributes: Option<AttributeChoice>,
    pub background: Option<String>,
    pub training: Option<Training>,
    pub class: Option<ClassChoice>,
    pub foci: Foci,
    pub hit_die: Option<u8>,
    pub equipment: Option<Equipment>,
    /// What was chosen for each [`Slot`], by its key. Choices for slots that are gone stay, so going back to an
    /// earlier class or background brings them back.
    pub picks: BTreeMap<String, Vec<String>>,
    /// Broken rules the GM allows, by the key of the note, with the reason.
    pub accepted: BTreeMap<String, String>,
}

impl Creation {
    /// Whether they're the same but for name and goal, which no rule depends on.
    pub fn has_same_choices(&self, other: &Self) -> bool {
        let named = Self {
            name: other.name.clone(),
            goal: other.goal.clone(),
            ..self.clone()
        };
        named == *other
    }
}

/// Scores in the order of [`Attribute`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum AttributeChoice {
    Rolled {
        scores: [Option<u8>; 6],
        /// Changed to 14.
        raised: Option<Attribute>,
    },
    Array {
        scores: [Option<u8>; 6],
    },
}

/// How the skills of the background are gained.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Training {
    Quick,
    /// Two results of the learning table, counted from 1.
    Pick {
        learning: [Option<u8>; 2],
    },
    /// Three rolls, in order.
    Roll {
        rolls: Vec<TableRoll>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct TableRoll {
    pub table: Table,
    pub result: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Table {
    Growth,
    Learning,
}

/// A class before the disciplines are chosen. The last three are Adventurers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ClassChoice {
    Expert,
    Psychic,
    Warrior,
    ExpertPsychic,
    ExpertWarrior,
    PsychicWarrior,
}

impl ClassChoice {
    /// Also partly.
    pub fn is_expert(self) -> bool {
        matches!(
            self,
            Self::Expert | Self::ExpertPsychic | Self::ExpertWarrior
        )
    }

    /// Also partly.
    pub fn is_warrior(self) -> bool {
        matches!(
            self,
            Self::Warrior | Self::ExpertWarrior | Self::PsychicWarrior
        )
    }

    /// Also partly.
    pub fn is_psychic(self) -> bool {
        matches!(
            self,
            Self::Psychic | Self::ExpertPsychic | Self::PsychicWarrior
        )
    }

    /// For what doesn't depend on the discipline of a partial psychic.
    fn class_of_any_discipline(self) -> Class {
        let any = Discipline::ALL[0];
        self.class(Some(any)).expect("the discipline is there")
    }

    /// `None` while a partial psychic has no discipline.
    fn class(self, discipline: Option<Discipline>) -> Option<Class> {
        Some(match self {
            Self::Expert => Class::Expert,
            Self::Psychic => Class::Psychic,
            Self::Warrior => Class::Warrior,
            Self::ExpertPsychic => Class::Adventurer(Mix::ExpertPsychic(discipline?)),
            Self::ExpertWarrior => Class::Adventurer(Mix::ExpertWarrior),
            Self::PsychicWarrior => Class::Adventurer(Mix::PsychicWarrior(discipline?)),
        })
    }
}

/// The focus everybody gets, and those of the classes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(default, deny_unknown_fields)]
pub struct Foci {
    pub free: Option<FocusChoice>,
    pub expert: Option<FocusChoice>,
    pub warrior: Option<FocusChoice>,
}

/// Choosing the same focus twice gives its second level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct FocusChoice {
    pub name: String,
    /// Take a repeatable focus anew for another skill instead of its second level.
    #[serde(default)]
    pub again: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Equipment {
    Package {
        name: String,
    },
    /// 2d6 times 100 credits, and what's bought with them.
    Credits {
        dice: [Option<u8>; 2],
        bought: Vec<Purchase>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Purchase {
    pub item: String,
    pub count: u32,
}
