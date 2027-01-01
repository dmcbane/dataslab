use serde::Serialize;

use crate::Score;

/// How much a character carries, counted in items. Heavy things count as several.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Load {
    pub readied: u32,
    pub stowed: u32,
}

/// The most items that can be carried at each level of encumbrance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Limits {
    pub unencumbered: u32,
    pub light: u32,
    pub heavy: u32,
}

impl Limits {
    fn new(unencumbered: u32, step: u32) -> Self {
        Self {
            unencumbered,
            light: unencumbered + step,
            heavy: unencumbered + 2 * step,
        }
    }

    fn level(self, items: u32) -> EncumbranceLevel {
        if items <= self.unencumbered {
            EncumbranceLevel::Unencumbered
        } else if items <= self.light {
            EncumbranceLevel::Light
        } else if items <= self.heavy {
            EncumbranceLevel::Heavy
        } else {
            EncumbranceLevel::TooMuch
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EncumbranceLevel {
    Unencumbered,
    Light,
    Heavy,
    /// More than the rules allow anybody to carry.
    TooMuch,
}

impl EncumbranceLevel {
    /// Base movement, `None` if the load can't be carried at all.
    pub fn metres_per_round(self) -> Option<u32> {
        match self {
            Self::Unencumbered => Some(10),
            Self::Light => Some(7),
            Self::Heavy => Some(5),
            Self::TooMuch => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Carrying {
    pub load: Load,
    pub readied: Limits,
    pub stowed: Limits,
    pub level: EncumbranceLevel,
}

pub fn carrying(strength: Score, load: Load) -> Carrying {
    let strength = u32::from(strength.get());
    let readied = Limits::new(strength / 2, 2);
    let stowed = Limits::new(strength, 4);
    Carrying {
        load,
        readied,
        stowed,
        level: readied.level(load.readied).max(stowed.level(load.stowed)),
    }
}
