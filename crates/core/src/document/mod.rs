//! A character as a sheet to read: for paper, or as a note. What's here is text and numbers in the order they're
//! read in, so that every kind of sheet says the same.
//!
//! It's the character as worked out, so it can't be read back in. The campaign file has the character itself.

mod markdown;

use serde::Serialize;

use crate::advance::{Character, Points, Start, career};
use crate::content::{Content, Protection};
use crate::creation::{ClassChoice, Creation, Sheet};
use crate::language::Language;
use crate::play::{Health, Place, Playing, ThingLine, Until, counted, playing};
use crate::said::{Said, book, k};
use crate::snapshot::Snapshot;
use crate::{Carrying, EncumbranceLevel, Total, say, say_n};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Document {
    pub name: String,
    pub facts: Vec<Fact>,
    pub attributes: Vec<AttributeBox>,
    pub numbers: Vec<Number>,
    /// What the class can do at the table. What it changes in numbers is in those already.
    pub abilities: Vec<String>,
    /// What changes during play.
    pub trackers: Vec<Tracker>,
    pub skills: Vec<String>,
    /// Skill points that aren't spent yet.
    pub points: Vec<String>,
    pub armor: Vec<ArmorRow>,
    pub attacks: Vec<AttackRow>,
    pub gear: Vec<Pile>,
    /// What all of it comes to.
    pub load: Option<String>,
    pub foci: Vec<Entry>,
    pub techniques: Vec<Entry>,
    /// Each line by itself.
    pub notes: Vec<String>,
    /// Whose the rules text is, if there's any.
    pub notice: Option<String>,
    /// For programs that read notes.
    #[serde(skip)]
    properties: Vec<(&'static str, Property)>,
}

/// An empty value isn't known, or isn't chosen yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fact {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AttributeBox {
    pub name: String,
    pub score: Option<i32>,
    pub modifier: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Number {
    pub kind: Value,
    pub label: String,
    pub value: Option<String>,
    /// What it's made of.
    pub parts: String,
}

/// Which number it is, as its label depends on the language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    ArmorClass,
    AttackBonus,
    Save,
}

/// The first tracker has the hit points.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tracker {
    pub label: String,
    pub now: Option<i64>,
    /// The most there can be, or what there has to be.
    pub of: Option<i64>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArmorRow {
    pub name: String,
    /// Without Dexterity. Shields also say what they add to other armor.
    pub armor_class: String,
    /// What it stops.
    pub protection: String,
    pub place: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AttackRow {
    pub name: String,
    pub hit: Option<String>,
    pub damage: String,
    pub shock: Option<String>,
    /// Normal and maximum.
    pub range: Option<String>,
    pub magazine: Option<u32>,
    /// Ways to fire besides single shots.
    pub modes: Vec<String>,
    pub stowed: bool,
}

/// Things that are in the same place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pile {
    pub place: Place,
    pub title: String,
    pub things: Vec<GearLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GearLine {
    pub name: String,
    pub about: Vec<String>,
    /// Encumbrance of all of it, where that's known.
    pub items: Option<u32>,
}

/// A focus or a technique.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub title: String,
    pub about: Option<String>,
    /// Paragraphs of the book. Empty if they weren't asked for.
    pub text: Vec<Vec<Piece>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Piece {
    pub text: String,
    pub strong: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Property {
    Text(String),
    Number(i64),
    Unknown,
}

impl From<Option<i64>> for Property {
    fn from(number: Option<i64>) -> Self {
        number.map_or(Self::Unknown, Self::Number)
    }
}

impl From<&str> for Property {
    fn from(text: &str) -> Self {
        match text {
            "" => Self::Unknown,
            text => Self::Text(text.to_owned()),
        }
    }
}

const MINUS: char = '−';

fn signed(value: i32) -> String {
    match value < 0 {
        true => format!("{MINUS}{}", value.unsigned_abs()),
        false => format!("+{value}"),
    }
}

/// Such as "15 base − 1 Dexterity".
fn explain(total: &Total, language: &Language) -> String {
    let mut text = String::new();
    for (at, part) in total.parts().iter().enumerate() {
        let sign = if part.value < 0 { MINUS } else { '+' };
        if at > 0 {
            text += &format!(" {sign} ");
        } else if part.value < 0 {
            text.push(MINUS);
        }
        text += &format!(
            "{} {}",
            part.value.unsigned_abs(),
            language.said(&part.source.said())
        );
    }
    text
}

fn class_name(class: ClassChoice) -> &'static str {
    match class {
        ClassChoice::Expert => k("Expert"),
        ClassChoice::Psychic => k("Psychic"),
        ClassChoice::Warrior => k("Warrior"),
        ClassChoice::ExpertPsychic => k("Adventurer: Expert and Psychic"),
        ClassChoice::ExpertWarrior => k("Adventurer: Expert and Warrior"),
        ClassChoice::PsychicWarrior => k("Adventurer: Psychic and Warrior"),
    }
}

/// Adventurers don't have those of their partial classes.
fn ability(class: ClassChoice) -> Option<&'static str> {
    match class {
        ClassChoice::Expert => Some(k("Once per scene, they can reroll a failed skill check.")),
        ClassChoice::Warrior => Some(k(
            "Once per scene, they can turn a hit they just took into a miss, or an attack they just missed into a hit.",
        )),
        ClassChoice::Psychic
        | ClassChoice::ExpertPsychic
        | ClassChoice::ExpertWarrior
        | ClassChoice::PsychicWarrior => None,
    }
}

