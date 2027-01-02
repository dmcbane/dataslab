//! One event after the other. Pages 56 and 57 of the book.

use std::collections::BTreeMap;

use super::{AdvanceStep, Event, Gain, GainReport, Offer, Pick, Points, Start, What};
use crate::content::{Audience, Content, Effect, Focus, SkillKind, SkillPick};
use crate::creation::picks::{discipline, skills_for};
use crate::creation::review::{Notes, Taken, make, wild_techniques};
use crate::creation::sheet::State;
use crate::creation::{ClassChoice, FocusChoice, Sheet, SlotKind, StepReport};
use crate::said::{IntoArg, Joint, Said, book, k, list};
use crate::snapshot;
use crate::{Attribute, Discipline, Error, HitPointRoll, Source, Total, say, say_n};

pub(crate) const HIGHEST_SKILL: u8 = 4;
pub(crate) const MOST_BOOSTS: u8 = 5;
/// The character level needed for skill levels 0 to 4, and for the first to fifth boost of an attribute.
pub(crate) const MINIMUM: [u8; 5] = [1, 1, 3, 6, 9];
const FOCUS_LEVELS: [u8; 4] = [2, 5, 7, 10];
/// What the bonus skill of a focus is worth after the creation.
const BONUS_SKILL: u32 = 3;
pub(crate) const LAST_LEVEL: u8 = 10;

/// A character at some point of the ledger.
#[derive(Clone)]
pub(crate) struct Progress<'a> {
    pub state: State<'a>,
    pub points: Points,
    /// How many times attributes were raised.
    boosts: u8,
}

pub(super) struct Outcome<'a> {
    pub now: Progress<'a>,
    pub steps: Vec<StepReport<AdvanceStep>>,
    pub gains: Vec<GainReport>,
    /// For the history.
    pub lines: Vec<Said>,
}

/// What points are spent on, which decides which ones can be.
#[derive(Clone, Copy)]
enum Purpose {
    Combat,
    General,
    Psychic(Discipline),
    Attribute,
}

impl Points {
    /// Takes those first that can be spent on the least. Returns how many are missing.
    fn pay(&mut self, mut cost: u32, purpose: Purpose) -> u32 {
        let mut take = |pool: &mut u32| {
            let paid = cost.min(*pool);
            *pool -= paid;
            cost -= paid;
        };
        match purpose {
            Purpose::Combat | Purpose::Attribute => {}
            Purpose::General => take(&mut self.expert),
            Purpose::Psychic(own) => {
                if let Some(pool) = self.training.get_mut(&own.to_string()) {
                    take(pool);
                }
                take(&mut self.psychic);
            }
        }
        take(&mut self.general);
        cost
    }
}

fn purpose(skill: &str, content: &Content) -> Option<Purpose> {
    if let Some(own) = discipline(skill) {
        return Some(Purpose::Psychic(own));
    }
    let skill = content.skills.iter().find(|known| known.name == skill)?;
    Some(match skill.kind {
        SkillKind::Combat => Purpose::Combat,
        SkillKind::General => Purpose::General,
    })
}

impl<'a> Progress<'a> {
    pub fn new(start: &Start, content: &'a Content) -> Self {
        match start {
            Start::Creation(creation) => Self {
                state: make(creation, content, &mut Notes::default()).0,
                points: Points::default(),
                boosts: 0,
            },
            Start::Snapshot(known) => Self {
                state: snapshot::state(known, content),
                points: known.unspent.clone().unwrap_or_default(),
                boosts: known.boosts.unwrap_or(0),
            },
        }
    }

    fn is(&self, test: fn(ClassChoice) -> bool) -> bool {
        self.state.class.is_some_and(test)
    }

    fn is_partial_psychic(&self) -> bool {
        self.is(|class| class.is_psychic() && class != ClassChoice::Psychic)
    }

