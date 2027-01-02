//! The PDFs of SWN Freebooter. They have no fields, only text, which is read by its labels.

use dataslab_core::content::Content;
use dataslab_core::play::Place;
use dataslab_core::say;
use dataslab_core::snapshot::Belonging;
use dataslab_core::{Attribute, creation::ClassChoice};

use crate::compare::Stat;
use crate::names;
use crate::{Import, LeftOut, Reading};

/// Goes through a text from label to label. Labels can also be words of a text, so their order matters.
struct Labels<'a> {
    text: &'a str,
}

impl<'a> Labels<'a> {
    /// What's before the label, and goes on behind it. Without the label it stays where it is.
    fn before(&mut self, label: &str) -> Option<&'a str> {
        self.before_if(label, |_| true)
    }

    fn before_if(&mut self, label: &str, fits: impl Fn(&str) -> bool) -> Option<&'a str> {
        let (at, rest) = (self.text.match_indices(label))
            .filter(|(at, _)| *at == 0 || self.text[..*at].ends_with(' '))
            .map(|(at, _)| (at, self.text[at + label.len()..].trim_start()))
            .find(|(_, rest)| fits(rest))?;
        let before = self.text[..at].trim();
        self.text = rest;
        Some(before)
    }

    fn word(&mut self) -> &'a str {
        let (word, rest) = self.text.split_once(' ').unwrap_or((self.text, ""));
        self.text = rest;
        word
    }
}

fn starts_with_digit(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_digit())
}

/// A dash stands for nothing.
fn filled(text: &str) -> Option<&str> {
    Some(text.trim()).filter(|text| !matches!(*text, "" | "-"))
}

/// `None` if it's something else.
pub fn read(lines: &[String], content: &Content) -> Option<Import> {
    let all = lines.join(" ");
    // What comes after repeats the rules, with the same words as the labels.
    let (sheet, rest) = match all.split_once("Readied Items:") {
        Some((sheet, _)) => (sheet, true),
        None => (&all[..], false),
    };
    let mut labels = Labels { text: sheet };
    let mut reading = Reading::default();

    reading.snapshot.name = labels.before("Class:")?.to_owned();
    let class = labels.before("Level:")?;
    reading.snapshot.class = names::class(class);
    if reading.snapshot.class.is_none() {
        reading.left_out.push(LeftOut::new(say!("Class"), class));
    }
    let level = labels.word();
    reading.snapshot.level = level.parse().unwrap_or(0);
    if reading.snapshot.level == 0 {
        reading.left_out.push(LeftOut::new(say!("Level"), level));
    }

    about(&mut labels, &mut reading, content)?;
    numbers(&mut labels, &mut reading)?;
    abilities(&mut labels, &mut reading, content)?;
    belongings(&mut labels, &mut reading, content)?;

    let heading = |name: &str, from: usize| {
        let found = lines.iter().skip(from).position(|line| line == name);
        found.map(|at| from + at)
    };
    let after = (lines
        .iter()
        .position(|line| line.starts_with("Readied Items:")))
    .unwrap_or(0);
    let skills = heading("Skills", after).unwrap_or(after);
    if let Some(notes) = heading("Notes", skills) {
        reading.note(&lines[notes + 1..].join(" "));
    }
    if rest {
        reading.left_out.push(LeftOut::new(
            say!("Descriptions"),
            say!("weapons, foci, powers, equipment and skills, as they repeat the rules"),
        ));
    }
    Some(reading.done())
}

fn about(labels: &mut Labels<'_>, reading: &mut Reading, content: &Content) -> Option<()> {
    // Each is there even if it's empty, but a label that isn't takes nothing with it: the text of the one before
    // goes on until the next that is.
    let names = [
        "Origin:",
        "Background:",
        "Homeworld:",
        "Languages:",
        "Goal:",
    ];
    let mut before = "";
    let mut texts: Vec<(&str, &str)> = Vec::new();
    for name in names {
        if let Some(text) = labels.before(name) {
            texts.push((before, text));
            before = name;
        }
    }
    texts.push((before, labels.before_if("STR", starts_with_digit)?));
    for (name, text) in texts {
        let Some(text) = filled(text) else { continue };
        match name {
            "Background:" => {
                reading.snapshot.background = Some(names::background(content, text));
            }
            "Goal:" => reading.snapshot.goal = text.to_owned(),
            "" => reading
                .left_out
                .push(LeftOut::new(say!("After the level"), text)),
            _ => reading.note(&format!("{name} {text}")),
        }
    }
    Some(())
}

