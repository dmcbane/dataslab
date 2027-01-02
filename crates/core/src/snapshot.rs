//! A character as it stood at some level, without how it got there. It's what a sheet from elsewhere gives.
//!
//! [`inspect`] says what's missing or odd. What's missing has to be filled in before the character can advance,
//! while oddities are only remarked on: the sheet says what was played, whatever the rules think of it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::advance::{HIGHEST_SKILL, LAST_LEVEL, MINIMUM, MOST_BOOSTS, Points};
use crate::content::{Content, Effect, Focus, SkillPick};
use crate::creation::picks::{discipline, skills_for};
use crate::creation::review::{Notes, Owned, Taken, strength};
use crate::creation::sheet::State;
use crate::creation::{ClassChoice, StepReport};
use crate::play::{Place, placed};
use crate::said::{Joint, book, k, list};
use crate::{Attribute, Discipline, Score, Source, Total, say, say_n};

/// Anything may be missing. Names that the rules don't know are kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(default, deny_unknown_fields)]
pub struct Snapshot {
    pub name: String,
    pub goal: String,
    /// What no rule depends on, such as where the character is from.
    pub notes: String,
    pub background: Option<String>,
    pub class: Option<ClassChoice>,
    /// 0 while it isn't known.
    pub level: u8,
    /// In the order of [`Attribute`].
    pub scores: [Option<u8>; 6],
    /// How many times attributes were raised with skill points.
    pub boosts: Option<u8>,
    /// Levels by skill or discipline.
    pub skills: BTreeMap<String, u8>,
    /// Skill points saved for later.
    pub unspent: Option<Points>,
    pub foci: Vec<KnownFocus>,
    /// Core techniques may be left out, as they come with their discipline.
    pub techniques: Vec<String>,
    pub hit_points: Option<u16>,
    pub items: Vec<Belonging>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub credits: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct KnownFocus {
    pub name: String,
    pub level: u8,
    /// Which one it's for, where it matters later.
    pub skill: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Belonging {
    /// What the book calls it, if it's in there.
    pub name: String,
    /// What the sheet calls it, if that's something else.
    pub called: Option<String>,
    pub count: u32,
    /// Where the sheet has it, if it says so.
    #[serde(default)]
    pub place: Option<Place>,
}

/// A part of the snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Area {
    /// With class and level.
    Identity,
    Attributes,
    Skills,
    Foci,
    Powers,
    HitPoints,
    Equipment,
}

impl Area {
    pub const ALL: [Self; 7] = [
        Self::Identity,
        Self::Attributes,
        Self::Skills,
        Self::Foci,
        Self::Powers,
        Self::HitPoints,
        Self::Equipment,
    ];
}

impl Snapshot {
    /// Whether they're the same but for what no rule depends on.
    pub fn has_same_choices(&self, other: &Self) -> bool {
        let named = Self {
            name: other.name.clone(),
            goal: other.goal.clone(),
            notes: other.notes.clone(),
            ..self.clone()
        };
        named == *other
    }

    pub(crate) fn has_same_gear(&self, other: &Self) -> bool {
        (&self.items, self.credits) == (&other.items, other.credits)
    }

    fn is(&self, test: fn(ClassChoice) -> bool) -> bool {
        self.class.is_some_and(test)
    }

    fn is_partial_psychic(&self) -> bool {
        self.is(ClassChoice::is_psychic) && self.class != Some(ClassChoice::Psychic)
    }

    /// Disciplines with their levels.
    fn disciplines(&self) -> Vec<(Discipline, u8)> {
        (self.skills.iter())
            .filter_map(|(name, level)| Some((discipline(name)?, *level)))
            .collect()
    }

    /// The skills a focus could be for, if later rules depend on which one it is.
    pub fn skills_of(&self, focus: &KnownFocus, content: &Content) -> Vec<String> {
        let known = content.foci.iter().find(|known| known.name == focus.name);
        known.map_or(Vec::new(), |known| self.choices(known, content))
    }