    /// Why a discipline can't be learned.
    fn closed(&self, wanted: Discipline) -> Option<Said> {
        if !self.is(ClassChoice::is_psychic) {
            return Some(say!("Only psychics learn psychic skills"));
        }
        match self.state.own {
            Some(own) if self.is_partial_psychic() && own != wanted => Some(say!(
                "A partial psychic has no discipline but {own}",
                own = book(own)
            )),
            _ => None,
        }
    }

    /// The level a skill would rise to. It can be too high.
    fn next(&self, skill: &str) -> u8 {
        self.state.skills.get(skill).map_or(0, |level| level + 1)
    }

    /// What the next level of a skill costs, and how much of it is there already.
    fn cost(&self, skill: &str) -> (u32, u32) {
        let cost = u32::from(self.next(skill)) + 1;
        let credit = self.points.credit.get(skill).copied().unwrap_or(0);
        (cost, credit.min(cost))
    }

    fn knows(&self, technique: &str) -> bool {
        self.state.techniques.iter().any(|known| known == technique)
    }

    fn score(&self, attribute: Attribute) -> Option<i32> {
        Some(self.state.scores[attribute as usize].as_ref()?.value())
    }

    /// Skill points for the level just reached.
    fn earn(&mut self) {
        let psychic = self.is(ClassChoice::is_psychic);
        self.points.general += if psychic { 2 } else { 3 };
        self.points.psychic += u32::from(psychic);
        self.points.expert += u32::from(self.is(ClassChoice::is_expert));
        for taken in &self.state.foci {
            if let Some(skill) = &taken.skill {
                *self.points.training.entry(skill.clone()).or_default() += per_level(taken);
            }
        }
        self.points.training.retain(|_, points| *points > 0);
    }
}

fn per_level(taken: &Taken<'_>) -> u32 {
    let of = |effect: &Effect| match effect {
        Effect::PsychicPointsPerLevel(points) => *points,
        _ => 0,
    };
    taken.effects().map(of).sum()
}

/// What's still to be chosen, for [`Run::choose`].
const TECHNIQUE: fn(&Said) -> Said = |label| SlotKind::Technique.wanted(label);
const DISCIPLINE: fn(&Said) -> Said = |label| SlotKind::Discipline.wanted(label);

fn which(label: &Said) -> Said {
    say!("{label}: choose which one", label)
}

fn another(label: &Said) -> Said {
    say!("{label}: choose another skill", label)
}

struct Run<'a> {
    content: &'a Content,
    now: Progress<'a>,
    notes: Notes<AdvanceStep>,
    /// Foci this event has room for.
    foci: usize,
    /// Points that were spent without being there.
    short: u32,
    /// Of the gain that's being looked at.
    picks: BTreeMap<String, String>,
    slots: Vec<Pick>,
    techniques: Vec<String>,
}

