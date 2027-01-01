use std::collections::BTreeMap;

use serde::Serialize;

use super::ClassChoice;
use super::picks::discipline;
use super::review::{Owned, Scores, Taken};
use crate::content::{Armor, Content, Dice, Effect, Weapon};
use crate::{
    Attribute, Attributes, Bonus, Discipline, HitPointRoll, Level, Save, SkillLevel, Source, Total,
    attack_bonus, maximum_effort, maximum_hit_points, save,
};

/// A level 1 character as far as it's made. Numbers that can't be known yet are missing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Sheet {
    pub attributes: Vec<AttributeLine>,
    pub physical: Option<Total>,
    pub evasion: Option<Total>,
    pub mental: Option<Total>,
    pub attack_bonus: Option<Total>,
    pub hit_points: Option<Total>,
    /// Also missing for those without psychic powers.
    pub effort: Option<Total>,
    /// With the best armor and shield owned.
    pub armor_class: Option<Total>,
    /// By name, psychic ones last.
    pub skills: Vec<SkillLine>,
    pub foci: Vec<FocusLine>,
    pub techniques: Vec<String>,
    pub attacks: Vec<Attack>,
    pub items: Vec<Item>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub credits: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AttributeLine {
    pub attribute: Attribute,
    pub score: Option<Total>,
    pub modifier: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SkillLine {
    pub name: String,
    pub level: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FocusLine {
    pub name: String,
    pub level: usize,
    /// The skill it's for, if it can be taken for several.
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Attack {
    pub name: String,
    /// Missing if nobody aims it, or while attributes and class are missing.
    pub hit: Option<Total>,
    pub damage: String,
    /// Such as "2 to AC 15 or less".
    pub shock: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Item {
    pub name: String,
    /// What the book calls it, if the package has another name for it.
    pub of: Option<String>,
    pub count: u32,
}

/// What the review found out so far.
pub(super) struct Made<'a> {
    pub class: Option<ClassChoice>,
    pub scores: Scores,
    pub skills: &'a BTreeMap<String, u8>,
    pub disciplines: Vec<(Discipline, u8)>,
    pub foci: Vec<Taken<'a>>,
    pub techniques: Vec<String>,
    pub hit_die: Option<u8>,
    pub items: Vec<Owned>,
    pub credits: Option<i64>,
}

impl Sheet {
    pub(super) fn new(made: Made<'_>, content: &Content) -> Self {
        let attributes = known(&made.scores);
        let level = Level::new(1).ok();
        let class = (made.class)
            .and_then(|class| class.class(made.disciplines.first().map(|(own, _)| *own)));
        // A bonus of a focus, such as hit points per level.
        let bonuses = |of: fn(&Effect) -> Option<i32>| -> Vec<Bonus> {
            (made.foci.iter())
                .flat_map(|taken| {
                    (taken.effects().filter_map(of))
                        .map(|value| Bonus::new(taken.focus.name.clone(), value))
                })
                .collect()
        };
        let saving = |kind| Some(save(kind, attributes.as_ref()?, level?));
        let attack = class.zip(level).map(|(c, l)| attack_bonus(c, l));

        let hit_points = || {
            let constitution = attributes.as_ref()?.modifier(Attribute::Constitution);
            let roll = HitPointRoll::new(&[made.hit_die?], constitution).ok()?;
            let per_level = bonuses(|effect| match effect {
                Effect::HitPointsPerLevel(points) => Some(*points),
                _ => None,
            });
            maximum_hit_points(class?, &[roll], &per_level).ok()
        };
        let effort = || {
            if !made.class?.is_psychic() {
                // The highest fixed Effort counts.
                let fixed = bonuses(|effect| match effect {
                    Effect::FixedEffort(effort) => Some(*effort),
                    _ => None,
                });
                let best = fixed.into_iter().max_by_key(|bonus| bonus.value)?;
                return Some(Total::default().with(Source::Named(best.name), best.value));
            }
            let skills: Vec<_> = (made.disciplines.iter())
                .filter_map(|(own, level)| Some((*own, SkillLevel::new(*level).ok()?)))
                .collect();
            let more = bonuses(|effect| match effect {
                Effect::MaximumEffort(effort) => Some(*effort),
                _ => None,
            });
            // Without a discipline it isn't known yet.
            maximum_effort(class?, attributes.as_ref()?, &skills, &more).ok()?
        };

        let mut skills: Vec<SkillLine> = (made.skills.iter())
            .map(|(name, level)| SkillLine {
                name: name.clone(),
                level: *level,
            })
            .collect();
        skills.sort_by_key(|line| discipline(&line.name).is_some());

        Self {
            physical: saving(Save::Physical),
            evasion: saving(Save::Evasion),
            mental: saving(Save::Mental),
            hit_points: hit_points(),
            effort: effort(),
            armor_class: armor_class(&made, attributes.as_ref(), content),
            skills,
            foci: made.foci.iter().map(Taken::line).collect(),
            attacks: (made.items.iter())
                .filter_map(|owned| {
                    let weapon = content.weapons.iter().find(|w| w.name == owned.item)?;
                    let name = owned.called.as_ref().unwrap_or(&weapon.name);
                    Some(strike(
                        name,
                        weapon,
                        &made,
                        attributes.as_ref(),
                        attack.as_ref(),
                    ))
                })
                .collect(),
            items: (made.items.iter())
                .map(|owned| Item {
                    name: owned.called.as_ref().unwrap_or(&owned.item).clone(),
                    of: owned.called.as_ref().map(|_| owned.item.clone()),
                    count: owned.count,
                })
                .collect(),
            attack_bonus: attack,
            credits: made.credits,
            techniques: made.techniques,
            attributes: (made.scores.into_iter().zip(Attribute::ALL))
                .map(|(score, attribute)| AttributeLine {
                    attribute,
                    modifier: score.as_ref().and_then(modifier),
                    score,
                })
                .collect(),
        }
    }
}

fn modifier(score: &Total) -> Option<i32> {
    let score = u8::try_from(score.value()).ok()?;
    Some(crate::Score::new(score).ok()?.modifier())
}

fn known(scores: &Scores) -> Option<Attributes> {
    let mut all = [0; 6];
    for (to, score) in all.iter_mut().zip(scores) {
        *to = u8::try_from(score.as_ref()?.value()).ok()?;
    }
    Attributes::new(all).ok()
}

/// A shield gives its own armor class, or 1 more if that's no better than what's worn. Dexterity comes on top.
fn armor_class(
    made: &Made<'_>,
    attributes: Option<&Attributes>,
    content: &Content,
) -> Option<Total> {
    let owned = |shield: bool| {
        (made.items.iter())
            .filter_map(|owned| {
                let armor: &Armor = content.armor.iter().find(|a| a.name == owned.item)?;
                let name = owned.called.as_ref().unwrap_or(&armor.name);
                (armor.shield == shield).then(|| (Source::Named(name.clone()), armor.armor_class))
            })
            .max_by_key(|(_, armor_class)| *armor_class)
    };
    let innate = (made.foci.iter())
        .flat_map(|taken| taken.effects().map(|effect| (&taken.focus.name, effect)))
        .filter_map(|(name, effect)| match effect {
            // Half of level 1, rounded up.
            Effect::InnateArmorClass { base, half_level } => {
                Some((Source::Named(name.clone()), base + i32::from(*half_level)))
            }
            _ => None,
        })
        .max_by_key(|(_, armor_class)| *armor_class);
    let (source, worn) = [Some((Source::Base, 10)), owned(false), innate]
        .into_iter()
        .flatten()
        .max_by_key(|(_, armor_class)| *armor_class)?;
    let mut total = Total::default();
    total = match owned(true) {
        Some((shield, armor_class)) if armor_class > worn => total.with(shield, armor_class),
        Some((shield, _)) => total.with(source, worn).with(shield, 1),
        None => total.with(source, worn),
    };
    let dexterity = attributes?.modifier(Attribute::Dexterity);
    Some(total.with(Source::Attribute(Attribute::Dexterity), dexterity))
}

fn strike(
    name: &str,
    weapon: &Weapon,
    made: &Made<'_>,
    attributes: Option<&Attributes>,
    attack: Option<&Total>,
) -> Attack {
    let skill = (weapon.skills.iter())
        .filter_map(|skill| Some((skill, *made.skills.get(skill)?)))
        .max_by_key(|(_, level)| *level);
    let attribute = attributes.and_then(|attributes| {
        (weapon.attributes.iter())
            .map(|attribute| (*attribute, attributes.modifier(*attribute)))
            .reduce(|best, other| if other.1 > best.1 { other } else { best })
    });
    let hit = attack
        .zip(attribute)
        .map(|(attack, (attribute, modifier))| {
            let total = match skill {
                Some((skill, level)) => {
                    (attack.clone()).with(Source::Named(skill.clone()), level.into())
                }
                None => attack.clone().with(Source::Named("untrained".into()), -2),
            };
            total
                .with(Source::Attribute(attribute), modifier)
                .with(Source::Named(weapon.name.clone()), weapon.hit_bonus)
        });
    let modifier = attribute.map_or(0, |(_, modifier)| modifier);
    let level = skill.map_or(0, |(_, level)| i32::from(level));
    let from_foci = (made.foci.iter().flat_map(Taken::effects))
        .filter(|effect| match effect {
            Effect::SkillDamage(name) => skill.is_some_and(|(skill, _)| skill == name),
            _ => false,
        })
        .count() as i32
        * level;
    let from_skill = if weapon.adds_skill { level } else { 0 };
    Attack {
        name: name.to_owned(),
        hit,
        damage: with_bonus(weapon.damage, modifier + from_foci + from_skill),
        shock: weapon.shock.map(|shock| {
            let points = (shock.points + modifier + from_foci).max(0);
            format!("{points} to AC {} or less", shock.armor_class)
        }),
    }
}

/// Such as 1d6-1.
fn with_bonus(dice: Dice, bonus: i32) -> String {
    let plain = Dice { bonus: 0, ..dice };
    match dice.bonus as i32 + bonus {
        0 => plain.to_string(),
        bonus => format!("{plain}{bonus:+}"),
    }
}
