use std::collections::BTreeMap;

use serde::Serialize;

use super::ClassChoice;
use super::picks::discipline;
use super::review::{Scores, Taken, strength};
use crate::content::{Armor, Content, Dice, Effect, Encumbrance, Price, Weapon};
use crate::play::{Place, Thing, load};
use crate::said::{Said, k};
use crate::{
    Attribute, Attributes, Bonus, Carrying, Discipline, HitPointRoll, Level, Save, SkillLevel,
    Source, Total, attack_bonus, carrying, maximum_effort, maximum_hit_points_since, save, say,
};

/// A character as far as it's made. Numbers that can't be known yet are missing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Sheet {
    pub level: u8,
    pub attributes: Vec<AttributeLine>,
    pub physical: Option<Total>,
    pub evasion: Option<Total>,
    pub mental: Option<Total>,
    pub attack_bonus: Option<Total>,
    pub hit_points: Option<Total>,
    /// Also missing for those without psychic powers.
    pub effort: Option<Total>,
    /// With the best armor and shield that are Readied.
    pub armor_class: Option<Total>,
    /// By name, psychic ones last.
    pub skills: Vec<SkillLine>,
    pub foci: Vec<FocusLine>,
    pub techniques: Vec<String>,
    /// With everything that's carried, and bare hands last.
    pub attacks: Vec<Attack>,
    /// Missing while Strength is.
    pub carrying: Option<Carrying>,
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
    pub shock: Option<Said>,
    /// Normal and maximum, in meters.
    pub range: Option<[u32; 2]>,
    /// How many rounds it holds.
    pub magazine: Option<u32>,
    pub burst: bool,
    pub suppresses: bool,
    /// It has to be Readied first.
    pub stowed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Item {
    pub name: String,
    /// What the book calls it, if the package has another name for it.
    pub of: Option<String>,
    pub count: u32,
    pub place: Place,
}

/// A level and the hit points up to there.
type Earlier = Option<(u8, i32)>;

/// What a character is at some point, without the numbers that follow from it.
#[derive(Clone)]
pub(crate) struct State<'a> {
    pub class: Option<ClassChoice>,
    /// The first discipline the class gave. A partial psychic has no other.
    pub own: Option<Discipline>,
    pub level: u8,
    pub scores: Scores,
    /// Points of each that are lost at the moment. The scores are without them.
    pub lost: [i32; 6],
    /// Levels by skill or discipline.
    pub skills: BTreeMap<String, u8>,
    pub foci: Vec<Taken<'a>>,
    pub techniques: Vec<String>,
    /// The discipline of somebody's first wild talent.
    pub wild: Option<Discipline>,
    /// The last level whose rolls aren't known, with the hit points of then, but for what class and foci add for
    /// each level.
    pub before: Earlier,
    /// One for each level after that.
    pub rolls: Vec<HitPointRoll>,
    pub items: Vec<Thing>,
    pub credits: Option<i64>,
}

impl State<'_> {
    /// Negative points come back.
    pub fn lose(&mut self, attribute: Attribute, points: i32) {
        let at = attribute as usize;
        self.lost[at] += points;
        self.scores[at] = (self.scores[at].take()).map(|score| score.plus(Source::Lost, -points));
    }

    /// While points of Constitution are lost, no die counts with a better modifier than the one that's left.
    fn weakened(&self) -> Option<(Earlier, Vec<HitPointRoll>)> {
        const AT: usize = Attribute::Constitution as usize;
        let now = self.modifier(Attribute::Constitution)?;
        if self.lost[AT] == 0 {
            return None;
        }
        let whole = self.scores[AT].clone()?.plus(Source::Lost, self.lost[AT]);
        let former = modifier(&whole)?;
        let before = (self.before)
            .map(|(level, points)| (level, points - i32::from(level) * (former - now).max(0)));
        let rolls = self.rolls.iter().map(|roll| roll.at_most(now)).collect();
        Some((before, rolls))
    }

    /// The bonuses of foci, such as hit points per level.
    fn bonuses(&self, of: fn(&Effect) -> Option<i32>) -> Vec<Bonus> {
        (self.foci.iter())
            .flat_map(|taken| {
                (taken.effects().filter_map(of))
                    .map(|value| Bonus::new(taken.focus.name.clone(), value))
            })
            .collect()
    }

    /// What class and foci add to the hit points for each level.
    pub fn hit_points_per_level(&self) -> Option<i32> {
        let class = HitPointRoll::of_class(self.class?.class_of_any_discipline());
        let foci = self.bonuses(hit_points_per_level);
        Some(class + foci.iter().map(|bonus| bonus.value).sum::<i32>())
    }

    /// The level of each discipline.
    pub fn disciplines(&self) -> Vec<(Discipline, u8)> {
        (self.skills.iter())
            .filter_map(|(name, level)| Some((discipline(name)?, *level)))
            .collect()
    }

    /// Of a score that's known.
    pub fn modifier(&self, attribute: Attribute) -> Option<i32> {
        modifier(self.scores[attribute as usize].as_ref()?)
    }
}

