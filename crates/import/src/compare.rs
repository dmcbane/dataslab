use std::fmt;

use dataslab_core::advance::{Character, Start, career};
use dataslab_core::content::Content;
use dataslab_core::{Attribute, Total};
use serde::{Deserialize, Serialize};

/// A number that the rules work out from others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Stat {
    Modifier(Attribute),
    Physical,
    Evasion,
    Mental,
    AttackBonus,
    Effort,
    ArmorClass,
    /// The most one can have.
    SystemStrain,
}

impl fmt::Display for Stat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Modifier(attribute) => write!(f, "{attribute} modifier"),
            Self::Physical => f.write_str("Physical"),
            Self::Evasion => f.write_str("Evasion"),
            Self::Mental => f.write_str("Mental"),
            Self::AttackBonus => f.write_str("Attack bonus"),
            Self::Effort => f.write_str("Effort"),
            Self::ArmorClass => f.write_str("Armor class"),
            Self::SystemStrain => f.write_str("System Strain"),
        }
    }
}

/// What the sheet says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Claim {
    pub stat: Stat,
    pub value: i32,
}

/// Where the rules give something else than the sheet says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Difference {
    pub what: String,
    pub sheet: i32,
    /// Missing if it can't be worked out.
    pub here: Option<i32>,
    /// What that's made of.
    pub why: String,
}

pub fn compare(start: &Start, claims: &[Claim], content: &Content) -> Vec<Difference> {
    let sheet = career(&Character::new(start.clone()), content).sheet;
    let explained = |total: &Option<Total>| match total {
        Some(total) => {
            let text = total.to_string();
            let why = text.split_once(" = ").map_or("", |(_, why)| why);
            (Some(total.value()), why.to_owned())
        }
        None => (None, "it can't be worked out from this".into()),
    };
    let line = |attribute: Attribute| &sheet.attributes[attribute as usize];
    let score = |attribute: Attribute| line(attribute).score.as_ref().map(Total::value);
    (claims.iter())
        .filter_map(|claim| {
            let (here, why) = match claim.stat {
                Stat::Modifier(attribute) => (
                    line(attribute).modifier,
                    score(attribute).map_or("it isn't known yet".into(), |score| {
                        format!("{attribute} {score}")
                    }),
                ),
                Stat::Physical => explained(&sheet.physical),
                Stat::Evasion => explained(&sheet.evasion),
                Stat::Mental => explained(&sheet.mental),
                Stat::AttackBonus => explained(&sheet.attack_bonus),
                // Those without powers have 0 or nothing on their sheets.
                Stat::Effort if sheet.effort.is_none() && claim.value == 0 => return None,
                Stat::Effort => explained(&sheet.effort),
                Stat::ArmorClass => explained(&sheet.armor_class),
                Stat::SystemStrain => {
                    let constitution = score(Attribute::Constitution);
                    let why = constitution.map_or("Constitution isn't known yet".into(), |score| {
                        format!("Constitution {score}")
                    });
                    (constitution, why)
                }
            };
            (here != Some(claim.value)).then(|| Difference {
                what: claim.stat.to_string(),
                sheet: claim.value,
                here,
                why,
            })
        })
        .collect()
}
