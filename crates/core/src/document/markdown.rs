//! The sheet as a note in Markdown, with what Obsidian adds to it: properties, and callouts that fold.

use std::fmt::Write;

use super::{Document, Entry, Property, Value, best};
use crate::language::Language;
use crate::said::{Said, k};
use crate::say;

const BEGIN: &str =
    "<!-- dataslab:begin. Saving the sheet again replaces everything up to the end mark. -->";
const END: &str = "<!-- dataslab:end -->";

impl Document {
    /// A new note.
    pub fn to_markdown(&self, language: &Language) -> String {
        let mut note = String::from("---\n");
        for (key, value) in &self.properties {
            note += &property(key, value);
        }
        note += "---\n";
        note += &self.sheet(language);
        note
    }

    /// An older note of the same character with the sheet as it is now. What was written around the sheet stays, and
    /// so do properties that aren't Dataslab's.
    pub fn update(&self, note: &str, language: &Language) -> Result<String, Said> {
        let windows = note.contains("\r\n");
        let plain = note.replace("\r\n", "\n");
        let place = |mark: &str| {
            let mut all = plain.match_indices(mark);
            let (at, _) = all.next()?;
            all.next().is_none().then_some(at)
        };
        let (begin, end) = (place(BEGIN).zip(place(END)))
            .filter(|(begin, end)| begin < end)
            .ok_or_else(|| say!(
 "That file has no sheet of Dataslab in it, or not exactly one, so it's left as it is. \
                 Choose another name"
            ))?;
        let behind = &plain[end + END.len()..];
        let sheet = self.sheet(language);
        let updated = format!(
            "{}{}{behind}",
            self.with_properties(&plain[..begin]),
            sheet.trim_end()
        );
        Ok(match windows {
            true => updated.replace('\n', "\r\n"),
            false => updated,
        })
    }

    /// Replaces the properties of a note, if it has any.
    fn with_properties(&self, before: &str) -> String {
        let Some((lines, rest)) = (before.strip_prefix("---\n")).and_then(|rest| {
            rest.split_once("\n---\n")
                .filter(|_| !rest.starts_with("---\n"))
        }) else {
            return before.to_owned();
        };
        let mut left: Vec<_> = self.properties.iter().collect();
        let mut made = String::from("---\n");
        let mut dropping = false;
        for line in lines.lines() {
            // What belongs to the property above is indented, a list, or empty.
            let goes_on = line.is_empty() || line.starts_with([' ', '\t', '-']);
            if goes_on && dropping {
                continue;
            }
            let own = (left.iter()).position(|(key, _)| {
                line.strip_prefix(key)
                    .is_some_and(|rest| rest == ":" || rest.starts_with(": "))
            });
            dropping = own.is_some();
            match own {
                Some(at) => {
                    let (key, value) = left.remove(at);
                    made += &property(key, value);
                }
                None => {
                    made += line;
                    made.push('\n');
                }
            }
        }
        for (key, value) in left {
            made += &property(key, value);
        }
        format!("{made}---\n{rest}")
    }

