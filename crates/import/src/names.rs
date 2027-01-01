//! Finds what's meant in the content, as each site spells it a bit differently.

use dataslab_core::Discipline;
use dataslab_core::content::{Content, Effect, Focus, SkillPick};
use dataslab_core::creation::ClassChoice;
use dataslab_core::snapshot::{Belonging, KnownFocus};

/// Only letters and digits, as lower case.
pub fn plain(text: &str) -> String {
    (text.chars().filter(|c| c.is_alphanumeric()))
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn find<'a>(names: impl IntoIterator<Item = &'a String>, text: &str) -> Option<&'a String> {
    let wanted = plain(text);
    names.into_iter().find(|name| plain(name) == wanted)
}

pub fn discipline(text: &str) -> Option<Discipline> {
    let wanted = plain(text);
    (Discipline::ALL.into_iter()).find(|own| plain(&own.to_string()) == wanted)
}

/// Skills and disciplines.
pub fn skill(content: &Content, text: &str) -> Option<String> {
    let skills = content.skills.iter().map(|skill| &skill.name);
    find(skills, text)
        .cloned()
        .or_else(|| Some(discipline(text)?.to_string()))
}

pub fn technique(content: &Content, text: &str) -> Option<String> {
    find(content.techniques.iter().map(|t| &t.name), text).cloned()
}

/// Such as "Expert" or "Expert/Psychic".
pub fn class(text: &str) -> Option<ClassChoice> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphabetic())
        .map(plain)
        .collect();
    let has = |word: &str| words.iter().any(|known| known == word);
    match (has("expert"), has("psychic"), has("warrior")) {
        (true, false, false) => Some(ClassChoice::Expert),
        (false, true, false) => Some(ClassChoice::Psychic),
        (false, false, true) => Some(ClassChoice::Warrior),
        (true, true, false) => Some(ClassChoice::ExpertPsychic),
        (true, false, true) => Some(ClassChoice::ExpertWarrior),
        (false, true, true) => Some(ClassChoice::PsychicWarrior),
        _ => None,
    }
}

pub fn background(content: &Content, text: &str) -> String {
    let names = content.backgrounds.iter().map(|known| &known.name);
    find(names, text).cloned().unwrap_or_else(|| text.into())
}

/// Reads "Name", "Name-1" and "Name (Skill)-1", or "NAME: what it does". `text` can say which skill it's for.
pub fn focus(content: &Content, text: &str) -> Option<KnownFocus> {
    let (head, rest) = text.split_once(':').unwrap_or((text, ""));
    let (head, level) = leveled(head);
    let (name, inside) = match head.split_once('(') {
        Some((name, inside)) => (name, inside.trim_end_matches(')')),
        None => (head, ""),
    };
    let wanted = plain(name);
    let focus = (content.foci.iter()).find(|focus| plain(&focus.name) == wanted)?;
    Some(KnownFocus {
        name: focus.name.clone(),
        level: level.unwrap_or(1),
        skill: skill(content, inside).or_else(|| bonus(content, focus, rest)),
    })
}

/// The skill of "Fix +1", if the focus leaves it open and there's only one.
fn bonus(content: &Content, focus: &Focus, text: &str) -> Option<String> {
    let is_open = |effect: &Effect| match effect {
        Effect::BonusSkill(pick) => !matches!(pick, SkillPick::Skill(_)),
        _ => false,
    };
    if !focus.levels[0].effects.iter().any(is_open) {
        return None;
    }
    let mut found = (content.skills.iter().map(|skill| skill.name.clone()))
        .chain(Discipline::ALL.iter().map(ToString::to_string))
        .filter(|name| text.contains(&format!("{name} +1")));
    found.next().filter(|_| found.next().is_none())
}

/// Splits "Name-1".
pub fn leveled(text: &str) -> (&str, Option<u8>) {
    let text = text.trim();
    match text.rsplit_once('-') {
        Some((name, level)) if level.trim().parse::<u8>().is_ok() => {
            (name.trim(), level.trim().parse().ok())
        }
        _ => (text, None),
    }
}

