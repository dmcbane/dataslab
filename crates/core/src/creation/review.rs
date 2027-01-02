use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::picks::{Picks, Slot, SlotKind, discipline};
use super::sheet::{FocusLine, Sheet, State};
use super::{AttributeChoice, ClassChoice, Creation, Equipment, FocusChoice, Table, Training};
use crate::content::{
    Audience, Background, Content, Effect, Focus, FocusKind, Growth, Price, SkillPick,
};
use crate::play::{Place, placed};
use crate::said::{Said, book, k};
use crate::{Attribute, Discipline, HitPointRoll, Score, Source, Total, say, say_n};

/// The scores to assign instead of rolling.
pub const ARRAY: [u8; 6] = [14, 12, 11, 10, 9, 7];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Review {
    pub steps: Vec<StepReport>,
    pub slots: Vec<Slot>,
    pub sheet: Sheet,
}

/// The steps in the order of the book.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Attributes,
    Background,
    Class,
    Foci,
    Powers,
    FreeSkill,
    HitPoints,
    Equipment,
    Identity,
}

impl Step {
    pub const ALL: [Self; 9] = [
        Self::Attributes,
        Self::Background,
        Self::Class,
        Self::Foci,
        Self::Powers,
        Self::FreeSkill,
        Self::HitPoints,
        Self::Equipment,
        Self::Identity,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Nothing is chosen yet.
    ToDo,
    /// Something is still missing.
    Unfinished,
    /// Complete, but not by the book.
    BreaksRule,
    /// Not by the book, and the GM allows it.
    Allowed,
    Done,
    /// Can stay empty.
    Optional,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StepReport<S = Step> {
    pub step: S,
    pub status: Status,
    /// Why it has that status.
    pub notes: Vec<Note>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Note {
    pub text: Said,
    /// For a broken rule, where the GM's reason goes in [`Creation::accepted`]. It names what broke the rule, so
    /// that another choice has to be allowed anew.
    pub key: Option<String>,
    /// The GM's reason to allow it.
    pub accepted: Option<String>,
}

enum Found {
    Missing,
    Broken(String),
    Remark,
}

/// What's wrong with the steps, and which were started.
pub(crate) struct Notes<S = Step> {
    found: Vec<(S, Found, Said)>,
    started: Vec<S>,
}

impl<S> Default for Notes<S> {
    fn default() -> Self {
        Self {
            found: Vec::new(),
            started: Vec::new(),
        }
    }
}

impl<S: Copy + PartialEq> Notes<S> {
    pub fn missing(&mut self, step: S, text: Said) {
        self.found.push((step, Found::Missing, text));
    }

    pub fn broken(&mut self, step: S, key: String, text: Said) {
        self.found.push((step, Found::Broken(key), text));
    }

    pub fn remark(&mut self, step: S, text: Said) {
        self.found.push((step, Found::Remark, text));
    }

    pub fn start(&mut self, step: S) {
        self.started.push(step);
    }

    /// `accepted` has the GM's reasons by the keys of the notes.
    pub fn reports(&self, steps: &[S], accepted: &BTreeMap<String, String>) -> Vec<StepReport<S>> {
        let report = |step: S| {
            let of_step = || self.found.iter().filter(move |(s, ..)| *s == step);
            let notes: Vec<Note> = of_step()
                .map(|(_, found, text)| {
                    let key = match found {
                        Found::Broken(key) => Some(key.clone()),
                        Found::Missing | Found::Remark => None,
                    };
                    Note {
                        text: text.clone(),
                        accepted: key.as_ref().and_then(|k| accepted.get(k).cloned()),
                        key,
                    }
                })
                .collect();
            let missing = of_step().any(|(_, found, _)| matches!(found, Found::Missing));
            let started = self.started.contains(&step);
            let status = match (started, missing) {
                (false, true) => Status::ToDo,
                (false, false) => Status::Optional,
                (true, true) => Status::Unfinished,
                (true, false)
                    if notes
                        .iter()
                        .any(|n| n.key.is_some() && n.accepted.is_none()) =>
                {
                    Status::BreaksRule
                }
                (true, false) if notes.iter().any(|n| n.key.is_some()) => Status::Allowed,
                (true, false) => Status::Done,
            };
            StepReport {
                step,
                status,
                notes,
            }
        };
        steps.iter().map(|step| report(*step)).collect()
    }
}

/// Works out everything about a character being made.
pub fn review(creation: &Creation, content: &Content) -> Review {
    let mut notes = Notes::default();
    let (state, slots) = make(creation, content, &mut notes);
    Review {
        steps: notes.reports(&Step::ALL, &creation.accepted),
        slots,
        sheet: Sheet::new(&state, content),
    }
}

/// Goes through the steps. What comes out is the character at level 1, as far as it's made.
pub(crate) fn make<'a>(
    creation: &Creation,
    content: &'a Content,
    notes: &mut Notes,
) -> (State<'a>, Vec<Slot>) {
    let mut picks = Picks::new(creation, content);
    let mut scores = attributes(creation, notes);
    background(creation, content, &mut picks, &mut scores, notes);
    class(creation, &mut picks, notes);
    let own = picks.disciplines().first().map(|(own, _)| *own);
    let foci = foci(creation, content, &mut picks, notes);
    let (techniques, wild) = powers(creation, content, &mut picks, &foci, notes);

    let free = picks.below_level_1();
    if creation.picks.contains_key("free skill") {
        notes.start(Step::FreeSkill);
    }
    picks.gain(
        Step::FreeSkill,
        "free skill".into(),
        say!("Free skill"),
        free,
        notes,
    );

    let hit_die = match creation.hit_die {
        None => {
            notes.missing(Step::HitPoints, say!("Roll the hit die"));
            None
        }
        Some(die) => {
            notes.start(Step::HitPoints);
            if (1..=6).contains(&die) {
                Some(die)
            } else {
                notes.missing(
                    Step::HitPoints,
                    say!("A hit die shows 1 to 6, not {die}", die),
                );
                None
            }
        }
    };
    let (items, credits) = equipment(creation, content, notes);
    if creation.name.trim().is_empty() {
        notes.missing(Step::Identity, say!("Give the character a name"));
    }
    if creation.goal.trim().is_empty() {
        notes.remark(Step::Identity, say!("No goal yet"));
    }
    if !creation.name.is_empty() || !creation.goal.is_empty() {
        notes.start(Step::Identity);
    }

    let items = placed(&items, strength(&scores), content);
    let mut state = State {
        class: creation.class,
        own,
        level: 1,
        scores,
        lost: [0; 6],
        skills: picks.skills,
        foci,
        techniques,
        wild,
        before: None,
        rolls: Vec::new(),
        items,
        credits,
    };
    state.rolls = (hit_die.zip(state.modifier(Attribute::Constitution)))
        .and_then(|(die, constitution)| HitPointRoll::new(&[die], constitution).ok())
        .into_iter()
        .collect();
    (state, picks.slots)
}

/// A score with its parts, or nothing while it isn't known.
pub(crate) type Scores = [Option<Total>; 6];

pub(crate) fn strength(scores: &Scores) -> Option<Score> {
    let score = scores[Attribute::Strength as usize].as_ref()?.value();
    Score::new(u8::try_from(score).ok()?).ok()
}

fn attributes(creation: &Creation, notes: &mut Notes) -> Scores {
    const STEP: Step = Step::Attributes;
    let Some(choice) = &creation.attributes else {
        notes.missing(STEP, say!("Roll or assign the attributes"));
        return Default::default();
    };
    notes.start(STEP);
    let (scores, raised, source) = match choice {
        AttributeChoice::Rolled { scores, raised } => (scores, *raised, k("rolled")),
        AttributeChoice::Array { scores } => (scores, None, k("array")),
    };
    match scores.iter().filter(|score| score.is_none()).count() {
        0 => {}
        open if matches!(choice, AttributeChoice::Array { .. }) => notes.missing(
            STEP,
            say_n!(
                open,
                "{n} score left to assign",
                "{n} scores left to assign"
            ),
        ),
        open => notes.missing(
            STEP,
            say_n!(open, "{n} score left to roll", "{n} scores left to roll"),
        ),
    }
    if matches!(choice, AttributeChoice::Array { .. }) {
        let mut left = ARRAY.to_vec();
        let fits = scores.iter().flatten().all(|score| {
            let found = left.iter().position(|free| free == score);
            found.map(|at| left.remove(at)).is_some()
        });
        if !fits {
            let given: Vec<String> = scores.iter().flatten().map(u8::to_string).collect();
            notes.broken(
                STEP,
                format!("array/{}", given.join(",")),
                say!("The array has 14, 12, 11, 10, 9 and 7, each once"),
            );
        }
    }
    let mut known = Scores::default();
    for ((to, score), attribute) in known.iter_mut().zip(scores).zip(Attribute::ALL) {
        let Some(score) = *score else { continue };
        if Score::new(score).is_err() {
            notes.missing(
                STEP,
                say!(
                    "{attribute} can't be {score}, three dice show 3 to 18",
                    attribute,
                    score
                ),
            );
            continue;
        }
        let mut total = Total::default().with(Source::Own(source), score.into());
        if raised == Some(attribute) {
            if score > 14 {
                notes.broken(
                    STEP,
                    format!("lowered/{attribute}/{score}"),
                    say!("Changing {attribute} to 14 lowers it", attribute),
                );
            }
            total = Total::default().with(Source::Own(k("changed to 14")), 14);
        }
        *to = Some(total);
    }
    known
}

fn background(
    creation: &Creation,
    content: &Content,
    picks: &mut Picks<'_>,
    scores: &mut Scores,
    notes: &mut Notes,
) {
    const STEP: Step = Step::Background;
    let Some(name) = &creation.background else {
        notes.missing(STEP, say!("Choose a background"));
        return;
    };
    notes.start(STEP);
    let Some(background) = content.backgrounds.iter().find(|b| b.name == *name) else {
        notes.missing(
            STEP,
            say!("There's no background called {name}", name = book(name)),
        );
        return;
    };
    let free = picks.skills_for(&background.free_skill);
    picks.gain(
        STEP,
        format!("{name}/free"),
        Said::of(book(name)),
        free,
        notes,
    );

    match &creation.training {
        None => notes.missing(STEP, say!("Choose how to gain the other skills")),
        Some(Training::Quick) => {
            // The free skill is one of the three.
            let mut others = background.quick_skills.clone();
            if let Some(at) = others
                .iter()
                .position(|pick| *pick == background.free_skill)
            {
                others.remove(at);
            }
            for (pick, number) in others.iter().zip(1..) {
                let options = picks.skills_for(pick);
                let key = format!("{name}/quick/{number}");
                picks.gain(STEP, key, say!("Quick skill"), options, notes);
            }
        }
        Some(Training::Pick { learning }) => {
            match learning.iter().filter(|pick| pick.is_none()).count() {
                0 => {}
                open => notes.missing(
                    STEP,
                    say_n!(
                        open,
                        "{n} skill of the Learning table left to pick",
                        "{n} skills of the Learning table left to pick"
                    ),
                ),
            }
            for (result, number) in learning.iter().zip(1..) {
                let Some(result) = *result else { continue };
                learn(background, number, result, true, picks, notes);
            }
        }
        Some(Training::Roll { rolls }) => {
            match 3_usize.checked_sub(rolls.len()) {
                Some(0) => {}
                Some(open) => notes.missing(STEP, say_n!(open, "{n} roll left", "{n} rolls left")),
                None => notes.broken(
                    STEP,
                    format!("rolls/{}", rolls.len()),
                    say!("There are {rolls} rolls instead of 3", rolls = rolls.len()),
                ),
            }
            for (roll, number) in rolls.iter().zip(1..) {
                match roll.table {
                    Table::Growth => grow(background, number, roll.result, picks, scores, notes),
                    Table::Learning => learn(background, number, roll.result, false, picks, notes),
                }
            }
        }
    }
}

fn learn(
    background: &Background,
    number: usize,
    result: u8,
    picked: bool,
    picks: &mut Picks<'_>,
    notes: &mut Notes,
) {
    let name = &background.name;
    let entry = usize::from(result).checked_sub(1);
    let Some(pick) = entry.and_then(|entry| background.learning.get(entry)) else {
        notes.missing(
            Step::Background,
            say!("The Learning table has no result {result}", result),
        );
        return;
    };
    if picked && *pick == SkillPick::Any {
        notes.broken(
            Step::Background,
            format!("any-skill/{name}/{number}"),
            say!("\"Any Skill\" can only be rolled, not picked"),
        );
    }
    let options = picks.skills_for(pick);
    let key = format!("{name}/learning/{number}/{result}");
    let label = match picked {
        true => say!("Pick {number}, {pick}", number, pick),
        false => say!("Roll {number}, {pick}", number, pick),
    };
    picks.gain(Step::Background, key, label, options, notes);
}

fn grow(
    background: &Background,
    number: usize,
    result: u8,
    picks: &mut Picks<'_>,
    scores: &mut Scores,
    notes: &mut Notes,
) {
    const STEP: Step = Step::Background;
    let name = &background.name;
    let entry = usize::from(result).checked_sub(1);
    let Some(growth) = entry.and_then(|entry| background.growth.get(entry)) else {
        notes.missing(
            STEP,
            say!("The Growth table has no result {result}", result),
        );
        return;
    };
    let key = format!("{name}/growth/{number}/{result}");
    let label = say!("Roll {number}, {pick}", number, pick = growth);
    let (points, attributes) = match growth {
        Growth::Skill(pick) => {
            let options = picks.skills_for(pick);
            picks.gain(STEP, key, label, options, notes);
            return;
        }
        Growth::AnyAttribute(points) => (*points, &Attribute::ALL[..]),
        Growth::Physical(points) => (*points, &Attribute::ALL[..3]),
        Growth::Mental(points) => (*points, &Attribute::ALL[3..]),
    };
    let options = attributes.iter().map(ToString::to_string).collect();
    let chosen = picks.choose(
        STEP,
        SlotKind::Attribute,
        key.clone(),
        label,
        options,
        points.into(),
        notes,
    );
    for attribute in attributes {
        let name = attribute.to_string();
        let raise = chosen.iter().filter(|chosen| **chosen == name).count() as i32;
        let Some(score) = &mut scores[*attribute as usize] else {
            continue;
        };
        let lost = (score.value() + raise - 18).max(0);
        *score = std::mem::take(score).with(Source::Own(k("background")), raise - lost);
        if lost > 0 {
            notes.broken(
                STEP,
                format!("above-18/{key}/{name}/{lost}"),
                say_n!(
                    lost,
                    "{attribute} can't go above 18, so {n} point is lost",
                    "{attribute} can't go above 18, so {n} points are lost",
                    attribute
                ),
            );
        }
    }
}

fn class(creation: &Creation, picks: &mut Picks<'_>, notes: &mut Notes) {
    const STEP: Step = Step::Class;
    let Some(class) = creation.class else {
        notes.missing(STEP, say!("Choose a class"));
        return;
    };
    notes.start(STEP);
    let disciplines = match class {
        ClassChoice::Psychic => 2,
        _ if class.is_psychic() => 1,
        _ => 0,
    };
    for number in 1..=disciplines {
        let options = picks.skills_for(&SkillPick::AnyPsychic);
        let label = match disciplines {
            1 => say!("Psychic discipline"),
            _ => say!("Psychic discipline {number}", number),
        };
        picks.gain(STEP, format!("class/{number}"), label, options, notes);
    }
}

/// A focus that was chosen, maybe more than once.
#[derive(Clone)]
pub(crate) struct Taken<'a> {
    pub focus: &'a Focus,
    pub level: usize,
    /// The bonus skill chosen with it.
    pub skill: Option<String>,
}

impl Taken<'_> {
    /// The effects of all levels taken.
    pub fn effects(&self) -> impl Iterator<Item = &Effect> {
        (self.focus.levels.iter().take(self.level)).flat_map(|level| &level.effects)
    }

