use dataslab_core::advance::{Character, Start, career};
use dataslab_core::content::Content;
use dataslab_core::said::Said;
use dataslab_core::{Attribute, Part, Total, say};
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

impl Stat {
    fn said(self) -> Said {
        match self {
            Self::Modifier(attribute) => say!("{attribute} modifier", attribute),
            Self::Physical => say!("Physical save"),
            Self::Evasion => say!("Evasion save"),
            Self::Mental => say!("Mental save"),
            Self::AttackBonus => say!("Attack bonus"),
            Self::Effort => say!("Effort"),
            Self::ArmorClass => say!("Armor class"),
            Self::SystemStrain => say!("System Strain"),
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
    pub what: Said,
    pub sheet: i32,
    /// Missing if it can't be worked out.
    pub here: Option<i32>,
    /// What that's made of.
    pub why: Said,
}

pub fn compare(start: &Start, claims: &[Claim], content: &Content) -> Vec<Difference> {
    let sheet = career(&Character::new(start.clone()), content).sheet;
    let explained = |total: &Option<Total>| match total {
        Some(total) => (Some(total.value()), made_of(total)),
        None => (None, say!("it can't be worked out from this")),
    };
    let line = |attribute: Attribute| &sheet.attributes[attribute as usize];
    let score = |attribute: Attribute| line(attribute).score.as_ref().map(Total::value);
    (claims.iter())
        .filter_map(|claim| {
            let (here, why) = match claim.stat {
                Stat::Modifier(attribute) => (
                    line(attribute).modifier,
                    score(attribute).map_or(say!("it isn't known yet"), |score| {
                        say!("{attribute} {score}", attribute, score)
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
                    let why = constitution.map_or(say!("Constitution isn't known yet"), |score| {
                        say!(
                            "{attribute} {score}",
                            attribute = Attribute::Constitution,
                            score
                        )
                    });
                    (constitution, why)
                }
            };
            (here != Some(claim.value)).then(|| Difference {
                what: claim.stat.said(),
                sheet: claim.value,
                here,
                why,
            })
        })
        .collect()
}

/// Such as "10 base + 1 Dexterity".
fn made_of(total: &Total) -> Said {
    let mut all: Option<Said> = None;
    for Part { source, value } in total.parts() {
        let source = source.said();
        all = Some(match all {
            None => say!("{value} {source}", value = *value, source),
            Some(before) if *value < 0 => {
                say!(
                    "{before} - {value} {source}",
                    before,
                    value = -value,
                    source
                )
            }
            Some(before) => say!(
                "{before} + {value} {source}",
                before,
                value = *value,
                source
            ),
        });
    }
    all.unwrap_or_default()
}
