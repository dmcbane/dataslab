use std::fmt;

use crate::said::{Said, book, k, word};
use crate::{Attribute, Discipline, say};

/// Where a part of a number comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Base,
    Level,
    Class,
    Attribute(Attribute),
    Discipline(Discipline),
    /// What the core technique of a discipline adds by itself.
    CoreTechnique(Discipline),
    HitDice,
    /// The dice of earlier levels with the Constitution of then, where only the result is known.
    EarlierDice,
    /// Given back because a die never counts less than 1.
    DieMinimum,
    /// Given back because the total has a lower limit.
    Minimum,
    /// The hit dice of this level weren't better than the maximum before.
    LowRoll(usize),
    /// Attribute points taken by radiation and the like.
    Lost,
    /// A word of our own that was listed with [`k`].
    Own(&'static str),
    /// A focus, an item or anything else with a name.
    Named(String),
}

impl Source {
    pub fn said(&self) -> Said {
        let own = |english| Said::of(word(english));
        match self {
            Self::Base => own(k("base")),
            Self::Level => own(k("level")),
            Self::Class => own(k("class")),
            Self::Attribute(attribute) => Said::of(*attribute),
            Self::Discipline(discipline) => Said::of(*discipline),
            Self::CoreTechnique(discipline) => say!("{discipline} core technique", discipline),
            Self::HitDice => own(k("rolled")),
            Self::EarlierDice => own(k("dice and Constitution so far")),
            Self::DieMinimum => own(k("minimum of 1 a die")),
            Self::Minimum => own(k("minimum")),
            Self::LowRoll(level) => say!("low roll at level {level}", level),
            Self::Lost => own(k("lost")),
            Self::Own(english) => own(english),
            Self::Named(name) => Said::of(book(name)),
        }
    }
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.said())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub source: Source,
    pub value: i32,
}

/// A bonus from something the engine doesn't know by itself, such as a focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bonus {
    pub name: String,
    pub value: i32,
}

impl Bonus {
    pub fn new(name: impl Into<String>, value: i32) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }
}

/// A number together with what it's made of. Parts that add nothing are left out.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(into = "Shown")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, as = "Shown"))]
pub struct Total {
    parts: Vec<Part>,
}

impl Total {
    pub fn value(&self) -> i32 {
        self.parts.iter().map(|part| part.value).sum()
    }

    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    pub(crate) fn with(mut self, source: Source, value: i32) -> Self {
        if value != 0 {
            self.parts.push(Part { source, value });
        }
        self
    }

    /// Like `with`, but adds to the part that has the same source already.
    pub(crate) fn plus(mut self, source: Source, value: i32) -> Self {
        match self.parts.iter_mut().find(|part| part.source == source) {
            Some(part) => {
                part.value += value;
                self.parts.retain(|part| part.value != 0);
                self
            }
            None => self.with(source, value),
        }
    }

    pub(crate) fn at_least(self, minimum: i32) -> Self {
        let missing = (minimum - self.value()).max(0);
        self.with(Source::Minimum, missing)
    }
}

/// For the screens: the value and its parts in words.
#[derive(serde::Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
struct Shown {
    value: i32,
    parts: Vec<Line>,
}

#[derive(serde::Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "TotalPart"))]
struct Line {
    source: Said,
    value: i32,
}

impl From<Total> for Shown {
    fn from(total: Total) -> Self {
        let line = |part: &Part| Line {
            source: part.source.said(),
            value: part.value,
        };
        Self {
            value: total.value(),
            parts: total.parts.iter().map(line).collect(),
        }
    }
}

impl fmt::Display for Total {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.value())?;
        for (i, Part { source, value }) in self.parts.iter().enumerate() {
            let sign = match (i, *value < 0) {
                (0, false) => " = ",
                (0, true) => " = -",
                (_, false) => " + ",
                (_, true) => " - ",
            };
            write!(f, "{sign}{} {source}", value.unsigned_abs())?;
        }
        Ok(())
    }
}