pub(super) fn run<'a>(before: &Progress<'a>, event: &Event, content: &'a Content) -> Outcome<'a> {
    let mut run = Run {
        content,
        now: before.clone(),
        notes: Notes::default(),
        foci: 0,
        short: 0,
        picks: BTreeMap::new(),
        slots: Vec::new(),
        techniques: Vec::new(),
    };
    let none = BTreeMap::new();
    let (gains, accepted) = match event {
        Event::LevelUp {
            dice,
            gains,
            accepted,
        } => {
            run.level_up(dice);
            (&gains[..], accepted)
        }
        Event::Training { gains, accepted } => {
            if gains.is_empty() {
                (run.notes).missing(AdvanceStep::Points, say!("Choose what to learn"));
            }
            (&gains[..], accepted)
        }
        Event::Harm { .. } | Event::Undo => (&[][..], &none),
    };
    let wanted = gains
        .iter()
        .filter(|gain| matches!(gain.what, What::Focus(_)));
    let mut steps = Vec::new();
    if matches!(event, Event::LevelUp { .. }) {
        steps.push(AdvanceStep::HitPoints);
    }
    if run.foci > 0 || wanted.count() > 0 {
        steps.push(AdvanceStep::Focus);
    }
    let mut lines: Vec<Said> = Vec::new();
    if let Event::Harm {
        attribute,
        points,
        what,
    } = event
    {
        steps.push(AdvanceStep::Harm);
        lines.extend(run.harm(*attribute, *points, what.trim()));
    } else {
        steps.push(AdvanceStep::Points);
    }

    let reports: Vec<GainReport> = gains.iter().map(|gain| run.gain(gain)).collect();
    if run.foci > 0 {
        run.notes
            .missing(AdvanceStep::Focus, say!("Choose a focus"));
    }
    if run.short > 0 {
        let text = say_n!(
            run.short,
            "{n} skill point too many is spent",
            "{n} skill points too many are spent"
        );
        let key = format!("points/{}", run.short);
        run.notes.broken(AdvanceStep::Points, key, text);
    }

    if let Event::LevelUp { dice, .. } = event {
        let dice = list(dice.iter().flatten(), Joint::And);

        if let Some(total) = Sheet::new(&run.now.state, content).hit_points {
            lines.push(say_n!(
                total.value(),
                "Rolled {dice}: {n} hit point",
                "Rolled {dice}: {n} hit points",
                dice
            ));
        }
    }
    lines.extend(reports.iter().map(|report| report.text.clone()));
    Outcome {
        steps: run.notes.reports(&steps, accepted),
        now: run.now,
        gains: reports,
        lines,
    }
}

/// A skill, discipline or focus with its level, such as "Shoot-2".
fn at_level(name: &str, level: u8) -> Said {
    say!("{name}-{level}", name = book(name), level)
}

/// What was gained for so many points.
fn paid(gain: impl IntoArg, cost: u32) -> Said {
    say_n!(
        cost,
        "{gain} for {n} point",
        "{gain} for {n} points",
        gain = gain
    )
}

impl<'a> Run<'a> {
    fn level_up(&mut self, dice: &[Option<u8>]) {
        const STEP: AdvanceStep = AdvanceStep::HitPoints;
        let Some(level) = self.now.state.level.checked_add(1) else {
            self.notes
                .missing(STEP, say!("Dataslab has no higher level"));
            return;
        };
        self.now.state.level = level;
        self.now.earn();
        self.foci = FOCUS_LEVELS.contains(&level).into();
        if level > LAST_LEVEL {
            self.notes.broken(
                STEP,
                format!("level/{level}"),
                say!(
                    "Levels beyond {last_level} are at the GM's discretion",
                    last_level = LAST_LEVEL
                ),
            );
        }

        let rolled: Vec<u8> = dice.iter().flatten().copied().collect();
        if !rolled.is_empty() {
            self.notes.start(STEP);
        }
        let wanted = usize::from(level);
        match wanted.checked_sub(rolled.len()) {
            Some(0) => {}

            Some(open) => (self.notes).missing(
                STEP,
                say_n!(
                    open,
                    "{n} hit die left to roll",
                    "{n} hit dice left to roll"
                ),
            ),
            None => self.notes.missing(
                STEP,
                say!(
                    "There are {dice} hit dice instead of {wanted}",
                    dice = rolled.len(),
                    wanted
                ),
            ),
        }
        // From before this event, as the hit points are rolled first.
        let constitution = self.now.state.modifier(Attribute::Constitution);
        match HitPointRoll::new(&rolled, constitution.unwrap_or(0)) {
            Err(Error::HitDie(die)) => {
                (self.notes).missing(STEP, say!("A hit die shows 1 to 6, not {die}", die));
            }
            Err(error) => (self.notes).missing(STEP, Said::untranslated(error.to_string())),
            Ok(roll) if rolled.len() == wanted && constitution.is_some() => {
                self.now.state.rolls.push(roll);
            }
            Ok(_) => {}
        }
    }