fn place_name(place: Place) -> &'static str {
    match place {
        Place::Readied => k("Readied"),
        Place::Stowed => k("Stowed"),
        Place::Elsewhere => k("Elsewhere"),
    }
}

/// Everything about a character as it is now. `texts` adds what the book says about foci and techniques, which is
/// there in English only.
pub fn document(
    character: &Character,
    content: &Content,
    texts: bool,
    language: &Language,
) -> Document {
    let career = career(character, content);
    let now = playing(character, content);
    let sheet = &career.sheet;
    let (name, goal, class, background, notes) = match &character.start {
        Start::Creation(Creation {
            name,
            goal,
            class,
            background,
            ..
        }) => (name, goal, class, background, ""),
        Start::Snapshot(Snapshot {
            name,
            goal,
            class,
            background,
            notes,
            ..
        }) => (name, goal, class, background, notes.as_str()),
    };
    let abilities = class.and_then(ability).into_iter();
    let class = class.map_or("", class_name);
    let background = background.as_deref().unwrap_or("");
    let level = match career.level {
        0 => String::new(),
        level => level.to_string(),
    };
    let fact = |label: &str, value: &str| Fact {
        label: language.t(label),
        value: value.trim().to_owned(),
    };
    let foci = foci(sheet, content, texts, language);
    let techniques = techniques(sheet, content, texts, language);
    let t = |english| language.t(english);
    let has_text = (foci.iter().chain(&techniques)).any(|entry| !entry.text.is_empty());
    let piles = piles(sheet, now.as_ref(), language);
    Document {
        name: match name.trim() {
            "" => t("Unnamed character"),
            name => name.to_owned(),
        },
        facts: vec![
            fact(k("Class"), &t(class)),
            fact(k("Level"), &level),
            fact(k("Background"), &language.name(background)),
            fact(k("Goal"), goal),
        ],
        attributes: (sheet.attributes.iter())
            .map(|line| AttributeBox {
                name: t(line.attribute.name()),
                score: line.score.as_ref().map(Total::value),
                modifier: line.modifier.map(signed),
            })
            .collect(),
        numbers: numbers(sheet, language),
        abilities: abilities.map(t).collect(),
        trackers: trackers(
            sheet,
            now.as_ref(),
            career.level,
            career.next_level_at,
            language,
        ),
        skills: (sheet.skills.iter())
            .map(|line| format!("{}-{}", language.name(&line.name), line.level))
            .collect(),
        points: points(&career.points, language),
        armor: armor(sheet, content, language),
        attacks: attacks(sheet, language),
        load: (piles.iter().any(|pile| !pile.things.is_empty()))
            .then(|| sheet.carrying.map(|carrying| load(carrying, language)))
            .flatten(),
        gear: piles,
        foci,
        techniques,
        notes: notes.trim().lines().map(str::to_owned).collect(),
        notice: has_text.then(|| content.notice.trim().to_owned()),
        properties: properties(name.trim(), class, background, sheet, now.as_ref()),
    }
}

fn numbers(sheet: &Sheet, language: &Language) -> Vec<Number> {
    let number = |kind, label: &str, total: &Option<Total>, show: fn(i32) -> String| Number {
        kind,
        label: language.t(label),
        value: total.as_ref().map(|total| show(total.value())),
        parts: total
            .as_ref()
            .map(|total| explain(total, language))
            .unwrap_or_default(),
    };
    let plain = |value: i32| value.to_string();
    vec![
        number(
            Value::ArmorClass,
            k("Armor class"),
            &sheet.armor_class,
            plain,
        ),
        number(
            Value::AttackBonus,
            k("Attack bonus"),
            &sheet.attack_bonus,
            signed,
        ),
        number(Value::Save, k("Physical save"), &sheet.physical, plain),
        number(Value::Save, k("Evasion save"), &sheet.evasion, plain),
        number(Value::Save, k("Mental save"), &sheet.mental, plain),
    ]
}

