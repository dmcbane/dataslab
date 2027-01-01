//! The official form with fields. swncharactercreator.com fills in nearly the same one, and people type anything
//! into it.

use std::collections::BTreeMap;

use dataslab_core::advance::Points;
use dataslab_core::content::Content;
use dataslab_core::creation::ClassChoice;
use dataslab_core::play::Place;
use dataslab_core::snapshot::Belonging;
use dataslab_core::{Attribute, Discipline};

use crate::compare::Stat;
use crate::names;
use crate::{Error, Import, LeftOut, Reading};

/// Starts of the fields that only repeat what follows from something else.
const WORKED_OUT: [&str; 12] = [
    "AC ",
    "Ammo ",
    "Armor Mod ",
    "Hit Point Tracker",
    "Max Range ",
    "Ready Enc ",
    "Standard Range ",
    "Stowed Enc ",
    "Weapon Bonus ",
    "Weapon Mod ",
    "Weapon Shock ",
    "Weapon Total Bonus ",
];

/// Takes each field out once it's read, so what's left wasn't.
struct Form {
    fields: BTreeMap<String, String>,
    reading: Reading,
}

pub fn is_one(fields: &BTreeMap<String, String>) -> bool {
    fields.contains_key("Strength Score") && fields.contains_key("Name")
}

pub fn read(mut fields: BTreeMap<String, String>, content: &Content) -> Result<Import, Error> {
    fields.retain(|_, value| !value.is_empty());
    if fields.is_empty() {
        return Err(Error::Empty);
    }
    let mut form = Form {
        fields,
        reading: Reading::default(),
    };
    form.identity(content);
    form.numbers();
    form.skills(content);
    form.foci(content);
    form.techniques(content);
    form.belongings(content);
    Ok(form.done())
}

impl Form {
    fn take(&mut self, name: &str) -> Option<String> {
        self.fields.remove(name)
    }

    /// Takes a field whose value makes sense, and leaves out one that doesn't.
    fn parse<T>(&mut self, name: &str, parse: impl Fn(&str) -> Option<T>) -> Option<T> {
        let text = self.take(name)?;
        let value = parse(&text);
        if value.is_none() {
            self.leave(name, text);
        }
        value
    }

    fn leave(&mut self, name: &str, text: String) {
        self.reading.left_out.push(LeftOut::new(name, text));
    }

    fn identity(&mut self, content: &Content) {
        self.reading.snapshot.name = self.take("Name").unwrap_or_default();
        self.reading.snapshot.goal = self.take("Current Goals").unwrap_or_default();
        self.reading.snapshot.level = self.parse("Level", small).unwrap_or(0);
        self.reading.snapshot.background =
            (self.take("Background")).map(|text| names::background(content, &text));
        // The form has the parts of an Adventurer under details, where others may have written anything.
        let details = "Class Details";
        let own = self.fields.get("Class").and_then(|text| names::class(text));
        let class = own.or_else(|| names::class(self.fields.get(details)?));
        if class.is_some() {
            self.take(if own.is_some() { "Class" } else { details });
            if self.fields.get("Class").map(|text| names::plain(text)) == Some("adventurer".into())
            {
                self.take("Class");
            }
        }
        self.reading.snapshot.class = class;
    }

    fn numbers(&mut self) {
        for attribute in Attribute::ALL {
            self.reading.snapshot.scores[attribute as usize] =
                self.parse(&format!("{attribute} Score"), small);
            for name in ["Mod", "Modifier"] {
                self.claim(&format!("{attribute} {name}"), Stat::Modifier(attribute));
            }
        }
        for (name, stat) in [
            ("Physical Save", Stat::Physical),
            ("Evasion Save", Stat::Evasion),
            ("Mental Save", Stat::Mental),
            ("Base Attack Bonus", Stat::AttackBonus),
            ("Max Effort", Stat::Effort),
            ("Max System Strain", Stat::SystemStrain),
        ] {
            self.claim(name, stat);
        }
        // One for each armor, and one without any. Dataslab takes the best.
        let classes: Vec<i32> = (1..=3)
            .filter_map(|number| self.parse(&format!("AC {number}"), names::number))
            .collect();
        if let Some(best) = classes.into_iter().max() {
            self.reading.claim(Stat::ArmorClass, best);
        }
        self.reading.snapshot.hit_points = self.parse("Max Hit Points", |text| {
            names::number(text)?.try_into().ok()
        });
        self.reading.snapshot.credits = self.parse("Credits", names::credits);
        // Which points they are isn't on the sheet, and only a Warrior has but one kind.
        let class = self.reading.snapshot.class;
        self.reading.snapshot.unspent = self.parse("Unspent Skill Points", |text| {
            let general = names::number(text)?.try_into().ok()?;
            let is_clear = general == 0 || class == Some(ClassChoice::Warrior);
            is_clear.then(|| Points {
                general,
                ..Points::default()
            })
        });
    }