    /// Returns what came of it, unless it makes no sense.
    fn harm(&mut self, attribute: Attribute, points: i32, what: &str) -> Option<Said> {
        const STEP: AdvanceStep = AdvanceStep::Harm;
        self.notes.start(STEP);
        let Some(score) = self.now.score(attribute) else {
            let text = say!("{attribute} isn't known yet", attribute);
            self.notes.missing(STEP, text);
            return None;
        };
        let lost = self.now.state.lost[attribute as usize];
        let after = score.saturating_sub(points);
        let problem = if points == 0 {
            say!("0 points change nothing")
        } else if after < 3 {
            say!("With {attribute} below 3, nobody can go on", attribute)
        } else if points < 0 && lost.saturating_add(points) < 0 {
            say!(
                "Only {lost} points of {attribute} are lost",
                lost,
                attribute
            )
        } else if after > 18 {
            say!("{attribute} can't rise above 18", attribute)
        } else {
            self.now.state.lose(attribute, points);
            return Some(match what {
                "" => say!("{attribute} {after}", attribute, after),
                _ => say!("{attribute} {after}: {what}", attribute, after, what),
            });
        };
        self.notes.missing(STEP, problem);
        None
    }

    fn gain(&mut self, gain: &Gain) -> GainReport {
        self.picks = gain.picks.clone();
        self.slots = Vec::new();
        self.techniques = Vec::new();
        let mut text = match &gain.what {
            What::Skill(name) => self.skill(name),
            What::Technique(name) => self.technique(name),
            What::Attribute(attribute) => self.attribute(*attribute),
            What::Focus(choice) => self.focus(choice),
        };
        if !self.techniques.is_empty() {
            let techniques = list(self.techniques.drain(..).map(book), Joint::And);
            text = say!("{gain}, with {techniques}", gain = text, techniques);
        }
        GainReport {
            text,
            slots: std::mem::take(&mut self.slots),
        }
    }

    /// A choice that comes with a gain. With one option it's made already, and without any there's none.
    fn choose(
        &mut self,
        step: AdvanceStep,
        key: String,
        label: Said,
        wanted: fn(&Said) -> Said,
        options: Vec<String>,
    ) -> Option<String> {
        if options.len() < 2 {
            return options.into_iter().next();
        }
        let made = self.picks.get(&key).filter(|made| !made.is_empty());
        let chosen = made.filter(|made| options.contains(made)).cloned();
        match (made, &chosen) {
            (_, Some(_)) => {}
            (Some(made), None) => {
                let text = say!(
                    "{label}: {made} can't be chosen here",
                    label,
                    made = book(made)
                );
                self.notes.missing(step, text);
            }
            (None, None) => self.notes.missing(step, wanted(&label)),
        }
        self.slots.push(Pick {
            key,
            label,
            options,
            chosen: chosen.clone(),
        });
        chosen
    }

    fn check_discipline(&mut self, step: AdvanceStep, own: Discipline) {
        if let Some(why) = self.now.closed(own) {
            self.notes.broken(step, format!("discipline/{own}"), why);
        }
    }

    fn skill(&mut self, name: &str) -> Said {
        const STEP: AdvanceStep = AdvanceStep::Points;
        self.notes.start(STEP);
        let Some(purpose) = purpose(name, self.content) else {
            let text = say!("There's no skill called {name}", name = book(name));
            self.notes.missing(STEP, text);
            return Said::of(book(name));
        };
        let next = self.now.next(name);
        if next > HIGHEST_SKILL {
            let text = say!(
                "{name} is at level {highest_skill} already",
                name = book(name),
                highest_skill = HIGHEST_SKILL
            );
            self.notes.missing(STEP, text);
            return Said::of(book(name));
        }
        if let Purpose::Psychic(own) = purpose {
            self.check_discipline(STEP, own);
        }
        let minimum = MINIMUM[usize::from(next)];
        if self.now.state.level < minimum {
            self.notes.broken(
                STEP,
                format!("skill-level/{name}/{next}"),
                say!(
                    "{name}-{next} needs character level {minimum}",
                    name = book(name),
                    next,
                    minimum
                ),
            );
        }
        let (cost, credit) = self.now.cost(name);
        self.use_credit(name, credit);
        self.short += self.now.points.pay(cost - credit, purpose);
        self.raise(STEP, name, next);
        let text = paid(at_level(name, next), cost);
        match credit {
            0 => text,
            _ => say!("{gain}, {credit} of them from a focus", gain = text, credit),
        }
    }