    fn choices(&self, focus: &Focus, content: &Content) -> Vec<String> {
        let effects = || focus.levels.iter().flat_map(|level| &level.effects);
        let gives_points = effects().any(|e| matches!(e, Effect::PsychicPointsPerLevel(_)));
        if !focus.repeatable && !gives_points {
            return Vec::new();
        }
        let pick = effects().find_map(|effect| match effect {
            Effect::BonusSkill(pick) => Some(pick),
            _ => None,
        });
        match pick {
            // It's one the character has, as the focus gave it.
            Some(SkillPick::AnyPsychic) => {
                let most = if self.is_partial_psychic() { 1 } else { 6 };
                let own = self.disciplines().into_iter().take(most);
                own.map(|(own, _)| own.to_string()).collect()
            }
            Some(pick) => skills_for(content, pick),
            None => Vec::new(),
        }
    }
}

/// How complete each part is, and what's odd about it.
pub fn inspect(snapshot: &Snapshot, content: &Content) -> Vec<StepReport<Area>> {
    let mut notes = Notes::default();
    look(snapshot, content, &mut notes);
    notes.reports(&Area::ALL, &BTreeMap::new())
}

/// The character at that level, as far as it makes sense.
pub(crate) fn state<'a>(snapshot: &Snapshot, content: &'a Content) -> State<'a> {
    look(snapshot, content, &mut Notes::default())
}

fn look<'a>(snapshot: &Snapshot, content: &'a Content, notes: &mut Notes<Area>) -> State<'a> {
    identity(snapshot, content, notes);
    let scores = attributes(snapshot, notes);
    let skills = skills(snapshot, content, notes);
    let foci = foci(snapshot, content, notes);
    let (techniques, wild) = powers(snapshot, content, &foci, notes);
    let items = equipment(snapshot, content, notes);
    let items = placed(&items, strength(&scores), content);
    let own = (skills.keys().filter_map(|name| discipline(name))).next();
    let mut state = State {
        class: snapshot.class,
        own,
        level: snapshot.level,
        scores,
        lost: [0; 6],
        skills,
        foci,
        techniques,
        wild,
        before: None,
        rolls: Vec::new(),
        items,
        credits: snapshot.credits,
    };
    hit_points(snapshot, &mut state, notes);
    state
}

fn identity(snapshot: &Snapshot, content: &Content, notes: &mut Notes<Area>) {
    const AREA: Area = Area::Identity;
    if *snapshot != Snapshot::default() {
        notes.start(AREA);
    }
    if snapshot.name.trim().is_empty() {
        notes.missing(AREA, say!("Give the character a name"));
    }
    if snapshot.class.is_none() {
        notes.missing(AREA, say!("Which class is the character?"));
    }
    match snapshot.level {
        0 => notes.missing(AREA, say!("Which level is the character?")),
        1..=LAST_LEVEL => {}
        _ => notes.remark(
            AREA,
            say!(
                "Levels beyond {last_level} are at the GM's discretion",
                last_level = LAST_LEVEL
            ),
        ),
    }
    if let Some(name) = &snapshot.background
        && !content.backgrounds.iter().any(|known| known.name == *name)
    {
        notes.remark(
            AREA,
            say!("{name} isn't a background of the book", name = book(name)),
        );
    }
}

fn attributes(snapshot: &Snapshot, notes: &mut Notes<Area>) -> [Option<Total>; 6] {
    const AREA: Area = Area::Attributes;
    if snapshot.scores.iter().any(Option::is_some) {
        notes.start(AREA);
    }
    let mut known: [Option<Total>; 6] = Default::default();
    let mut missing: Vec<Attribute> = Vec::new();
    for ((to, score), attribute) in (known.iter_mut().zip(snapshot.scores)).zip(Attribute::ALL) {
        match score {
            None => missing.push(attribute),
            Some(score) if Score::new(score).is_err() => notes.missing(
                AREA,
                say!(
                    "{attribute} can't be {score}, scores go from 3 to 18",
                    attribute,
                    score
                ),
            ),
            Some(score) => *to = Some(from_sheet(score.into())),
        }
    }
    if !missing.is_empty() {
        notes.missing(
            AREA,
            say!(
                "Not known yet: {attributes}",
                attributes = list(missing, Joint::Comma)
            ),
        );
    }
    match snapshot.boosts {
        None if snapshot.level > 1 => notes.missing(
            AREA,
            say!("How often were attributes raised with skill points?"),
        ),
        None | Some(0) => {}
        Some(boosts) => match MINIMUM.get(usize::from(boosts) - 1) {
            None => notes.remark(
                AREA,
                say!(
                    "Attributes can be raised {most_boosts} times at most",
                    most_boosts = MOST_BOOSTS
                ),
            ),
            Some(minimum) if (1..*minimum).contains(&snapshot.level) => notes.remark(
                AREA,
                say!(
                    "Raising attributes for time {boosts} needs character level {minimum}",
                    boosts,
                    minimum
                ),
            ),
            Some(_) => {}
        },
    }
    known
}

