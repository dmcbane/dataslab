use std::collections::BTreeMap;

use serde::Serialize;

use super::Creation;
use super::review::{Notes, Step};
use crate::Discipline;
use crate::content::{Content, SkillKind, SkillPick};

/// Something to choose. Those with a single option are already chosen and aren't listed as open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Slot {
    /// Where the choice goes in [`Creation::picks`].
    pub key: String,
    pub step: Step,
    pub kind: SlotKind,
    /// What it's from, such as a focus.
    pub label: String,
    pub options: Vec<String>,
    /// How many to choose. The same one may be chosen again.
    pub count: usize,
    /// Only what's allowed of what was chosen.
    pub chosen: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SlotKind {
    Attribute,
    Skill,
    Discipline,
    Technique,
}

impl SlotKind {
    fn one(self) -> &'static str {
        match self {
            Self::Attribute => "an attribute",
            Self::Skill => "a skill",
            Self::Discipline => "a discipline",
            Self::Technique => "a technique",
        }
    }
}

/// Goes through the choices in the book's order and keeps the skills gained so far.
pub(super) struct Picks<'a> {
    creation: &'a Creation,
    content: &'a Content,
    pub slots: Vec<Slot>,
    /// Levels by skill or discipline.
    pub skills: BTreeMap<String, u8>,
}

impl<'a> Picks<'a> {
    pub fn new(creation: &'a Creation, content: &'a Content) -> Self {
        Self {
            creation,
            content,
            slots: Vec::new(),
            skills: BTreeMap::new(),
        }
    }

    /// Offers a choice and returns what was chosen of it.
    #[allow(clippy::too_many_arguments)]
    pub fn choose(
        &mut self,
        step: Step,
        kind: SlotKind,
        key: String,
        label: &str,
        options: Vec<String>,
        count: usize,
        notes: &mut Notes,
    ) -> Vec<String> {
        let chosen: Vec<String> = if options.len() == 1 {
            vec![options[0].clone(); count]
        } else {
            let made = self.creation.picks.get(&key).map_or(&[][..], Vec::as_slice);
            let (allowed, other): (Vec<_>, Vec<_>) =
                (made.iter().take(count).cloned()).partition(|pick| options.contains(pick));
            for pick in &other {
                if self.skills.get(pick) == Some(&1) {
                    notes.missing(
                        step,
                        format!("{pick} is already at level 1: choose another skill"),
                    );
                } else {
                    notes.missing(step, format!("{label}: {pick} can't be chosen here"));
                }
            }
            let open = count - allowed.len() - other.len();
            if open > 0 {
                notes.missing(
                    step,
                    match open {
                        1 => format!("{label}: choose {}", kind.one()),
                        _ => format!("{label}: choose {open} more"),
                    },
                );
            }
            allowed
        };
        if options.len() != 1 {
            self.slots.push(Slot {
                key,
                step,
                kind,
                label: label.to_owned(),
                options,
                count,
                chosen: chosen.clone(),
            });
        }
        chosen
    }

    pub fn skills_for(&self, pick: &SkillPick) -> Vec<String> {
        skills_for(self.content, pick)
    }

    /// Non-psychic skills that can still rise.
    pub fn below_level_1(&self) -> Vec<String> {
        let mut skills = self.skills_for(&SkillPick::Any);
        skills.retain(|name| self.skills.get(name) != Some(&1));
        skills
    }

    /// Gains a skill: at level 0 first, then 1. The third time it's another skill instead.
    pub fn gain(
        &mut self,
        step: Step,
        key: String,
        label: &str,
        options: Vec<String>,
        notes: &mut Notes,
    ) -> Option<String> {
        let kind = match options.iter().all(|name| discipline(name).is_some()) {
            true => SlotKind::Discipline,
            false => SlotKind::Skill,
        };
        let gained = self
            .choose(step, kind, key.clone(), label, options, 1, notes)
            .pop()?;
        match self.skills.get(&gained) {
            None => {
                self.skills.insert(gained.clone(), 0);
            }
            Some(0) => {
                self.skills.insert(gained.clone(), 1);
            }
            Some(_) => {
                let key = format!("{key}/instead");
                let made = self.creation.picks.get(&key);
                let options = self.below_level_1();
                if made.is_none_or(Vec::is_empty) {
                    notes.missing(
                        step,
                        format!("{gained} is already at level 1: choose another skill instead"),
                    );
                    self.slots.push(Slot {
                        key,
                        step,
                        kind: SlotKind::Skill,
                        label: format!("{label}, instead of {gained}"),
                        options,
                        count: 1,
                        chosen: Vec::new(),
                    });
                } else {
                    let label = format!("{label}, instead of {gained}");
                    let other = self.choose(step, SlotKind::Skill, key, &label, options, 1, notes);
                    for name in other {
                        let level = self.skills.get(&name).map_or(0, |level| level + 1);
                        self.skills.insert(name, level);
                    }
                }
            }
        }
        Some(gained)
    }

    /// The level of each discipline.
    pub fn disciplines(&self) -> Vec<(Discipline, u8)> {
        (self.skills.iter())
            .filter_map(|(name, level)| Some((discipline(name)?, *level)))
            .collect()
    }
}

pub(crate) fn discipline(name: &str) -> Option<Discipline> {
    Discipline::ALL.into_iter().find(|d| d.to_string() == name)
}

/// The skills to choose from. Only [`SkillPick::AnyPsychic`] has psychic ones.
pub(crate) fn skills_for(content: &Content, pick: &SkillPick) -> Vec<String> {
    let of = |wanted: fn(SkillKind) -> bool| {
        (content.skills.iter())
            .filter(|skill| wanted(skill.kind))
            .map(|skill| skill.name.clone())
            .collect()
    };
    match pick {
        SkillPick::Skill(name) => vec![name.clone()],
        SkillPick::OneOf(names) => names.clone(),
        SkillPick::Any => of(|_| true),
        SkillPick::AnyCombat => of(|kind| kind == SkillKind::Combat),
        SkillPick::AnyNonCombat => of(|kind| kind == SkillKind::General),
        SkillPick::AnyPsychic => Discipline::ALL.iter().map(ToString::to_string).collect(),
    }
}