    fn use_credit(&mut self, skill: &str, used: u32) {
        if let Some(credit) = self.now.points.credit.get_mut(skill) {
            *credit -= used;
            if *credit == 0 {
                self.now.points.credit.remove(skill);
            }
        }
    }

    /// Raises a skill. A discipline brings its core technique at level 0, and a free one with each level after.
    fn raise(&mut self, step: AdvanceStep, name: &str, level: u8) {
        self.now.state.skills.insert(name.to_owned(), level);
        if level == HIGHEST_SKILL {
            // There's nothing left to spend it on.
            self.now.points.credit.remove(name);
        }
        let Some(own) = discipline(name) else { return };
        let of_level = |wanted: &dyn Fn(u8) -> bool| -> Vec<String> {
            (self.content.techniques.iter())
                .filter(|t| t.discipline == own && wanted(t.level) && !self.now.knows(&t.name))
                .map(|t| t.name.clone())
                .collect()
        };
        if level == 0 {
            for core in of_level(&|level| level == 0) {
                self.know(core);
            }
            return;
        }
        let options = of_level(&|of| (1..=level).contains(&of));
        let key = format!("technique/{name}/{level}");
        let label = at_level(name, level);
        if let Some(free) = self.choose(step, key, label, TECHNIQUE, options) {
            self.techniques.push(free.clone());
            self.know(free);
        }
    }

    fn know(&mut self, technique: String) {
        self.now.state.techniques.push(technique);
        self.now.state.techniques.sort();
    }

    fn technique(&mut self, name: &str) -> Said {
        const STEP: AdvanceStep = AdvanceStep::Points;
        self.notes.start(STEP);
        let found = self.content.techniques.iter().find(|t| t.name == name);
        let problem = match found {
            None => Some(say!(
                "There's no technique called {name}",
                name = book(name)
            )),
            Some(_) if self.now.knows(name) => {
                Some(say!("{name} is known already", name = book(name)))
            }
            Some(t) if t.level == 0 => Some(say!(
                "{name} comes with {discipline} itself",
                name = book(name),
                discipline = t.discipline
            )),
            Some(_) => None,
        };
        let (Some(technique), None) = (found, &problem) else {
            self.notes.missing(STEP, problem.unwrap_or_default());
            return Said::of(book(name));
        };
        let (own, level) = (technique.discipline, technique.level);
        self.check_discipline(STEP, own);
        if (self.now.state.skills.get(&own.to_string())).is_none_or(|known| *known < level) {
            self.notes.broken(
                STEP,
                format!("technique-level/{name}"),
                say!(
                    "{name} needs {own}-{level}",
                    name = book(name),
                    own = book(own),
                    level
                ),
            );
        }
        let cost = u32::from(level);
        self.short += self.now.points.pay(cost, Purpose::Psychic(own));
        self.know(name.to_owned());
        paid(book(name), cost)
    }