fn from_sheet(value: i32) -> Total {
    Total::default().with(Source::Own(k("on the sheet")), value)
}

fn skills(snapshot: &Snapshot, content: &Content, notes: &mut Notes<Area>) -> BTreeMap<String, u8> {
    const AREA: Area = Area::Skills;
    if !snapshot.skills.is_empty() || snapshot.unspent.is_some() {
        notes.start(AREA);
    }
    let mut known = BTreeMap::new();
    for (name, level) in &snapshot.skills {
        if discipline(name).is_none() && !content.skills.iter().any(|skill| skill.name == *name) {
            notes.missing(
                AREA,
                say!("There's no skill called {name}", name = book(name)),
            );
            continue;
        }
        let Some(minimum) = MINIMUM.get(usize::from(*level)) else {
            notes.missing(
                AREA,
                say!(
                    "{name} can't be at level {level}, skills go from 0 to {highest_skill}",
                    name = book(name),
                    level,
                    highest_skill = HIGHEST_SKILL
                ),
            );
            continue;
        };
        if (1..*minimum).contains(&snapshot.level) {
            notes.remark(
                AREA,
                say!(
                    "{name}-{level} needs character level {minimum}",
                    name = book(name),
                    level,
                    minimum
                ),
            );
        }
        known.insert(name.clone(), *level);
    }
    if snapshot.unspent.is_none() && snapshot.level > 1 {
        notes.missing(AREA, say!("How many skill points are left to spend?"));
    }
    known
}

fn foci<'a>(snapshot: &Snapshot, content: &'a Content, notes: &mut Notes<Area>) -> Vec<Taken<'a>> {
    const AREA: Area = Area::Foci;
    let mut taken = Vec::new();
    for known in &snapshot.foci {
        notes.start(AREA);
        let KnownFocus { name, level, .. } = known;
        let Some(focus) = content.foci.iter().find(|focus| focus.name == *name) else {
            notes.missing(
                AREA,
                say!("There's no focus called {name}", name = book(name)),
            );
            continue;
        };
        if !(1..=focus.levels.len()).contains(&usize::from(*level)) {
            notes.missing(
                AREA,
                say!("{name} can't be at level {level}", name = book(name), level),
            );
            continue;
        }
        let choices = snapshot.choices(focus, content);
        let skill = match (&choices[..], &known.skill) {
            ([], _) => None,
            ([only], None) => Some(only.clone()),
            (_, None) => {
                notes.missing(
                    AREA,
                    say!("{name}: which skill is it for?", name = book(name)),
                );
                None
            }
            (_, Some(skill)) if choices.contains(skill) => Some(skill.clone()),
            (_, Some(skill)) => {
                notes.missing(
                    AREA,
                    say!(
                        "{name}: {skill} can't be chosen here",
                        name = book(name),
                        skill = book(skill)
                    ),
                );
                None
            }
        };
        taken.push(Taken {
            focus,
            level: (*level).into(),
            skill,
        });
    }
    taken
}