fn trackers(
    sheet: &Sheet,
    now: Option<&Playing>,
    level: u8,
    next: u32,
    language: &Language,
) -> Vec<Tracker> {
    let t = |english| language.t(english);
    let most = |total: &Option<Total>| total.as_ref().map(|total| i64::from(total.value()));
    let constitution = (sheet.attributes.iter())
        .find(|line| line.attribute == crate::Attribute::Constitution)
        .and_then(|line| most(&line.score));
    let mut body = Vec::new();
    if let Some(now) = now {
        match now.health {
            Health::Well => {}
            Health::Unconscious => body.push(t("unconscious")),
            Health::Dying => body.push(t("mortally wounded")),
            Health::Frail => body.push(t("frail")),
            Health::Dead => body.push(t("dead")),
        }
        if now.extra > 0 {
            body.push(language.said(&say!("{points} on top", points = now.extra)));
        }
    }
    let noted = |note: Vec<String>| (!note.is_empty()).then(|| note.join(&language.joint(", ")));
    let mut all = vec![
        Tracker {
            label: t("Hit points"),
            now: now.map(|now| now.hit_points.into()),
            of: most(&sheet.hit_points),
            note: noted(body),
        },
        Tracker {
            label: t("System Strain"),
            now: now.map(|now| now.strain.into()),
            of: constitution,
            note: now
                .filter(|now| now.permanent > 0)
                .map(|now| language.said(&say!("{points} permanent", points = now.permanent))),
        },
    ];
    if sheet.effort.is_some() {
        let effort = now.and_then(|now| now.effort.as_ref());
        all.push(Tracker {
            label: t("Effort"),
            now: effort.map(|effort| effort.free.into()),
            of: most(&sheet.effort),
            note: effort.and_then(|effort| {
                let committed = effort.committed.iter().map(|commitment| {
                    let what = match commitment.what.trim() {
                        "" => "1",
                        what => what,
                    };
                    language.said(&match commitment.until {
                        Until::InUse => say!("{what} in use", what),
                        Until::Scene => say!("{what} for the scene", what),
                        Until::Day => say!("{what} for the day", what),
                    })
                });
                let extra = (effort.extra > 0)
                    .then(|| language.said(&say!("{points} extra", points = effort.extra)));
                noted(committed.chain(extra).collect())
            }),
        });
    }
    all.push(Tracker {
        label: t("Credits"),
        now: now.map(|now| now.credits).or(sheet.credits),
        of: None,
        note: None,
    });
    all.push(Tracker {
        label: t("Experience"),
        now: None,
        of: (level > 0).then_some(next.into()),
        note: (level > 0)
            .then(|| language.said(&say!("for level {level}", level = u32::from(level) + 1))),
    });
    all
}

fn points(points: &Points, language: &Language) -> Vec<String> {
    let fixed = [
        say!("{n} for anything", n = points.general),
        say!(
            "{n} for skills that are neither combat nor psychic",
            n = points.expert
        ),
        say!("{n} for psychic skills and techniques", n = points.psychic),
    ];
    let numbers = [points.general, points.expert, points.psychic];
    let training = (points.training.iter()).map(|(name, n)| {
        (
            *n,
            say!("{n} for {name} and its techniques", n, name = book(name)),
        )
    });
    let credit = (points.credit.iter())
        .map(|(name, n)| (*n, say!("{n} for raising {name}", n, name = book(name))));
    (numbers.into_iter().zip(fixed))
        .chain(training)
        .chain(credit)
        .filter(|(n, _)| *n > 0)
        .map(|(_, said)| language.said(&said))
        .collect()
}

fn armor(sheet: &Sheet, content: &Content, language: &Language) -> Vec<ArmorRow> {
    (sheet.items.iter())
        .filter_map(|item| {
            let name = item.of.as_ref().unwrap_or(&item.name);
            let known = content.armor.iter().find(|armor| armor.name == *name)?;
            let protection = match known.protection {
                Protection::Primitive => k("Primitive: AC 10 against advanced weapons"),
                Protection::Modern => k("Modern"),
                Protection::Powered => k("Powered: immune to primitive melee weapons, bare hands, and firearms and grenades up to TL3"),
            };
            Some(ArmorRow {
                name: language.said(&counted(item.count, &item.name)),
                armor_class: match known.shield {
                    true => language.said(&say!("{armor_class}, or +1", armor_class = known.armor_class)),
                    false => known.armor_class.to_string(),
                },
                protection: language.t(protection),
                place: language.t(place_name(item.place)),
            })
        })
        .collect()
}

