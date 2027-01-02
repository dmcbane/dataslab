//! What happens to a character after it's made: levels, and training between them.
//!
//! A [`Character`] is its [`Start`] and a ledger of [`Event`]s. Everything else is worked out from them, by the
//! same code for the past, in [`career`], and for an event that isn't recorded yet, in [`preview`].

mod run;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::creation::{Creation, FocusChoice, Note, Sheet, Status, StepReport, review};
use crate::play::{Played, belongings};
use crate::said::Said;
use crate::snapshot::{Snapshot, inspect};
use crate::{Attribute, say};

use run::Outcome;
pub(crate) use run::Progress;
pub(crate) use run::{HIGHEST_SKILL, LAST_LEVEL, MINIMUM, MOST_BOOSTS};

/// A character as it's stored. Events are only ever added.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Character {
    pub start: Start,
    pub events: Vec<Event>,
    /// What happened at the table. It's undone by itself, whatever levels come between.
    pub play: Vec<Played>,
}

/// What a ledger begins with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Start {
    /// Made by the steps of the book.
    Creation(Creation),
    /// Taken over from a sheet.
    Snapshot(Snapshot),
}

impl Default for Start {
    fn default() -> Self {
        Self::Creation(Creation::default())
    }
}

impl From<Creation> for Start {
    fn from(creation: Creation) -> Self {
        Self::Creation(creation)
    }
}

impl From<Snapshot> for Start {
    fn from(snapshot: Snapshot) -> Self {
        Self::Snapshot(snapshot)
    }
}

impl Start {
    /// Whether they're the same but for what no rule depends on, such as the name.
    pub fn has_same_choices(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Creation(one), Self::Creation(other)) => one.has_same_choices(other),
            (Self::Snapshot(one), Self::Snapshot(other)) => one.has_same_choices(other),
            _ => false,
        }
    }

    /// Whether they begin with the same belongings and credits.
    pub fn has_same_gear(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Creation(one), Self::Creation(other)) => one.equipment == other.equipment,
            (Self::Snapshot(one), Self::Snapshot(other)) => one.has_same_gear(other),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    LevelUp {
        /// As many as the new level.
        dice: Vec<Option<u8>>,
        gains: Vec<Gain>,
        /// Broken rules the GM allows, by the key of the note, with the reason.
        accepted: BTreeMap<String, String>,
    },
    /// Spends saved points between levels.
    Training {
        gains: Vec<Gain>,
        accepted: BTreeMap<String, String>,
    },
    /// Loses points of an attribute, or regains them if they're negative. It's in here and not in the play, as
    /// the hit points of later levels depend on when it happened.
    Harm {
        attribute: Attribute,
        points: i32,
        /// What did it. It can be empty.
        what: String,
    },
    /// Cancels the last event that still counts.
    Undo,
}

/// Something gained. They count in their order, as a focus can lift a skill that was bought just before.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Gain {
    pub what: What,
    /// What was chosen for each [`Pick`], by its key.
    pub picks: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// The next level of a skill or discipline.
    Skill(String),
    Technique(String),
    /// One more.
    Attribute(Attribute),
    /// The next level of a focus, or a new one.
    Focus(FocusChoice),
}

impl Default for What {
    fn default() -> Self {
        Self::Skill(String::new())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AdvanceStep {
    HitPoints,
    Focus,
    /// Skills, techniques and attributes.
    Points,
    /// Attribute points lost or regained.
    Harm,
}

/// Skill points that aren't spent yet, by what they can be spent on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(default, deny_unknown_fields)]
pub struct Points {
    pub general: u32,
    /// For skills that are neither combat nor psychic.
    pub expert: u32,
    /// For psychic skills and techniques.
    pub psychic: u32,
    /// For the skill and techniques of a discipline, from a focus.
    pub training: BTreeMap<String, u32>,
    /// What's left of a focus's bonus skill, for that skill only.
    pub credit: BTreeMap<String, u32>,
}

/// Something to choose that comes with a [`Gain`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Pick {
    pub key: String,
    pub label: Said,
    pub options: Vec<String>,
    pub chosen: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct GainReport {
    /// What came of it and what it cost.
    pub text: Said,
    pub slots: Vec<Pick>,
}

/// Something that could be gained next.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Offer {
    pub what: What,
    /// Such as "Shoot-2".
    pub label: Said,
    pub cost: u32,
    /// Which rule it would break.
    pub problem: Option<Said>,
}

/// An event that isn't recorded yet, and what would come of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Preview {
    pub level: u8,
    pub steps: Vec<StepReport<AdvanceStep>>,
    /// One for each gain.
    pub gains: Vec<GainReport>,
    /// Foci to choose from, as if this event had none yet.
    pub foci: Vec<Offer>,
    /// What else there is to gain after all that.
    pub offers: Vec<Offer>,
    pub points: Points,
    pub sheet: Sheet,
    /// Nothing is missing, and the GM allows what breaks a rule.
    pub ready: bool,
}

/// An event in the history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Entry {
    /// Its place in [`Character::events`].
    pub at: usize,
    pub title: Said,
    pub lines: Vec<Said>,
    /// Broken rules, and what these rules can't make sense of.
    pub notes: Vec<Note>,
    pub undone: bool,
}

