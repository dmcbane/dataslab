use std::fmt;

use crate::{Attribute, Discipline};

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
    /// A focus, an item or anything else with a name.
    Named(String),
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Base => f.write_str("base"),
            Self::Level => f.write_str("level"),
            Self::Class => f.write_str("class"),
            Self::Attribute(attribute) => attribute.fmt(f),
            Self::Discipline(discipline) => discipline.fmt(f),
            Self::CoreTechnique(discipline) => write!(f, "{discipline} core technique"),
            Self::HitDice => f.write_str("rolled"),
            Self::EarlierDice => f.write_str("dice and Constitution so far"),
            Self::DieMinimum => f.write_str("minimum of 1 a die"),
            Self::Minimum => f.write_str("minimum"),
            Self::LowRoll(level) => write!(f, "low roll at level {level}"),
            Self::Lost => f.write_str("lost"),
            Self::Named(name) => f.write_str(name),
        }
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
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(
        export,
        type = "{ value: number, parts: Array<{ source: string, value: number }> }"
    )
)]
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
impl serde::Serialize for Total {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        #[derive(serde::Serialize)]
        struct Line {
            source: String,
            value: i32,
        }
        let parts: Vec<Line> = (self.parts.iter())
            .map(|part| Line {
                source: part.source.to_string(),
                value: part.value,
            })
            .collect();
        let mut total = serializer.serialize_struct("Total", 2)?;
        total.serialize_field("value", &self.value())?;
        total.serialize_field("parts", &parts)?;
        total.end()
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
