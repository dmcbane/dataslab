use std::fmt;

use crate::Error;
use crate::said::k;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Attribute {
    Strength,
    Dexterity,
    Constitution,
    Intelligence,
    Wisdom,
    Charisma,
}

impl Attribute {
    pub const ALL: [Self; 6] = [
        Self::Strength,
        Self::Dexterity,
        Self::Constitution,
        Self::Intelligence,
        Self::Wisdom,
        Self::Charisma,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Strength => k("Strength"),
            Self::Dexterity => k("Dexterity"),
            Self::Constitution => k("Constitution"),
            Self::Intelligence => k("Intelligence"),
            Self::Wisdom => k("Wisdom"),
            Self::Charisma => k("Charisma"),
        }
    }
}

impl fmt::Display for Attribute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// An attribute score from 3 to 18.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Score(u8);

impl Score {
    pub fn new(score: u8) -> Result<Self, Error> {
        match score {
            3..=18 => Ok(Self(score)),
            _ => Err(Error::Score(score)),
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }

    pub fn modifier(self) -> i32 {
        match self.0 {
            ..=3 => -2,
            4..=7 => -1,
            8..=13 => 0,
            14..=17 => 1,
            18.. => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attributes([Score; 6]);

impl Attributes {
    /// Scores in the order of [`Attribute`].
    pub fn new(scores: [u8; 6]) -> Result<Self, Error> {
        let mut all = [Score(10); 6];
        for (to, from) in all.iter_mut().zip(scores) {
            *to = Score::new(from)?;
        }
        Ok(Self(all))
    }

    pub fn score(&self, attribute: Attribute) -> Score {
        self.0[attribute as usize]
    }

    pub fn modifier(&self, attribute: Attribute) -> i32 {
        self.score(attribute).modifier()
    }

    /// The attribute with the higher modifier, the first if they're equal.
    pub(crate) fn better(&self, first: Attribute, second: Attribute) -> (Attribute, i32) {
        if self.modifier(second) > self.modifier(first) {
            (second, self.modifier(second))
        } else {
            (first, self.modifier(first))
        }
    }
}