/// Everything about a character as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Career {
    pub level: u8,
    pub points: Points,
    pub sheet: Sheet,
    /// The first event first. What's undone is marked, and undoing itself isn't listed.
    pub history: Vec<Entry>,
    /// While there are events that count, the choices of the start can't change.
    pub locked: bool,
    /// Experience points the next level takes in all.
    pub next_level_at: u32,
}

impl Character {
    pub fn new(start: impl Into<Start>) -> Self {
        Self {
            start: start.into(),
            events: Vec::new(),
            play: Vec::new(),
        }
    }

    /// Whether any event counts that isn't undone.
    pub fn has_advanced(&self) -> bool {
        let count = |before: usize, event: &Event| match event {
            Event::Undo => before.saturating_sub(1),
            Event::LevelUp { .. } | Event::Training { .. } | Event::Harm { .. } => before + 1,
        };
        self.events.iter().fold(0, count) > 0
    }
}

/// Goes through the whole ledger. It never fails: what makes no sense is left out and noted in the history.
pub fn career(character: &Character, content: &Content) -> Career {
    let (past, history) = replay(character, content);
    let now = past.last().expect("the start is always there");
    Career {
        level: now.state.level,
        points: now.points.clone(),
        sheet: Sheet::new(&now.state, content),
        history,
        locked: past.len() > 1,
        next_level_at: experience(u32::from(now.state.level) + 1),
    }
}

/// What an event would do. Undoing shows the state before the last one.
pub fn preview(character: &Character, event: &Event, content: &Content) -> Preview {
    let (mut past, _) = replay(character, content);
    if matches!(event, Event::Undo) && past.len() > 1 {
        past.pop();
    }
    let before = past.last().expect("the start is always there");
    let Outcome {
        now, steps, gains, ..
    } = run::run(before, event, content);
    Preview {
        level: now.state.level,
        ready: steps.iter().all(|step| is_settled(step.status)),
        steps,
        gains,
        foci: run::foci(before, content),
        offers: run::offers(&now, content),
        sheet: Sheet::new(&now.state, content),
        points: now.points,
    }
}

/// Why an event can't be recorded. Nothing can be added to it later, so it has to be complete.
pub fn obstacles(character: &Character, event: &Event, content: &Content) -> Vec<Said> {
    if matches!(event, Event::Undo) {
        return match character.has_advanced() {
            true => Vec::new(),
            false => vec![say!("There's nothing to undo")],
        };
    }
    let mut found = unfinished(&character.start, content);
    found.extend(against(&preview(character, event, content).steps));
    found
}

/// What the start still needs before anything can happen.
pub(crate) fn unfinished(start: &Start, content: &Content) -> Vec<Said> {
    match start {
        Start::Creation(creation) => (against(&review(creation, content).steps).into_iter())
            .map(|problem| say!("Level 1 isn't finished. {problem}", problem))
            .collect(),
        Start::Snapshot(snapshot) => (against(&inspect(snapshot, content)).into_iter())
            .map(|problem| say!("The sheet isn't complete. {problem}", problem))
            .collect(),
    }
}

fn is_settled(status: Status) -> bool {
    matches!(status, Status::Done | Status::Optional | Status::Allowed)
}

fn against<S>(steps: &[StepReport<S>]) -> Vec<Said> {
    (steps.iter())
        .filter(|step| !is_settled(step.status))
        .flat_map(|step| &step.notes)
        .filter(|note| note.accepted.is_none())
        .map(|note| note.text.clone())
        .collect()
}

/// The states that can still be gone back to, the start first, and everything that happened.
pub(crate) fn replay<'a>(
    character: &Character,
    content: &'a Content,
) -> (Vec<Progress<'a>>, Vec<Entry>) {
    let mut start = Progress::new(&character.start, content);
    // No level changes what somebody has, so it may as well be there from the start.
    if let Some(now) = belongings(character) {
        start.state.items = now.things;
        start.state.credits = Some(now.credits);
    }
    let mut past = vec![start];
    let mut history: Vec<Entry> = Vec::new();
    // The entries of the states after the first.
    let mut counting: Vec<usize> = Vec::new();
    for (at, event) in character.events.iter().enumerate() {
        match event {
            Event::Undo => {
                if let Some(last) = counting.pop() {
                    history[last].undone = true;
                    past.pop();
                }
                continue;
            }
            Event::LevelUp { .. } | Event::Training { .. } | Event::Harm { .. } => {}
        }
        let before = past.last().expect("the start is never undone");
        let Outcome {
            now, steps, lines, ..
        } = run::run(before, event, content);
        counting.push(history.len());
        history.push(Entry {
            at,
            title: match event {
                Event::LevelUp { .. } => say!("Level {level}", level = now.state.level),
                Event::Harm {
                    attribute, points, ..
                } => match points.is_negative() {
                    true => say!(
                        "Regained {points} {attribute}",
                        points = points.unsigned_abs(),
                        attribute
                    ),
                    false => say!("Lost {points} {attribute}", points, attribute),
                },
                _ => say!("Training"),
            },
            lines,
            notes: steps.into_iter().flat_map(|step| step.notes).collect(),
            undone: false,
        });
        past.push(now);
    }
    (past, history)
}

/// The book's table, in all.
fn experience(level: u32) -> u32 {
    const TABLE: [u32; 10] = [0, 3, 6, 12, 18, 27, 39, 54, 72, 93];
    match (level as usize).checked_sub(1).and_then(|at| TABLE.get(at)) {
        Some(points) => *points,
        None => 93 + 24 * level.saturating_sub(10),
    }
}