    /// From mark to mark.
    fn sheet(&self, language: &Language) -> String {
        let mut out = format!("{BEGIN}\n\n# {}\n", escaped(&self.name));
        let t = |english: &str| language.t(english);
        let comma = language.joint(", ");
        let mut add = |text: &str| {
            out.push('\n');
            out += text;
            out.push('\n');
        };
        add(&self.quick(language));
        let facts = (self.facts.iter())
            .filter(|fact| !fact.value.is_empty())
            .map(|fact| format!("- **{}:** {}", fact.label, escaped(&fact.value)));
        if let Some(facts) = lines(facts) {
            add(&facts);
        }

        let known = |value: Option<String>| value.unwrap_or_else(|| "–".to_owned());
        let header = (self.attributes.iter()).map(|line| line.name.clone());
        let scores = (self.attributes.iter()).map(|line| {
            let modifier = (line.modifier.as_ref()).map(|modifier| format!(" ({modifier})"));
            known(line.score.map(|score| score.to_string())) + &modifier.unwrap_or_default()
        });
        add(&table(header.collect(), [scores.collect()]));

        let now = (self.trackers.iter()).map(|line| {
            vec![
                line.label.clone(),
                known(line.now.map(|now| now.to_string())),
                known(line.of.map(|of| of.to_string())),
                escaped(line.note.as_deref().unwrap_or("")),
            ]
        });
        add(&table(["", k("Now"), k("Of"), ""].map(t).into(), now));

        let numbers = (self.numbers.iter()).map(|line| {
            vec![
                line.label.clone(),
                known(line.value.clone()),
                escaped(&line.parts),
            ]
        });
        add(&table(["", "", k("Made of")].map(t).into(), numbers));

        if let Some(abilities) = lines(self.abilities.iter().map(|text| format!("- {text}"))) {
            add(&abilities);
        }
        if !self.armor.is_empty() {
            add(&format!("## {}", t("Armor")));
            let header = [k("Armor"), k("AC"), k("Protection"), ""];
            let armor = (self.armor.iter()).map(|row| {
                vec![
                    escaped(&row.name),
                    row.armor_class.clone(),
                    row.protection.clone(),
                    row.place.clone(),
                ]
            });
            add(&table(header.map(t).into(), armor));
        }
        if !self.attacks.is_empty() {
            add(&format!("## {}", t("Attacks")));
            let header = [
                k("Attack"),
                k("To hit"),
                k("Damage"),
                k("Shock"),
                k("Range"),
                k("Magazine"),
            ];
            let attacks = (self.attacks.iter()).map(|attack| {
                let stowed = if attack.stowed {
                    format!(" ({})", t("stowed"))
                } else {
                    String::new()
                };
                let modes: String = (attack.modes.iter())
                    .map(|mode| format!("{comma}{mode}"))
                    .collect();
                vec![
                    escaped(&attack.name) + &stowed,
                    known(attack.hit.clone()),
                    attack.damage.clone(),
                    attack.shock.clone().unwrap_or_default(),
                    attack.range.clone().unwrap_or_default(),
                    (attack.magazine).map_or(String::new(), |rounds| format!("{rounds}{modes}")),
                ]
            });
            add(&table(header.map(t).into(), attacks));
        }
        if !self.skills.is_empty() || !self.points.is_empty() {
            add(&format!("## {}", t("Skills")));
            if !self.skills.is_empty() {
                add(&escaped(&self.skills.join(&comma)));
            }
            if !self.points.is_empty() {
                let left = say!(
                    "Skill points left: {points}",
                    points = self.points.join(&comma)
                );
                add(&escaped(&language.said(&left)));
            }
        }
        for (title, entries) in [(k("Foci"), &self.foci), (k("Techniques"), &self.techniques)] {
            if entries.is_empty() {
                continue;
            }
            add(&format!("## {}", t(title)));
            let mut short = Vec::new();
            for entry in entries {
                match entry.text.is_empty() {
                    true => short.push(format!("- {}", heading(entry))),
                    false => add(&callout(entry)),
                }
            }
            if let Some(short) = lines(short.into_iter()) {
                add(&short);
            }
        }
        if !self.gear.is_empty() {
            add(&format!("## {}", t("Gear")));
            if let Some(load) = &self.load {
                add(load);
            }
            for pile in &self.gear {
                add(&format!("### {}", pile.title));
                let things = (pile.things.iter()).map(|thing| {
                    let about = match thing.about.is_empty() {
                        true => String::new(),
                        false => format!(" ({})", escaped(&thing.about.join(&comma))),
                    };
                    let items = (thing.items).map_or(String::new(), |items| {
                        format!(
                            "{comma}{}",
                            language.said(&say!("encumbrance {items}", items))
                        )
                    });
                    format!("- {}{about}{items}", escaped(&thing.name))
                });
                add(&lines(things).unwrap_or_default());
            }
        }
        if !self.notes.is_empty() {
            add(&format!("## {}", t("Notes")));
            add(&block(&self.notes));
        }
        if let Some(notice) = &self.notice {
            let all: Vec<_> = (notice.lines().filter(|line| !line.trim().is_empty()))
                .map(escaped)
                .collect();
            add(&format!("*{}*", all.join(" ")));
        }
        out.push('\n');
        out += END;
        out.push('\n');
        out
    }