    fn attribute(&mut self, attribute: Attribute) -> Said {
        const STEP: AdvanceStep = AdvanceStep::Points;
        self.notes.start(STEP);
        let score = match self.now.score(attribute) {
            Some(score) if score < 18 => score + 1,
            Some(score) => {
                let text = say!("{attribute} is {score} already", attribute, score);
                self.notes.missing(STEP, text);
                return Said::of(attribute);
            }
            None => {
                let text = say!("{attribute} isn't known yet", attribute);
                self.notes.missing(STEP, text);
                return Said::of(attribute);
            }
        };
        let number = self.now.boosts.saturating_add(1);
        self.now.boosts = number;
        match MINIMUM.get(usize::from(number) - 1) {
            None => self.notes.broken(
                STEP,
                format!("boosts/{number}"),
                say!(
                    "Attributes can be raised {most_boosts} times at most",
                    most_boosts = MOST_BOOSTS
                ),
            ),
            Some(minimum) if self.now.state.level < *minimum => self.notes.broken(
                STEP,
                format!("boost-level/{number}"),
                say!(
                    "Raising attributes for time {number} needs character level {minimum}",
                    number,
                    minimum
                ),
            ),
            Some(_) => {}
        }
        let cost = u32::from(number);
        self.short += self.now.points.pay(cost, Purpose::Attribute);
        let total = &mut self.now.state.scores[attribute as usize];
        *total = (total.take()).map(|total: Total| total.plus(Source::Own(k("skill points")), 1));
        paid(say!("{attribute} {score}", attribute, score), cost)
    }

    fn focus(&mut self, choice: &FocusChoice) -> Said {
        const STEP: AdvanceStep = AdvanceStep::Focus;
        self.notes.start(STEP);
        let name = &choice.name;
        match self.foci.checked_sub(1) {
            Some(left) => self.foci = left,
            None => self.notes.broken(
                STEP,
                format!("extra-focus/{name}"),
                say!(
                    "There's no focus to gain here for {name}",
                    name = book(name)
                ),
            ),
        }
        let content = self.content;
        let Some(focus) = content.foci.iter().find(|focus| focus.name == *name) else {
            let text = say!("There's no focus called {name}", name = book(name));
            self.notes.missing(STEP, text);
            return Said::of(book(name));
        };
        let had: Vec<usize> = (self.now.state.foci.iter().enumerate())
            .filter(|(_, taken)| taken.focus.name == *name)
            .map(|(at, _)| at)
            .collect();
        let at = if had.is_empty() || (focus.repeatable && choice.again) {
            self.check_audience(focus);
            self.now.state.foci.push(Taken {
                focus,
                level: 1,
                skill: None,
            });
            self.now.state.foci.len() - 1
        } else {
            let Some(at) = self.which(focus, &had) else {
                return Said::of(book(name));
            };
            self.now.state.foci[at].level += 1;
            at
        };
        let level = self.now.state.foci[at].level;
        let mut text = say!("{name} {level}", name = book(name), level);
        for effect in &focus.levels[level - 1].effects {
            match effect {
                Effect::BonusSkill(pick) => {
                    if let Some(rise) = self.bonus_skill(at, pick) {
                        text = say!("{gain}: {rise}", gain = text, rise);
                    }
                }
                Effect::LoneTechniques(number) => {
                    for number in 1..=*number {
                        self.wild_talent(name, number);
                    }
                }
                // Also for the levels gained before. This one's weren't earned with it yet.
                Effect::PsychicPointsPerLevel(number) => {
                    if let Some(skill) = self.now.state.foci[at].skill.clone() {
                        let levels = u32::from(self.now.state.level) - 1;
                        *self.now.points.training.entry(skill).or_default() += number * levels;
                    }
                }
                // The sheet works these out.
                Effect::HitPointsPerLevel(_)
                | Effect::MaximumEffort(_)
                | Effect::FixedEffort(_)
                | Effect::SkillDamage(_)
                | Effect::InnateArmorClass { .. } => {}
            }
        }
        text
    }

    /// Which one of those taken before gains a level. Only a repeatable focus can have several.
    fn which(&mut self, focus: &Focus, had: &[usize]) -> Option<usize> {
        const STEP: AdvanceStep = AdvanceStep::Focus;
        let foci = &self.now.state.foci;
        let open: Vec<usize> = (had.iter().copied())
            .filter(|at| foci[*at].level < focus.levels.len())
            .collect();
        let (name, next) = (&focus.name, focus.levels.len() + 1);
        if open.is_empty() {
            self.notes.missing(
                STEP,
                say!("{name} has no level {next}", name = book(name), next),
            );
            return None;
        }
        let skill = |at: &usize| foci[*at].skill.clone().unwrap_or_default();
        let options: Vec<String> = open.iter().map(skill).collect();
        let chosen = self.choose(STEP, "which".into(), Said::of(book(name)), which, options)?;
        let foci = &self.now.state.foci;
        (open.into_iter()).find(|at| foci[*at].skill.clone().unwrap_or_default() == chosen)
    }