    fn claim(&mut self, name: &str, stat: Stat) {
        if let Some(value) = self.parse(name, names::number) {
            self.reading.claim(stat, value);
        }
    }

    fn skills(&mut self, content: &Content) {
        let skills = content.skills.iter().map(|skill| skill.name.clone());
        let disciplines = Discipline::ALL.iter().map(ToString::to_string);
        for name in skills.chain(disciplines) {
            if let Some(level) = self.parse(&format!("{name} Skill"), small) {
                self.reading.snapshot.skills.insert(name, level);
            }
        }
    }

    fn foci(&mut self, content: &Content) {
        for number in 1..=6 {
            let name = format!("Focus {number}");
            let level = self.parse(&format!("{name} Level"), small);
            let Some(mut focus) = self.parse(&name, |text| names::focus(content, text)) else {
                continue;
            };
            focus.level = level.unwrap_or(focus.level);
            self.reading.snapshot.foci.push(focus);
        }
    }

    /// One to a field, or all in one with their descriptions. Those mention other techniques, so only the start or
    /// the end of a line counts.
    fn techniques(&mut self, content: &Content) {
        for number in 1..=12 {
            let name = format!("Technique {number}");
            let Some(known) = self.parse(&name, |text| {
                let mut known = Vec::new();
                for line in text.lines() {
                    let head = line.split(':').next().unwrap_or(line);
                    let last = head.rsplit(" - ").next().unwrap_or(head);
                    known.extend(names::technique(content, last));
                }
                (!known.is_empty()).then_some(known)
            }) else {
                continue;
            };
            let techniques = &mut self.reading.snapshot.techniques;
            for technique in known {
                if !techniques.contains(&technique) {
                    techniques.push(technique);
                }
            }
        }
    }

    fn belongings(&mut self, content: &Content) {
        let mut items: Vec<Belonging> = Vec::new();
        for (name, most, place) in [
            ("Ready Item", 10, Some(Place::Readied)),
            ("Stowed Item", 18, Some(Place::Stowed)),
            ("Stored Gear", 6, Some(Place::Elsewhere)),
            ("Free Equipment", 5, None),
        ] {
            for number in 1..=most {
                if let Some(text) = self.take(&format!("{name} {number}")) {
                    items.push(Belonging {
                        place,
                        ..names::belonging(content, &text)
                    });
                }
            }
        }
        // These are usually among the things above as well.
        for (name, most) in [("Armor", 3), ("Weapon", 5)] {
            for number in 1..=most {
                let Some(text) = self.take(&format!("{name} {number}")) else {
                    continue;
                };
                if ["unarmored", "unarmed", "unarmedattack"].contains(&names::plain(&text).as_str())
                {
                    continue;
                }
                let item = names::belonging(content, &text);
                let same = |other: &Belonging| {
                    other.name == item.name
                        && (other.called.as_deref().map(names::plain))
                            == item.called.as_deref().map(names::plain)
                };
                // The Character Creator stows everything, also what these say is worn or wielded.
                match items.iter().position(same) {
                    Some(at) if items[at].place == Some(Place::Stowed) => items[at].place = None,
                    Some(_) => {}
                    None => items.push(item),
                }
            }
        }
        self.reading.snapshot.items = items;
    }

    fn done(mut self) -> Import {
        for (name, text) in std::mem::take(&mut self.fields) {
            match WORKED_OUT.iter().any(|start| name.starts_with(start)) {
                true => self.leave(&name, text),
                false => self.reading.note(&format!("{name}: {text}")),
            }
        }
        (self.reading.left_out).sort_by(|one, other| one.label.cmp(&other.label));
        self.reading.done()
    }
}

fn small(text: &str) -> Option<u8> {
    names::number(text)?.try_into().ok()
}