    /// What's looked up most at the table.
    fn quick(&self, language: &Language) -> String {
        let number = |kind: Value| {
            let found = self.numbers.iter().find(|number| number.kind == kind);
            found.and_then(|number| number.value.clone())
        };
        let unknown = || "–".to_owned();
        let (now, of) = (self.trackers.first()).map_or((None, None), |line| (line.now, line.of));
        let hit_points = match (now, of) {
            (Some(now), Some(of)) => format!("{now}/{of}"),
            (None, Some(of)) => of.to_string(),
            _ => unknown(),
        };
        let attack = match best(&self.attacks) {
            Some(attack) => format!(
                "{} ({})",
                attack.hit.as_deref().unwrap_or_default(),
                escaped(&attack.name)
            ),
            None => number(Value::AttackBonus).unwrap_or_else(unknown),
        };
        let quick = say!(
            "AC: {armor_class} | HP: {hit_points} | Attack: {attack}",
            armor_class = number(Value::ArmorClass).unwrap_or_else(unknown),
            hit_points,
            attack
        );
        format!("**{}**", language.said(&quick))
    }
}

fn lines(all: impl Iterator<Item = String>) -> Option<String> {
    let all: Vec<_> = all.collect();
    (!all.is_empty()).then(|| all.join("\n"))
}

fn table(header: Vec<String>, rows: impl IntoIterator<Item = Vec<String>>) -> String {
    let row = |cells: &[String]| format!("| {} |", cells.join(" | "));
    let mut out = row(&header);
    out += "\n|";
    out += &" --- |".repeat(header.len());
    for cells in rows {
        out.push('\n');
        out += &row(&cells);
    }
    out
}

fn heading(entry: &Entry) -> String {
    let about = (entry.about.as_ref()).map(|about| format!(" ({})", escaped(about)));
    escaped(&entry.title) + &about.unwrap_or_default()
}

/// Folded, so the text is only there when it's wanted.
fn callout(entry: &Entry) -> String {
    let text: Vec<_> = (entry.text.iter())
        .map(|paragraph| {
            let pieces = paragraph.iter().map(|piece| match piece.strong {
                true => format!("*{}*", escaped(&piece.text)),
                false => escaped(&piece.text),
            });
            at_line_start(&pieces.collect::<String>())
        })
        .collect();
    format!(
        "> [!abstract]- {}\n> {}",
        heading(entry),
        text.join("\n>\n> ")
    )
}

/// Text of several lines that stay lines.
fn block(all: &[String]) -> String {
    let mut out = String::new();
    for (at, line) in all.iter().enumerate() {
        let (line, next) = (line.trim(), all.get(at + 1).map(|next| next.trim()));
        out += &at_line_start(&escaped(line));
        match next {
            Some("") => out.push('\n'),
            Some(_) if !line.is_empty() => out += "  \n",
            Some(_) => out.push('\n'),
            None => {}
        }
    }
    out
}

/// Text that means nothing but itself, in one line.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.trim_matches('\n').chars() {
        match letter {
            '\n' | '\r' => out.push(' '),
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|' | '$' | '~' | '=' | '%'
            | '^' | '&' => {
                out.push('\\');
                out.push(letter);
            }
            letter => out.push(letter),
        }
    }
    out
}

/// What would begin a list or a line across.
fn at_line_start(text: &str) -> String {
    if text.starts_with(['-', '+']) {
        return format!("\\{text}");
    }
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    match digits > 0 && text[digits..].starts_with(['.', ')']) {
        true => format!("{}\\{}", &text[..digits], &text[digits..]),
        false => text.to_owned(),
    }
}

fn property(key: &str, value: &Property) -> String {
    match value {
        Property::Unknown => format!("{key}:\n"),
        Property::Number(number) => format!("{key}: {number}\n"),
        Property::Text(text) => format!("{key}: {}\n", quoted(text)),
    }
}

/// As YAML writes text that can have anything in it.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' | '\\' => {
                out.push('\\');
                out.push(letter);
            }
            '\n' => out += "\\n",
            '\t' => out += "\\t",
            // So that no name can look like one of the marks.
            '<' => out += "\\u003c",
            // Line ends of other kinds count as such in YAML.
            letter
                if letter.is_control()
                    || matches!(letter, '\u{2028}' | '\u{2029}' | '\u{feff}') =>
            {
                write!(out, "\\u{:04x}", u32::from(letter))
                    .expect("writing to a string can't fail");
            }
            letter => out.push(letter),
        }
    }
    out.push('"');
    out
}