    fn check_audience(&mut self, focus: &Focus) {
        if let Some(why) = audience(focus, &self.now) {
            let key = format!("audience/{}", focus.name);
            self.notes.broken(AdvanceStep::Focus, key, why);
        }
    }

    /// Three points for a skill, whatever the character's level. What they don't pay for yet stays with the skill.
    fn bonus_skill(&mut self, at: usize, pick: &SkillPick) -> Option<Said> {
        const STEP: AdvanceStep = AdvanceStep::Focus;
        let name = self.now.state.foci[at].focus.name.clone();
        let options = match (pick, self.now.state.own) {
            (SkillPick::AnyPsychic, Some(own)) if self.now.is_partial_psychic() => {
                vec![own.to_string()]
            }
            _ => skills_for(self.content, pick),
        };
        let wanted = match pick {
            SkillPick::AnyPsychic => DISCIPLINE,
            _ => |label: &Said| SlotKind::Skill.wanted(label),
        };
        let chosen = self.choose(STEP, "skill".into(), Said::of(book(&name)), wanted, options)?;
        let again = |taken: &Taken<'_>| {
            taken.focus.name == name && taken.skill.as_deref() == Some(chosen.as_str())
        };
        if self.now.state.foci.iter().any(again) {
            self.notes.broken(
                STEP,
                format!("twice/{name}/{chosen}"),
                say!(
                    "{name} in {chosen} is taken twice",
                    name = book(&name),
                    chosen = book(&chosen)
                ),
            );
        }
        self.now.state.foci[at].skill = Some(chosen.clone());

        let skill = if self.now.next(&chosen) > HIGHEST_SKILL {
            let label = say!(
                "{name}, instead of {chosen}",
                name = book(&name),
                chosen = book(&chosen)
            );
            let disciplines = (Discipline::ALL.iter())
                .filter(|own| self.now.closed(**own).is_none())
                .map(ToString::to_string);
            let options = (skills_for(self.content, &SkillPick::Any).into_iter())
                .chain(disciplines)
                .filter(|skill| self.now.next(skill) <= HIGHEST_SKILL)
                .collect();
            self.choose(STEP, "instead".into(), label, another, options)?
        } else {
            chosen
        };
        *self.now.points.credit.entry(skill.clone()).or_default() += BONUS_SKILL;
        loop {
            let (next, (cost, credit)) = (self.now.next(&skill), self.now.cost(&skill));
            if next > HIGHEST_SKILL || credit < cost {
                break;
            }
            self.use_credit(&skill, cost);
            self.raise(STEP, &skill, next);
        }
        let level = self.now.state.skills.get(&skill)?;
        Some(at_level(&skill, *level))
    }

    fn wild_talent(&mut self, focus: &str, number: u32) {
        const STEP: AdvanceStep = AdvanceStep::Focus;
        let (key, label) = match number {
            1 => (String::new(), Said::of(book(focus))),
            _ => (
                format!("/{number}"),
                say!("{focus}, {number}", focus, number),
            ),
        };
        let all = skills_for(self.content, &SkillPick::AnyPsychic);
        let chosen = self.choose(
            STEP,
            format!("discipline{key}"),
            label.clone(),
            DISCIPLINE,
            all,
        );
        let Some(own) = chosen.and_then(|name| discipline(&name)) else {
            return;
        };
        let state = &self.now.state;
        let options = wild_techniques(self.content, own, state.wild, &state.techniques);
        self.now.state.wild = state.wild.or(Some(own));
        let key = format!("ability{key}/{own}");
        let label = say!("{label}, {own}", label, own = book(own));
        if let Some(ability) = self.choose(STEP, key, label, TECHNIQUE, options) {
            self.techniques.push(ability.clone());
            self.know(ability);
        }
    }
}