fn attacks(sheet: &Sheet, language: &Language) -> Vec<AttackRow> {
    (sheet.attacks.iter())
        .map(|attack| AttackRow {
            name: language.name(&attack.name),
            hit: attack.hit.as_ref().map(|hit| signed(hit.value())),
            damage: attack.damage.clone(),
            shock: attack.shock.as_ref().map(|shock| language.said(shock)),
            range: (attack.range).map(|[normal, most]| format!("{normal}/{most} m")),
            magazine: attack.magazine,
            modes: [
                (attack.burst, k("burst")),
                (attack.suppresses, k("suppress")),
            ]
            .into_iter()
            .filter(|(can, _)| *can)
            .map(|(_, mode)| language.t(mode))
            .collect(),
            stowed: attack.stowed,
        })
        .collect()
}

/// The best one that's at hand. Without any weapon, that's bare hands.
fn best(attacks: &[AttackRow]) -> Option<&AttackRow> {
    let value = |attack: &AttackRow| -> Option<i32> {
        attack.hit.as_ref()?.replace(MINUS, "-").parse().ok()
    };
    (attacks.iter().filter(|attack| !attack.stowed))
        .filter_map(|attack| Some((value(attack)?, attack)))
        // The first one of several that are as good.
        .reduce(|best, other| if other.0 > best.0 { other } else { best })
        .map(|(_, attack)| attack)
}

fn thing(line: &ThingLine, language: &Language) -> GearLine {
    let loaded = (line.loaded).map(|magazine| {
        say!(
            "{left} of {most} loaded",
            left = magazine.left,
            most = magazine.of
        )
    });
    let rounds = (line.rounds).map(|n| say_n!(n as i64, "{n} round", "{n} rounds"));
    let spent = line.spent.then(|| say!("to recharge"));
    let of = (line.of.as_ref()).map(|name| Said::of(book(name)));
    GearLine {
        name: language.said(&counted(line.count, &line.name)),
        about: [of, loaded, rounds, spent]
            .into_iter()
            .flatten()
            .map(|said| language.said(&said))
            .collect(),
        items: line.items,
    }
}

/// Only places that have something in them.
fn piles(sheet: &Sheet, now: Option<&Playing>, language: &Language) -> Vec<Pile> {
    let lines: Vec<(Place, GearLine)> = match now {
        Some(now) => (now.things.iter())
            .map(|line| (line.place, thing(line, language)))
            .collect(),
        None => (sheet.items.iter())
            .map(|item| {
                let line = GearLine {
                    name: language.said(&counted(item.count, &item.name)),
                    about: (item.of.iter()).map(|name| language.name(name)).collect(),
                    items: None,
                };
                (item.place, line)
            })
            .collect(),
    };
    [Place::Readied, Place::Stowed, Place::Elsewhere]
        .into_iter()
        .map(|place| Pile {
            place,
            title: language.t(place_name(place)),
            things: (lines.iter())
                .filter(|(at, _)| *at == place)
                .map(|(_, line)| line.clone())
                .collect(),
        })
        .filter(|pile| !pile.things.is_empty())
        .collect()
}

fn load(carrying: Carrying, language: &Language) -> String {
    let Carrying {
        load,
        readied,
        stowed,
        level,
    } = carrying;
    let how = match level {
        EncumbranceLevel::Unencumbered => say!("Unencumbered"),
        EncumbranceLevel::Light => say!("Lightly encumbered"),
        EncumbranceLevel::Heavy => say!("Heavily encumbered"),
        EncumbranceLevel::TooMuch => say!("More than anybody can carry"),
    };
    let how = match level.metres_per_round() {
        Some(metres) => say!("{load}, {metres} m with a Move action", load = how, metres),
        None => how,
    };
    language.said(&say!(
        "Readied {readied} of {most_readied}, Stowed {stowed} of {most_stowed}. {load}.",
        readied = load.readied,
        most_readied = readied.unencumbered,
        stowed = load.stowed,
        most_stowed = stowed.unencumbered,
        load = how
    ))
}

