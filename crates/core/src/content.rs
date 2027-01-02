//! What game content looks like. The content itself comes from files, see the crate `dataslab-content` and
//! `docs/content-format.md`.

use std::fmt;
use std::str::FromStr;

use serde::de::{self, Deserialize, Deserializer, SeqAccess, Visitor};

use crate::said::{Arg, IntoArg, Joint, book, k, list, word};
use crate::say;
use crate::{Attribute, Discipline};

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Content {
    pub title: String,
    /// Whose content it is and how it may be used. To be shown in the app.
    pub notice: String,
    pub skills: Vec<Skill>,
    pub backgrounds: Vec<Background>,
    pub foci: Vec<Focus>,
    pub techniques: Vec<Technique>,
    pub armor: Vec<Armor>,
    pub weapons: Vec<Weapon>,
    pub gear: Vec<Gear>,
    pub packages: Vec<Package>,
}

impl Content {
    /// The price of armor, a weapon or gear. `None` if there's nothing of that name.
    pub fn price(&self, name: &str) -> Option<Price> {
        let armor = self.armor.iter().map(|entry| (&entry.name, entry.cost));
        let weapons = self.weapons.iter().map(|entry| (&entry.name, entry.cost));
        let gear = self.gear.iter().map(|entry| (&entry.name, entry.cost));
        armor
            .chain(weapons)
            .chain(gear)
            .find(|(entry, _)| *entry == name)
            .map(|(_, price)| price)
    }
}

/// What every entry has.
pub trait Entry {
    fn name(&self) -> &str;
    /// The page of the book it's from.
    fn page(&self) -> u16;
    /// The book's text, with `*emphasis*` and a blank line between paragraphs. Packages have none.
    fn text(&self) -> Option<&str>;
}

macro_rules! entries {
    ($($entry:ty: $text:expr),* $(,)?) => {$(
        impl Entry for $entry {
            fn name(&self) -> &str {
                &self.name
            }
            fn page(&self) -> u16 {
                self.page
            }
            fn text(&self) -> Option<&str> {
                let text: fn(&Self) -> Option<&str> = $text;
                text(self)
            }
        }
    )*};
}
entries!(
    Skill: |entry| Some(&entry.text),
    Background: |entry| Some(&entry.text),
    Focus: |entry| Some(&entry.text),
    Technique: |entry| Some(&entry.text),
    Armor: |entry| Some(&entry.text),
    Weapon: |entry| Some(&entry.text),
    Gear: |entry| Some(&entry.text),
    Package: |_| None,
);

fn one() -> u32 {
    1
}

// Skills

/// Psychic skills aren't among them, they're [`Discipline`]s.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Skill {
    pub name: String,
    pub page: u16,
    pub text: String,
    pub kind: SkillKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SkillKind {
    General,
    Combat,
}

/// A skill to gain, or the choice of one.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(into = "String")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, type = "string"))]
pub enum SkillPick {
    Skill(String),
    OneOf(Vec<String>),
    /// Any but psychic ones.
    Any,
    AnyCombat,
    /// Neither combat nor psychic.
    AnyNonCombat,
    AnyPsychic,
}

impl SkillPick {
    /// The skills it mentions by name.
    pub fn names(&self) -> &[String] {
        match self {
            Self::Skill(name) => std::slice::from_ref(name),
            Self::OneOf(names) => names,
            Self::Any | Self::AnyCombat | Self::AnyNonCombat | Self::AnyPsychic => &[],
        }
    }
}

impl FromStr for SkillPick {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        match text {
            "any" => Ok(Self::Any),
            "any combat" => Ok(Self::AnyCombat),
            "any non-combat" => Ok(Self::AnyNonCombat),
            "any psychic" => Ok(Self::AnyPsychic),
            _ if text.starts_with("any ") => Err(format!("`{text}` isn't a kind of skill")),
            _ => Ok(Self::Skill(text.to_owned())),
        }
    }
}

impl IntoArg for SkillPick {
    fn into_arg(self) -> Arg {
        match self {
            Self::Skill(name) => book(name),
            Self::OneOf(names) => list(names.into_iter().map(book), Joint::Or),
            Self::Any => word(k("any")),
            Self::AnyCombat => word(k("any combat")),
            Self::AnyNonCombat => word(k("any non-combat")),
            Self::AnyPsychic => word(k("any psychic")),
        }
    }
}

impl fmt::Display for SkillPick {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Skill(name) => f.write_str(name),
            Self::OneOf(names) => f.write_str(&names.join(" or ")),
            Self::Any => f.write_str("any"),
            Self::AnyCombat => f.write_str("any combat"),
            Self::AnyNonCombat => f.write_str("any non-combat"),
            Self::AnyPsychic => f.write_str("any psychic"),
        }
    }
}

impl<'de> Deserialize<'de> for SkillPick {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Pick;
        impl<'de> Visitor<'de> for Pick {
            type Value = SkillPick;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a skill, a list of skills to choose from, or `any`")
            }

