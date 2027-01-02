//! Rules engine for *Stars Without Number: Revised Edition* characters.
//!
//! No files, database or screens: values in, explained totals out. Where the rulebook leaves something
//! open, `docs/rulings.md` says how it's read here.

pub mod advance;
mod attributes;
mod class;
pub mod content;
pub mod creation;
pub mod document;
mod encumbrance;
mod error;
mod hit_points;
pub mod language;
mod numbers;
pub mod play;
pub mod said;
pub mod snapshot;
mod total;

pub use attributes::{Attribute, Attributes, Score};
pub use class::{Class, Discipline, Level, Mix, SkillLevel};
pub use encumbrance::{Carrying, EncumbranceLevel, Limits, Load, carrying};
pub use error::Error;
pub use hit_points::{HitPointRoll, maximum_hit_points, maximum_hit_points_since};
pub use numbers::{Save, attack_bonus, maximum_effort, save};
pub use total::{Bonus, Part, Source, Total};