fn audience(focus: &Focus, now: &Progress<'_>) -> Option<Said> {
    let psychic = now.is(ClassChoice::is_psychic);
    match focus.audience {
        Audience::Psychics if !psychic => Some(say!(
            "{name} is only for psychics",
            name = book(&focus.name)
        )),
        Audience::NotPsychics if psychic => {
            Some(say!("{name} isn't for psychics", name = book(&focus.name)))
        }
        _ => None,
    }
}

pub(super) fn foci(before: &Progress<'_>, content: &Content) -> Vec<Offer> {
    let mut offers = Vec::new();
    for focus in &content.foci {
        let name = &focus.name;
        let mut offer = |again: bool, label: Said| {
            offers.push(Offer {
                what: What::Focus(FocusChoice {
                    name: name.clone(),
                    again,
                }),
                label,
                cost: 0,
                problem: audience(focus, before),
            });
        };
        let had = || (before.state.foci.iter()).filter(|taken| taken.focus.name == *name);
        if had().next().is_none() {
            offer(false, say!("{name} 1", name = book(name)));
            continue;
        }
        if let Some(taken) = had().find(|taken| taken.level < focus.levels.len()) {
            offer(
                false,
                say!("{name} {level}", name = book(name), level = taken.level + 1),
            );
        }
        if focus.repeatable {
            offer(true, say!("{name} 1, for another skill", name = book(name)));
        }
    }
    offers
}

pub(super) fn offers(now: &Progress<'_>, content: &Content) -> Vec<Offer> {
    let offer = |what, label, cost: u32, minimum: u8, purpose| {
        let short = now.points.clone().pay(cost, purpose);
        let problem = if now.state.level < minimum {
            Some(say!("from character level {minimum}", minimum))
        } else if short > 0 {
            Some(say_n!(short, "{n} point missing", "{n} points missing"))
        } else {
            None
        };
        Offer {
            what,
            label,
            cost,
            problem,
        }
    };
    let mut offers = Vec::new();
    let disciplines = || {
        let open = Discipline::ALL.into_iter();
        open.filter(|own| now.closed(*own).is_none())
    };
    let skills = (content.skills.iter().map(|skill| skill.name.clone()))
        .chain(disciplines().map(|own| own.to_string()));
    for name in skills {
        let next = now.next(&name);
        if let Some(minimum) = MINIMUM.get(usize::from(next))
            && let Some(purpose) = purpose(&name, content)
        {
            let (cost, credit) = now.cost(&name);
            let label = at_level(&name, next);
            offers.push(offer(
                What::Skill(name),
                label,
                cost - credit,
                *minimum,
                purpose,
            ));
        }
    }
    for own in disciplines() {
        let Some(level) = now.state.skills.get(&own.to_string()) else {
            continue;
        };
        for technique in &content.techniques {
            if technique.discipline == own
                && (1..=*level).contains(&technique.level)
                && !now.knows(&technique.name)
            {
                offers.push(offer(
                    What::Technique(technique.name.clone()),
                    Said::of(book(&technique.name)),
                    technique.level.into(),
                    1,
                    Purpose::Psychic(own),
                ));
            }
        }
    }
    if let Some(minimum) = MINIMUM.get(usize::from(now.boosts)) {
        for attribute in Attribute::ALL {
            if let Some(score) = now.score(attribute).filter(|score| *score < 18) {
                offers.push(offer(
                    What::Attribute(attribute),
                    say!("{attribute} {score}", attribute, score = score + 1),
                    u32::from(now.boosts) + 1,
                    *minimum,
                    Purpose::Attribute,
                ));
            }
        }
    }
    offers
}