fn foci(sheet: &Sheet, content: &Content, texts: bool, language: &Language) -> Vec<Entry> {
    (sheet.foci.iter())
        .map(|line| {
            let known = content.foci.iter().find(|focus| focus.name == line.name);
            let levels = known
                .filter(|_| texts)
                .map_or(&[][..], |focus| &focus.levels);
            let detail = (line.detail.as_ref()).map(|skill| format!(" ({})", language.name(skill)));
            Entry {
                title: format!(
                    "{} {}{}",
                    language.name(&line.name),
                    line.level,
                    detail.unwrap_or_default()
                ),
                about: None,
                text: (levels.iter().take(line.level))
                    .flat_map(|level| paragraphs(&level.text))
                    .collect(),
            }
        })
        .collect()
}

fn techniques(sheet: &Sheet, content: &Content, texts: bool, language: &Language) -> Vec<Entry> {
    (sheet.techniques.iter())
        .map(|name| {
            let Some(known) = content.techniques.iter().find(|entry| entry.name == *name) else {
                return Entry {
                    title: language.name(name),
                    about: None,
                    text: Vec::new(),
                };
            };
            let discipline = known.discipline.to_string();
            let level = (sheet.skills.iter())
                .find(|skill| skill.name == discipline)
                .map_or(0, |skill| usize::from(skill.level));
            let mut text = Vec::new();
            if texts {
                text = paragraphs(&known.text);
                for (at, words) in known.by_level.iter().enumerate().take(level + 1) {
                    text.extend(paragraphs(&format!("Level-{at}: {words}")));
                }
            }
            Entry {
                title: language.name(name),
                about: Some(match known.level {
                    0 => language.said(&say!(
                        "{discipline}, core technique",
                        discipline = known.discipline
                    )),
                    level => format!("{}-{level}", language.name(&discipline)),
                }),
                text,
            }
        })
        .collect()
}

/// Of the book's text, with the names of techniques and foci that it marks with asterisks.
fn paragraphs(text: &str) -> Vec<Vec<Piece>> {
    let mut all = vec![String::new()];
    for line in text.lines().map(str::trim) {
        let last = all.last_mut().expect("there's always one");
        match (line.is_empty(), last.is_empty()) {
            (true, true) => {}
            (true, false) => all.push(String::new()),
            (false, true) => last.push_str(line),
            (false, false) => {
                last.push(' ');
                last.push_str(line);
            }
        }
    }
    (all.iter().filter(|paragraph| !paragraph.is_empty()))
        .map(|paragraph| pieces(paragraph))
        .collect()
}

fn pieces(text: &str) -> Vec<Piece> {
    let mut all: Vec<Piece> = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('*') {
        let (before, after) = (&rest[..at], &rest[at + 1..]);
        plain.push_str(before);
        let marked = (after.split_once('*'))
            .filter(|(inside, _)| !inside.is_empty() && inside.trim() == *inside);
        match marked {
            Some((inside, behind)) => {
                let text = std::mem::take(&mut plain);
                all.push(Piece {
                    text,
                    strong: false,
                });
                all.push(Piece {
                    text: inside.to_owned(),
                    strong: true,
                });
                rest = behind;
            }
            None => {
                plain.push('*');
                rest = after;
            }
        }
    }
    plain.push_str(rest);
    all.push(Piece {
        text: plain,
        strong: false,
    });
    all.retain(|piece| !piece.text.is_empty());
    all
}

fn properties(
    name: &str,
    class: &str,
    background: &str,
    sheet: &Sheet,
    now: Option<&Playing>,
) -> Vec<(&'static str, Property)> {
    let total = |total: &Option<Total>| -> Property {
        (total.as_ref().map(|total| i64::from(total.value()))).into()
    };
    let current = |of: fn(&Playing) -> Option<i64>| -> Property { now.and_then(of).into() };
    vec![
        ("name", name.into()),
        ("class", class.into()),
        (
            "level",
            (sheet.level > 0).then_some(i64::from(sheet.level)).into(),
        ),
        ("background", background.into()),
        ("ac", total(&sheet.armor_class)),
        ("hp", current(|now| Some(now.hit_points.into()))),
        ("hp_max", total(&sheet.hit_points)),
        ("attack_bonus", total(&sheet.attack_bonus)),
        ("strain", current(|now| Some(now.strain.into()))),
        ("strain_max", current(|now| Some(now.most_strain.into()))),
        (
            "effort",
            current(|now| Some(now.effort.as_ref()?.free.into())),
        ),
        ("effort_max", total(&sheet.effort)),
        (
            "credits",
            now.map(|now| now.credits).or(sheet.credits).into(),
        ),
    ]
}