            fn visit_str<E: de::Error>(self, text: &str) -> Result<SkillPick, E> {
                text.parse().map_err(E::custom)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<SkillPick, A::Error> {
                let mut names = Vec::new();
                while let Some(name) = list.next_element()? {
                    names.push(name);
                }
                if names.len() < 2 {
                    return Err(de::Error::custom("a choice needs at least 2 skills"));
                }
                Ok(SkillPick::OneOf(names))
            }
        }
        deserializer.deserialize_any(Pick)
    }
}

// Backgrounds

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Background {
    pub name: String,
    pub page: u16,
    pub text: String,
    pub free_skill: SkillPick,
    /// Three, the free skill among them.
    pub quick_skills: Vec<SkillPick>,
    /// Results of a d6.
    pub growth: Vec<Growth>,
    /// Results of a d8.
    pub learning: Vec<SkillPick>,
}

/// A result of a background's growth table.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, type = "string"))]
#[serde(try_from = "String", into = "String")]
pub enum Growth {
    /// Points for any attribute.
    AnyAttribute(u8),
    /// Points for Strength, Dexterity or Constitution.
    Physical(u8),
    /// Points for Intelligence, Wisdom or Charisma.
    Mental(u8),
    Skill(SkillPick),
}

impl IntoArg for Growth {
    fn into_arg(self) -> Arg {
        match self {
            Self::AnyAttribute(points) => say!("+{points} any", points).into_arg(),
            Self::Physical(points) => say!("+{points} physical", points).into_arg(),
            Self::Mental(points) => say!("+{points} mental", points).into_arg(),
            Self::Skill(pick) => pick.into_arg(),
        }
    }
}

impl fmt::Display for Growth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AnyAttribute(points) => write!(f, "+{points} any"),
            Self::Physical(points) => write!(f, "+{points} physical"),
            Self::Mental(points) => write!(f, "+{points} mental"),
            Self::Skill(pick) => pick.fmt(f),
        }
    }
}

macro_rules! as_text {
    ($($written:ty),*) => {$(
        impl From<$written> for String {
            fn from(value: $written) -> Self {
                value.to_string()
            }
        }
    )*};
}
as_text!(SkillPick, Growth, Dice);

impl TryFrom<String> for Growth {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let Some(bonus) = text.strip_prefix('+') else {
            return text.parse().map(Self::Skill);
        };
        let unclear = || format!("`{text}` isn't like `+1 any`, `+2 physical` or `+2 mental`");
        let (points, attributes) = bonus.split_once(' ').ok_or_else(unclear)?;
        let points = digits(points).ok_or_else(unclear)?;
        match attributes {
            "any" => Ok(Self::AnyAttribute(points)),
            "physical" => Ok(Self::Physical(points)),
            "mental" => Ok(Self::Mental(points)),
            _ => Err(unclear()),
        }
    }
}

// Foci

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Focus {
    pub name: String,
    pub page: u16,
    pub text: String,
    pub kind: FocusKind,
    #[serde(default)]
    pub audience: Audience,
    /// Can be taken again for another skill.
    #[serde(default)]
    pub repeatable: bool,
    #[serde(rename = "level")]
    pub levels: Vec<FocusLevel>,
}

/// Decides who may take it as the free focus of their class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FocusKind {
    Combat,
    NonCombat,
    Psychic,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    #[default]
    Everyone,
    Psychics,
    NotPsychics,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct FocusLevel {
    pub text: String,
    /// What the engine works out by itself. Everything else is only in the text.
    #[serde(default)]
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    BonusSkill(SkillPick),
    HitPointsPerLevel(i32),
    /// Added to a psychic's maximum Effort.
    MaximumEffort(i32),
    /// The maximum Effort of somebody who isn't a psychic.
    FixedEffort(i32),
    /// Techniques for somebody who isn't a psychic.
    LoneTechniques(u32),
    /// Adds the level of this skill to the damage and Shock of attacks made with it.
    SkillDamage(String),
    /// Skill points a level for the discipline chosen with this focus.
    PsychicPointsPerLevel(u32),
    InnateArmorClass {
        base: i32,
        /// Adds half the character level, rounded up.
        #[serde(default)]
        half_level: bool,
    },
}

// Techniques

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Technique {
    pub name: String,
    pub page: u16,
    pub text: String,
    pub discipline: Discipline,
    /// 0 is the core technique of the discipline.
    pub level: u8,
    /// Works without another technique.
    pub stands_alone: bool,
    /// What a core technique does at skill levels 0 to 4.
    #[serde(default)]
    pub by_level: Vec<String>,
}