impl Sheet {
    pub(crate) fn new(made: &State<'_>, content: &Content) -> Self {
        let attributes = known(&made.scores);
        let level = Level::new(made.level).ok();
        let class = made.class.and_then(|class| class.class(made.own));
        let bonuses = |of| made.bonuses(of);
        let saving = |kind| Some(save(kind, attributes.as_ref()?, level?));
        let attack = class.zip(level).map(|(c, l)| attack_bonus(c, l));

        let hit_points = || {
            let earlier = made.before.map_or(0, |(level, _)| usize::from(level));
            // Without a roll for this level, they'd be those of an earlier one.
            if made.rolls.len() + earlier != usize::from(made.level) || made.level == 0 {
                return None;
            }
            let per_level = bonuses(hit_points_per_level);
            let (before, rolls) =
                (made.weakened()).unwrap_or_else(|| (made.before, made.rolls.clone()));
            maximum_hit_points_since(before, class?, &rolls, &per_level).ok()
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
            let skills: Vec<_> = (made.disciplines().into_iter())
                .filter_map(|(own, level)| Some((own, SkillLevel::new(level).ok()?)))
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
            armor_class: armor_class(made, attributes.as_ref(), content),
            skills,
            foci: made.foci.iter().map(Taken::line).collect(),
            attacks: (made.items.iter())
                .filter(|thing| thing.place != Place::Elsewhere)
                .filter_map(|thing| {
                    let weapon = thing.weapon(content)?;
                    let stowed = thing.place == Place::Stowed;
                    Some((thing.shown(), weapon, stowed))
                })
                .chain(unarmed(content).map(|weapon| (weapon.name.as_str(), weapon, false)))
                .map(|(name, weapon, stowed)| Attack {
                    stowed,
                    ..strike(name, weapon, made, attributes.as_ref(), attack.as_ref())
                })
                .collect(),
            carrying: strength(&made.scores)
                .map(|strength| carrying(strength, load(&made.items, content))),
            items: (made.items.iter())
                .map(|thing| Item {
                    name: thing.shown().to_owned(),
                    of: thing.called.as_ref().map(|_| thing.name.clone()),
                    count: thing.count,
                    place: thing.place,
                })
                .collect(),
            attack_bonus: attack,
            credits: made.credits,
            level: made.level,
            techniques: made.techniques.clone(),
            attributes: (made.scores.iter().cloned().zip(Attribute::ALL))
                .map(|(score, attribute)| AttributeLine {
                    attribute,
                    modifier: score.as_ref().and_then(modifier),
                    score,
                })
                .collect(),
        }
    }
}

/// What everybody can always attack with: it has no price, and weighs nothing.
fn unarmed(content: &Content) -> Option<&Weapon> {
    (content.weapons.iter()).find(|weapon| {
        (weapon.cost, weapon.encumbrance) == (Price::NotListed, Encumbrance::Items(0))
    })
}

fn hit_points_per_level(effect: &Effect) -> Option<i32> {
    match effect {
        Effect::HitPointsPerLevel(points) => Some(*points),
        _ => None,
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
    made: &State<'_>,
    attributes: Option<&Attributes>,
    content: &Content,
) -> Option<Total> {
    let readied = |shield: bool| {
        (made.items.iter())
            .filter(|thing| thing.place == Place::Readied)
            .filter_map(|thing| {
                let armor: &Armor = content.armor.iter().find(|a| a.name == thing.name)?;
                let name = Source::Named(thing.shown().to_owned());
                (armor.shield == shield).then_some((name, armor.armor_class))
            })
            .max_by_key(|(_, armor_class)| *armor_class)
    };
    let innate = (made.foci.iter())
        .flat_map(|taken| taken.effects().map(|effect| (&taken.focus.name, effect)))
        .filter_map(|(name, effect)| match effect {
            Effect::InnateArmorClass { base, half_level } => {
                let more = match half_level {
                    true => i32::from(made.level.div_ceil(2)),
                    false => 0,
                };
                Some((Source::Named(name.clone()), base + more))
            }
            _ => None,
        })
        .max_by_key(|(_, armor_class)| *armor_class);
    let (source, worn) = [Some((Source::Base, 10)), readied(false), innate]
        .into_iter()
        .flatten()
        .max_by_key(|(_, armor_class)| *armor_class)?;
    let mut total = Total::default();
    total = match readied(true) {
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
    made: &State<'_>,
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
                None => attack.clone().with(Source::Own(k("untrained")), -2),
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
            say!(
                "{points} to AC {most} or less",
                points,
                most = shock.armor_class
            )
        }),
        range: weapon.range,
        magazine: weapon.magazine,
        burst: weapon.burst,
        suppresses: weapon.suppresses,
        stowed: false,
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