fn numbers(labels: &mut Labels<'_>, reading: &mut Reading) -> Option<()> {
    for (attribute, next) in
        (Attribute::ALL.into_iter()).zip(["DEX", "CON", "INT", "WIS", "CHA", "HP"])
    {
        let text = labels.before_if(next, starts_with_digit)?;
        let (score, modifier) = text.split_once(' ').unwrap_or((text, ""));
        reading.snapshot.scores[attribute as usize] = score.parse().ok();
        match names::number(modifier) {
            Some(modifier) => reading.claim(Stat::Modifier(attribute), modifier),
            None => (reading.left_out).push(LeftOut::new(attribute, text)),
        }
    }
    let hit_points = labels.before("AC")?;
    let (maximum, more) = hit_points.split_once(' ').unwrap_or((hit_points, ""));
    reading.snapshot.hit_points = maximum.parse().ok();
    let more = more.trim_matches(['(', ')']);
    if !more.is_empty() {
        reading.left_out.push(LeftOut::new(say!("HP"), more));
    }

    let claimed = |reading: &mut Reading, name: &str, text: &str, stat: Stat| match names::number(
        text.trim_end_matches(','),
    ) {
        Some(value) => reading.claim(stat, value),
        None => reading.left_out.push(LeftOut::new(name, text)),
    };
    // Old weapons are stopped by more kinds of armor.
    let old = labels.before("vs TL3 weapons")?;
    labels.before("AC")?;
    let armor_class = labels.before("vs TL4+")?;
    claimed(reading, "AC", armor_class, Stat::ArmorClass);
    if old != armor_class {
        (reading.left_out).push(LeftOut::new(say!("AC vs TL3 weapons"), old));
    }
    labels.before("Move")?;
    (reading.left_out).push(LeftOut::new(say!("Move"), labels.before("Base Attack")?));
    let attack = labels.before("System Strain max")?;
    claimed(reading, "Base Attack", attack, Stat::AttackBonus);
    let strain = labels.before("permanent")?;
    claimed(reading, "System Strain", strain, Stat::SystemStrain);
    let permanent = labels.before("Saving Throws:")?;
    if permanent != "0" {
        reading.note(&format!("Permanent System Strain: {permanent}"));
    }
    labels.before("Physical")?;
    for (name, next, stat) in [
        ("Physical", Some("Evasion"), Stat::Physical),
        ("Evasion", Some("Mental"), Stat::Evasion),
        ("Mental", None, Stat::Mental),
    ] {
        let text = match next {
            Some(next) => labels.before(next)?,
            None => labels.word(),
        };
        claimed(reading, name, text, stat);
    }
    Some(())
}

fn abilities(labels: &mut Labels<'_>, reading: &mut Reading, content: &Content) -> Option<()> {
    if let Some(text) = filled(labels.before("Class Abilities:")?) {
        reading.note(text);
    }
    let names = [
        "Skills:",
        "Foci:",
        "Psychic Disciplines & Techniques:",
        "Effort:",
        "Equipment Readied:",
    ];
    // What a class can do is in the rules.
    let mut before = "";
    for name in names {
        let Some(text) = labels.before(name) else {
            continue;
        };
        let label = std::mem::replace(&mut before, name);
        let Some(text) = filled(text) else { continue };
        for entry in entries(text) {
            let known = match label {
                "Skills:" => skill(entry, reading, content),
                "Foci:" => focus(entry, reading, content),
                "Psychic Disciplines & Techniques:" => powers(entry, reading, content),
                "Effort:" => {
                    (names::number(entry)).map(|effort| reading.claim(Stat::Effort, effort))
                }
                _ => Some(()),
            };
            if known.is_none() {
                let label = label.trim_end_matches(':');
                reading.left_out.push(LeftOut::new(label, entry));
            }
        }
    }
    (before == "Equipment Readied:").then_some(())
}

/// Splits at commas that aren't in brackets.
fn entries(text: &str) -> Vec<&str> {
    let mut depth = 0_usize;
    text.split(|c: char| {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        c == ',' && depth == 0
    })
    .map(str::trim)
    .filter(|entry| !entry.is_empty())
    .collect()
}

fn skill(entry: &str, reading: &mut Reading, content: &Content) -> Option<()> {
    let (name, level) = names::leveled(entry);
    let name = names::skill(content, name)?;
    reading.snapshot.skills.insert(name, level?);
    Some(())
}

fn focus(entry: &str, reading: &mut Reading, content: &Content) -> Option<()> {
    reading.snapshot.foci.push(names::focus(content, entry)?);
    Some(())
}

/// Such as "Telepathy-1 (Telepathic Contact-1, Facile Mind-1)".
fn powers(entry: &str, reading: &mut Reading, content: &Content) -> Option<()> {
    let (head, inside) = match entry.split_once('(') {
        Some((head, inside)) => (head, inside.strip_suffix(')').unwrap_or(inside)),
        None => (entry, ""),
    };
    let (name, level) = names::leveled(head);
    let own = names::discipline(name)?;
    // Those with a wild talent have techniques, but not the discipline.
    if (reading.snapshot.class).is_none_or(ClassChoice::is_psychic) {
        reading.snapshot.skills.insert(own.to_string(), level?);
    }
    for technique in entries(inside) {
        match names::technique(content, names::leveled(technique).0) {
            Some(name) => reading.snapshot.techniques.push(name),
            None => (reading.left_out).push(LeftOut::new(say!("Technique"), technique)),
        }
    }
    Some(())
}

fn belongings(labels: &mut Labels<'_>, reading: &mut Reading, content: &Content) -> Option<()> {
    for (next, place) in [
        ("Stowed:", Place::Readied),
        ("Cached:", Place::Stowed),
        ("Credits:", Place::Elsewhere),
    ] {
        let text = labels.before(next)?;
        if let Some(text) = filled(text) {
            let items = items(text, content).into_iter().map(|item| Belonging {
                place: Some(place),
                ..item
            });
            reading.snapshot.items.extend(items);
        }
    }
    let credits = labels.word();
    reading.snapshot.credits = names::credits(credits);
    if reading.snapshot.credits.is_none() {
        reading
            .left_out
            .push(LeftOut::new(say!("Credits"), credits));
    }
    Some(())
}

/// Some names have commas themselves, such as "Rope, 20 meters".
fn items(text: &str, content: &Content) -> Vec<Belonging> {
    const MOST_COMMAS: usize = 2;
    let parts = entries(text);
    let mut items = Vec::new();
    let mut at = 0;
    while at < parts.len() {
        let longest = (at + 1 + MOST_COMMAS).min(parts.len());
        let (item, next) = ((at + 1..=longest).rev())
            .map(|end| (names::belonging(content, &parts[at..end].join(", ")), end))
            .find(|(item, _)| names::is_known(content, item))
            .unwrap_or_else(|| (names::belonging(content, parts[at]), at + 1));
        items.push(item);
        at = next;
    }
    items
}