/// "+1", "−1" with a real minus sign, or "1,100".
pub fn number(text: &str) -> Option<i32> {
    let text = text.trim().replace('\u{2212}', "-").replace(',', "");
    text.parse().ok()
}

/// "$40,075", "25 credits" or "100".
pub fn credits(text: &str) -> Option<i64> {
    let text = text.trim().trim_start_matches('$').trim_start();
    let end = text
        .find(|c: char| !matches!(c, '0'..='9' | ',' | '-' | '\u{2212}'))
        .unwrap_or(text.len());
    let (digits, unit) = text.split_at(end);
    let is_unit = ["", "credits", "credit", "cr"].contains(&plain(unit).as_str());
    let digits = digits.replace('\u{2212}', "-").replace(',', "");
    digits.parse().ok().filter(|_| is_unit)
}

/// What a name of the sites is in the book, where more differs than spaces and capitals.
const OTHER_NAMES: [(&str, &str); 8] = [
    ("type A cell", "Power cell, type A"),
    ("type B cell", "Power cell, type B"),
    ("unit of spare parts", "Spare parts"),
    ("units of spare parts", "Spare parts"),
    ("days rations", "Rations, 1 day"),
    ("20m rope", "Rope, 20 meters (TL0)"),
    ("Pretech toolkit", "Toolkit/Pretech"),
    ("Postech toolkit", "Toolkit/Postech"),
];

/// The book's name for something, and whether the text calls it otherwise.
fn thing(content: &Content, text: &str) -> Option<(String, bool)> {
    let text = plain(text);
    if text.is_empty() {
        return None;
    }
    let one = text.strip_suffix('s').unwrap_or(&text);
    let is = |name: &str| {
        let name = plain(name);
        name == text || name == one
    };
    let armor = content.armor.iter().map(|entry| &entry.name);
    let weapons = content.weapons.iter().map(|entry| &entry.name);
    let gear = content.gear.iter().map(|entry| &entry.name);
    if let Some(name) = armor.chain(weapons).chain(gear).find(|name| is(name)) {
        return Some((name.clone(), false));
    }
    let mut items = content.packages.iter().flat_map(|package| &package.items);
    if let Some(item) = items.find(|item| item.called.as_deref().is_some_and(is)) {
        return Some((item.item.clone(), true));
    }
    let (_, name) = OTHER_NAMES.iter().find(|(other, _)| is(other))?;
    Some(((*name).to_owned(), false))
}

/// Reads "Compad", "2 x Lift", "8 type A cells", "Backpack (TL 0)" and "Combat Rifle 1d12". What the book doesn't
/// know keeps its text.
pub fn belonging(content: &Content, text: &str) -> Belonging {
    let text = text.trim();
    let digits = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
    let count: Option<u32> = text[..digits].parse().ok().filter(|count| *count > 0);
    let rest = text[digits..].trim_start();
    let counted = count.map(|count| (count, rest.strip_prefix("x ").map_or(rest, str::trim)));
    for (count, name) in [Some((1, text)), counted].into_iter().flatten() {
        for shorter in [name, without_numbers(name)] {
            if let Some((known, otherwise)) = thing(content, shorter) {
                return Belonging {
                    name: known,
                    called: otherwise.then(|| shorter.to_owned()),
                    count,
                    place: None,
                };
            }
        }
    }
    let (count, name) = match counted {
        Some((count, name)) if rest.starts_with("x ") => (count, name),
        _ => (1, text),
    };
    Belonging {
        name: name.to_owned(),
        called: None,
        count,
        place: None,
    }
}

pub fn is_known(content: &Content, item: &Belonging) -> bool {
    content.price(&item.name).is_some()
}

/// Without what's in brackets at the end, or dice.
fn without_numbers(text: &str) -> &str {
    if let Some((name, _)) = text.rsplit_once('(').filter(|_| text.ends_with(')')) {
        return name.trim();
    }
    match text.rsplit_once(' ') {
        Some((name, dice)) if dice.starts_with(|c: char| c.is_ascii_digit()) => name.trim(),
        _ => text,
    }
}