// Equipment

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Price {
    Credits(u32),
    NotListed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Encumbrance {
    Items(u32),
    /// Too heavy to carry, for vehicles and emplacements.
    Mounted,
}

/// Reads a whole number or the one word that may stand in its place.
fn number_or<'de, D: Deserializer<'de>>(
    deserializer: D,
    word: &'static str,
) -> Result<Option<u32>, D::Error> {
    struct NumberOr(&'static str);
    impl Visitor<'_> for NumberOr {
        type Value = Option<u32>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "a whole number from 0 or \"{}\"", self.0)
        }

        fn visit_i64<E: de::Error>(self, number: i64) -> Result<Self::Value, E> {
            u32::try_from(number)
                .map(Some)
                .map_err(|_| E::invalid_value(de::Unexpected::Signed(number), &self))
        }

        fn visit_u64<E: de::Error>(self, number: u64) -> Result<Self::Value, E> {
            u32::try_from(number)
                .map(Some)
                .map_err(|_| E::invalid_value(de::Unexpected::Unsigned(number), &self))
        }

        fn visit_str<E: de::Error>(self, text: &str) -> Result<Self::Value, E> {
            if text == self.0 {
                Ok(None)
            } else {
                Err(E::invalid_value(de::Unexpected::Str(text), &self))
            }
        }
    }
    deserializer.deserialize_any(NumberOr(word))
}

impl<'de> Deserialize<'de> for Price {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(number_or(deserializer, "not listed")?.map_or(Self::NotListed, Self::Credits))
    }
}

impl<'de> Deserialize<'de> for Encumbrance {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(number_or(deserializer, "mounted")?.map_or(Self::Mounted, Self::Items))
    }
}

/// Digits only. Rust's own parsing also takes a leading `+`.
fn digits<T: FromStr>(text: &str) -> Option<T> {
    let plain = text.bytes().all(|byte| byte.is_ascii_digit());
    plain.then(|| text.parse().ok()).flatten()
}

/// Such as 2d6+1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, type = "string"))]
#[serde(try_from = "String", into = "String")]
pub struct Dice {
    pub count: u32,
    pub sides: u32,
    pub bonus: u32,
}

impl TryFrom<String> for Dice {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let read = || {
            let (count, rest) = text.split_once('d')?;
            let (sides, bonus) = match rest.split_once('+') {
                Some((sides, bonus)) => (sides, digits(bonus)?),
                None => (rest, 0),
            };
            let (count, sides) = (digits(count)?, digits(sides)?);
            (count > 0 && sides > 0).then_some(Self {
                count,
                sides,
                bonus,
            })
        };
        read().ok_or_else(|| format!("`{text}` isn't dice like `1d6` or `2d8+1`"))
    }
}

impl fmt::Display for Dice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}d{}", self.count, self.sides)?;
        match self.bonus {
            0 => Ok(()),
            bonus => write!(f, "+{bonus}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Armor {
    pub name: String,
    pub page: u16,
    pub text: String,
    pub armor_class: i32,
    /// Adds 1 instead if the armor class is as good without it.
    #[serde(default)]
    pub shield: bool,
    pub protection: Protection,
    pub cost: Price,
    pub encumbrance: Encumbrance,
    pub tech_level: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Protection {
    /// No help against advanced weapons.
    Primitive,
    Modern,
    /// Primitive weapons and bare hands can't get through.
    Powered,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Weapon {
    pub name: String,
    pub page: u16,
    pub text: String,
    pub kind: WeaponKind,
    /// The best of these counts. Empty, like the attributes, for what's placed instead of aimed.
    pub skills: Vec<String>,
    /// The best of these counts.
    pub attributes: Vec<Attribute>,
    pub damage: Dice,
    /// Adds the skill to the damage, but not to Shock.
    #[serde(default)]
    pub adds_skill: bool,
    /// Normal and maximum range in meters.
    pub range: Option<[u32; 2]>,
    pub shock: Option<Shock>,
    /// None for what's used up or needs no ammunition.
    pub magazine: Option<u32>,
    /// What fills it.
    pub ammunition: Option<Ammunition>,
    #[serde(default = "one")]
    pub reload_actions: u32,
    #[serde(default)]
    pub burst: bool,
    #[serde(default)]
    pub suppresses: bool,
    #[serde(default)]
    pub hit_bonus: i32,
    pub cost: Price,
    pub encumbrance: Encumbrance,
    pub tech_level: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Ammunition {
    /// Gear by name.
    Item(String),
    /// What each shot costs, if nothing in the gear fits.
    Credits(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum WeaponKind {
    Melee,
    Ranged,
    Heavy,
}

/// Damage on a miss, up to an armor class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Shock {
    pub points: i32,
    pub armor_class: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Gear {
    pub name: String,
    pub page: u16,
    pub text: String,
    pub cost: Price,
    pub encumbrance: Encumbrance,
    /// How many together have that encumbrance.
    #[serde(default = "one")]
    pub bundle: u32,
    /// Counts as Readied while it's used.
    #[serde(default)]
    pub worn: bool,
    /// How many loose rounds it holds.
    pub rounds: Option<u32>,
    /// A cell, which fills a magazine whatever its size.
    #[serde(default)]
    pub rechargeable: bool,
    pub tech_level: u8,
}

/// Equipment to start with instead of credits.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub name: String,
    pub page: u16,
    pub credits: u32,
    pub items: Vec<PackageItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct PackageItem {
    /// The name of armor, a weapon or gear.
    pub item: String,
    /// What the package calls it, if it's another name.
    pub called: Option<String>,
    #[serde(default = "one")]
    pub count: u32,
}