    pub fn line(&self) -> FocusLine {
        FocusLine {
            name: self.focus.name.clone(),
            level: self.level,
            // Others can be taken only once, so there's nothing to tell apart.
            detail: self.skill.clone().filter(|_| self.focus.repeatable),
        }
    }
}

fn foci<'a>(
    creation: &Creation,
    content: &'a Content,
    picks: &mut Picks<'_>,
    notes: &mut Notes,
) -> Vec<Taken<'a>> {
    const STEP: Step = Step::Foci;
    let is = |test: fn(ClassChoice) -> bool| creation.class.is_some_and(test);
    let foci = &creation.foci;
    let mut wanted: Vec<(&str, &Option<FocusChoice>, Said)> =
        vec![("free", &foci.free, say!("Choose a focus"))];
    if is(ClassChoice::is_expert) {
        wanted.push((
            "expert",
            &foci.expert,
            say!("Choose the free non-combat focus of the Expert"),
        ));
    }
    if is(ClassChoice::is_warrior) {
        wanted.push((
            "warrior",
            &foci.warrior,
            say!("Choose the free combat focus of the Warrior"),
        ));
    }

    let mut taken: Vec<Taken<'a>> = Vec::new();
    for (origin, choice, missing) in wanted {
        let Some(choice) = choice else {
            notes.missing(STEP, missing);
            continue;
        };
        notes.start(STEP);
        let name = &choice.name;
        let Some(focus) = content.foci.iter().find(|focus| focus.name == *name) else {
            notes.missing(
                STEP,
                say!("There's no focus called {name}", name = book(name)),
            );
            continue;
        };
        let wrong_kind = match origin {
            "expert" if focus.kind != FocusKind::NonCombat => {
                Some(say!("{name} isn't a non-combat focus", name = book(name)))
            }
            "warrior" if focus.kind != FocusKind::Combat => {
                Some(say!("{name} isn't a combat focus", name = book(name)))
            }
            _ => None,
        };
        if let Some(why) = wrong_kind {
            notes.broken(STEP, format!("focus-kind/{origin}/{name}"), why);
        }
        let before = taken.iter().position(|taken| taken.focus.name == *name);
        if let Some(before) = before
            && !(focus.repeatable && choice.again)
        {
            let taken = &mut taken[before];
            if taken.level == focus.levels.len() {
                notes.broken(
                    STEP,
                    format!("focus-level/{name}/{}", taken.level + 1),
                    say!(
                        "{name} has no level {level}",
                        name = book(name),
                        level = taken.level + 1
                    ),
                );
            } else {
                taken.level += 1;
                let key = format!("focus/{origin}/{name}/{}", taken.level);
                let skill = taken.skill.clone();
                bonus_skills(focus, taken.level, key, skill, creation, picks, notes);
            }
            continue;
        }
        let psychic = is(ClassChoice::is_psychic);
        match focus.audience {
            Audience::Psychics if !psychic => notes.broken(
                STEP,
                format!("audience/{name}"),
                say!("{name} is only for psychics", name = book(name)),
            ),
            Audience::NotPsychics if psychic => notes.broken(
                STEP,
                format!("audience/{name}"),
                say!("{name} isn't for psychics", name = book(name)),
            ),
            _ => {}
        }
        let key = format!("focus/{origin}/{name}");
        let skill = bonus_skills(focus, 1, key, None, creation, picks, notes);
        if let Some(skill) = &skill
            && focus.repeatable
            && taken
                .iter()
                .any(|t| t.focus.name == *name && t.skill.as_ref() == Some(skill))
        {
            notes.broken(
                STEP,
                format!("twice/{name}/{skill}"),
                say!(
                    "{name} in {skill} is taken twice",
                    name = book(name),
                    skill = book(skill)
                ),
            );
        }
        taken.push(Taken {
            focus,
            level: 1,
            skill,
        });
    }
    taken
}

