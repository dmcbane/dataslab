use std::fmt;

use crate::Error;

/// A character level from 1. The book's table ends at 10, but goes on at the GM's discretion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Level(u8);

impl Level {
    pub fn new(level: u8) -> Result<Self, Error> {
        match level {
            0 => Err(Error::Level),
            _ => Ok(Self(level)),
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// From 0, trained, to 4. Untrained isn't a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SkillLevel(u8);

impl SkillLevel {
    pub fn new(level: u8) -> Result<Self, Error> {
        match level {
            0..=4 => Ok(Self(level)),
            _ => Err(Error::SkillLevel(level)),
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Discipline {
    Biopsionics,
    Metapsionics,
    Precognition,
    Telekinesis,
    Telepathy,
    Teleportation,
}

impl Discipline {
    pub const ALL: [Self; 6] = [
        Self::Biopsionics,
        Self::Metapsionics,
        Self::Precognition,
        Self::Telekinesis,
        Self::Telepathy,
        Self::Teleportation,
    ];
}

impl fmt::Display for Discipline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Expert,
    Psychic,
    Warrior,
    Adventurer(Mix),
}

/// The two partial classes of an Adventurer. A partial psychic has one discipline for good.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mix {
    ExpertPsychic(Discipline),
    ExpertWarrior,
    PsychicWarrior(Discipline),
}

impl Class {
    pub fn is_partial_warrior(self) -> bool {
        matches!(
            self,
            Self::Adventurer(Mix::ExpertWarrior | Mix::PsychicWarrior(_))
        )
    }
}