/// All techniques, and the discipline of the first wild talent.
fn powers(
    snapshot: &Snapshot,
    content: &Content,
    foci: &[Taken<'_>],
    notes: &mut Notes<Area>,
) -> (Vec<String>, Option<Discipline>) {
    const AREA: Area = Area::Powers;
    let own = snapshot.disciplines();
    if !own.is_empty() || !snapshot.techniques.is_empty() {
        notes.start(AREA);
    }
    let psychic = snapshot.is(ClassChoice::is_psychic);
    match own.len() {
        0 if psychic => notes.missing(AREA, say!("Which disciplines does the psychic have?")),
        1.. if !psychic && snapshot.class.is_some() => {
            notes.remark(AREA, say!("Only psychics learn psychic skills"));
        }
        number @ 2.. if snapshot.is_partial_psychic() => notes.missing(
            AREA,
            say!("A partial psychic has one discipline, not {number}", number),
        ),
        _ => {}
    }

    let mut known: Vec<String> = (content.techniques.iter())
        .filter(|t| t.level == 0 && own.iter().any(|(own, _)| *own == t.discipline))
        .map(|t| t.name.clone())
        .collect();
    let lone: u32 = (foci.iter().flat_map(Taken::effects))
        .map(|effect| match effect {
            Effect::LoneTechniques(number) => *number,
            _ => 0,
        })
        .sum();
    let mut talents = Vec::new();
    for name in &snapshot.techniques {
        let Some(technique) = content.techniques.iter().find(|t| t.name == *name) else {
            notes.missing(
                AREA,
                say!("There's no technique called {name}", name = book(name)),
            );
            continue;
        };
        if known.contains(name) {
            continue;
        }
        known.push(name.clone());
        let level = own.iter().find(|(own, _)| *own == technique.discipline);
        if level.is_some_and(|(_, level)| *level >= technique.level) {
            continue;
        }
        if level.is_none() && talents.len() < lone as usize {
            talents.push(technique.discipline);
            continue;
        }
        notes.remark(
            AREA,
            say!(
                "{name} needs {discipline}-{level}",
                name = book(name),
                discipline = technique.discipline,
                level = technique.level
            ),
        );
    }
    if talents.len() < lone as usize {
        notes.start(AREA);
        let text = match talents.len() {
            0 => say_n!(
                lone,
                "Wild Psychic Talent {n} gives {n} technique, and there are none",
                "Wild Psychic Talent {n} gives {n} techniques, and there are none"
            ),
            _ => say_n!(
                lone,
                "Wild Psychic Talent {n} gives {n} technique, and only 1 is listed",
                "Wild Psychic Talent {n} gives {n} techniques, and only 1 is listed"
            ),
        };
        notes.missing(AREA, text);
    }
    known.sort();
    (known, talents.first().copied())
}

fn hit_points(snapshot: &Snapshot, state: &mut State<'_>, notes: &mut Notes<Area>) {
    const AREA: Area = Area::HitPoints;
    let Some(maximum) = snapshot.hit_points else {
        notes.missing(AREA, say!("What's the maximum of hit points?"));
        return;
    };
    notes.start(AREA);
    let maximum = i32::from(maximum);
    let level = snapshot.level;
    let (Some(bonus), 1..) = (state.hit_points_per_level(), level) else {
        return;
    };
    let levels = i32::from(level);
    state.before = Some((level, maximum - levels * bonus));
    if let Some(constitution) = state.modifier(Attribute::Constitution) {
        // It may have been lower for a part of the levels, if an attribute was raised.
        let lowest = constitution - i32::from(snapshot.boosts.is_some_and(|boosts| boosts > 0));
        let least = levels * ((1 + lowest).max(1) + bonus);
        let most = levels * ((6 + constitution).max(1) + bonus);
        if !(least..=most).contains(&maximum) {
            notes.remark(
                AREA,
                say!(
                    "By the book, they're from {least} to {most} at this level",
                    least,
                    most
                ),
            );
        }
    }
}

fn equipment(snapshot: &Snapshot, content: &Content, notes: &mut Notes<Area>) -> Vec<Owned> {
    const AREA: Area = Area::Equipment;
    if !snapshot.items.is_empty() || snapshot.credits.is_some() {
        notes.start(AREA);
    }
    let unknown: Vec<&str> = (snapshot.items.iter())
        .map(|item| item.name.as_str())
        .filter(|name| content.price(name).is_none())
        .collect();
    if !unknown.is_empty() {
        let text = say!(
            "The rules don't know {names}",
            names = list(unknown, Joint::Comma)
        );
        notes.remark(AREA, text);
    }
    (snapshot.items.iter())
        .map(|item| Owned {
            item: item.name.clone(),
            called: item.called.clone(),
            count: item.count,
            place: item.place,
        })
        .collect()
}