/// Gains the bonus skill of a level of a focus. The same key at level 1 keeps the choice when foci change places.
fn bonus_skills(
    focus: &Focus,
    level: usize,
    key: String,
    mut gained: Option<String>,
    creation: &Creation,
    picks: &mut Picks<'_>,
    notes: &mut Notes,
) -> Option<String> {
    for effect in &focus.levels[level - 1].effects {
        let Effect::BonusSkill(pick) = effect else {
            continue;
        };
        let mut options = picks.skills_for(pick);
        // A partial psychic has one discipline for good.
        let partial = creation
            .class
            .is_some_and(|class| class.is_psychic() && class != ClassChoice::Psychic);
        if *pick == SkillPick::AnyPsychic
            && partial
            && let Some((own, _)) = picks.disciplines().first()
        {
            options = vec![own.to_string()];
        }
        gained = picks.gain(
            Step::Foci,
            key.clone(),
            Said::of(book(&focus.name)),
            options,
            notes,
        );
    }
    gained
}

/// Chooses techniques. Returns the names of all a character has, and the discipline of a wild talent.
fn powers(
    creation: &Creation,
    content: &Content,
    picks: &mut Picks<'_>,
    taken: &[Taken<'_>],
    notes: &mut Notes,
) -> (Vec<String>, Option<Discipline>) {
    const STEP: Step = Step::Powers;
    let of_level = |discipline: Discipline, level: u8| {
        (content.techniques.iter()).filter(move |t| t.discipline == discipline && t.level == level)
    };
    let mut known: Vec<String> = Vec::new();
    for (discipline, level) in picks.disciplines() {
        notes.start(STEP);
        known.extend(of_level(discipline, 0).map(|core| core.name.clone()));
        if level >= 1 {
            let options = of_level(discipline, 1).map(|t| t.name.clone()).collect();
            known.extend(picks.choose(
                STEP,
                SlotKind::Technique,
                format!("technique/{discipline}"),
                Said::of(discipline),
                options,
                1,
                notes,
            ));
        }
    }

    let lone: u32 = (taken.iter().flat_map(Taken::effects))
        .map(|effect| match effect {
            Effect::LoneTechniques(number) => *number,
            _ => 0,
        })
        .sum();
    let mut first = None;
    for number in 1..=lone {
        notes.start(STEP);
        let key = format!("wild/{number}");
        let label = match lone {
            1 => say!("Wild talent"),
            _ => say!("Wild talent {number}", number),
        };
        let chosen = picks.choose(
            STEP,
            SlotKind::Discipline,
            key.clone(),
            label.clone(),
            picks.skills_for(&SkillPick::AnyPsychic),
            1,
            notes,
        );
        let Some(own) = chosen.first().and_then(|name| discipline(name)) else {
            continue;
        };
        let options = wild_techniques(content, own, first, &known);
        first = first.or(Some(own));
        known.extend(picks.choose(
            STEP,
            SlotKind::Technique,
            format!("{key}/{own}"),
            say!("{label}, {own}", label, own = book(own)),
            options,
            1,
            notes,
        ));
    }
    if known.is_empty() && lone == 0 && !creation.class.is_some_and(ClassChoice::is_psychic) {
        notes.remark(STEP, say!("This character has no psychic powers"));
    }
    known.sort();
    (known, first)
}

/// What a wild talent can be in a discipline. A later one may build on the first.
pub(crate) fn wild_techniques(
    content: &Content,
    own: Discipline,
    first: Option<Discipline>,
    known: &[String],
) -> Vec<String> {
    (content.techniques.iter())
        .filter(|t| t.discipline == own)
        .filter(|t| t.level == 0 || (t.level == 1 && (t.stands_alone || first == Some(own))))
        .map(|technique| technique.name.clone())
        .filter(|name| !known.contains(name))
        .collect()
}

/// Something owned, with the name the package gives it.
#[derive(Clone)]
pub(crate) struct Owned {
    pub item: String,
    pub called: Option<String>,
    pub count: u32,
    /// Where it is, if somebody has said so.
    pub place: Option<Place>,
}

fn equipment(
    creation: &Creation,
    content: &Content,
    notes: &mut Notes,
) -> (Vec<Owned>, Option<i64>) {
    const STEP: Step = Step::Equipment;
    let Some(equipment) = &creation.equipment else {
        notes.missing(STEP, say!("Choose a package, or roll credits"));
        return (Vec::new(), None);
    };
    notes.start(STEP);
    match equipment {
        Equipment::Package { name } if name.is_empty() => {
            notes.missing(STEP, say!("Choose a package"));
            (Vec::new(), None)
        }
        Equipment::Package { name } => {
            let Some(package) = content.packages.iter().find(|p| p.name == *name) else {
                notes.missing(
                    STEP,
                    say!("There's no package called {name}", name = book(name)),
                );
                return (Vec::new(), None);
            };
            let items = (package.items.iter())
                .map(|item| Owned {
                    item: item.item.clone(),
                    called: item.called.clone(),
                    count: item.count,
                    place: None,
                })
                .collect();
            (items, Some(package.credits.into()))
        }
        Equipment::Credits { dice, bought } => {
            let credits = match dice {
                [Some(a @ 1..=6), Some(b @ 1..=6)] => Some((i64::from(*a) + i64::from(*b)) * 100),
                _ => {
                    notes.missing(STEP, say!("Roll 2d6 for the credits"));
                    None
                }
            };
            let mut spent = 0;
            let mut items = Vec::new();
            for purchase in bought {
                let name = &purchase.item;
                match content.price(name) {
                    None => {
                        notes.missing(
                            STEP,
                            say!("There's no item called {name}", name = book(name)),
                        );
                        continue;
                    }
                    Some(Price::Credits(cost)) => {
                        spent += i64::from(cost) * i64::from(purchase.count);
                    }
                    Some(Price::NotListed) => notes.broken(
                        STEP,
                        format!("no-price/{name}/{}", purchase.count),
                        say!("{name} has no price", name = book(name)),
                    ),
                }
                items.push(Owned {
                    item: name.clone(),
                    called: None,
                    count: purchase.count,
                    place: None,
                });
            }
            let left = credits.map(|credits| credits - spent);
            if let Some(over) = left.filter(|left| *left < 0) {
                notes.broken(
                    STEP,
                    format!("overspent/{}", -over),
                    say_n!(
                        -over,
                        "{n} credit too many is spent",
                        "{n} credits too many are spent"
                    ),
                );
            }
            (items, left)
        }
    }
}
