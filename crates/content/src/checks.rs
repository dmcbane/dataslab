//! What the types of the content can't make sure of.

use std::collections::HashSet;

use dataslab_core::Discipline;
use dataslab_core::content::{
    Ammunition, Armor, Background, Effect, Entry, Focus, Gear, Growth, Package, Skill, SkillKind,
    SkillPick, Technique, Weapon, WeaponKind,
};

use crate::{List, Problems};

/// Checks name, page and text. Names in `seen` are taken already.
fn common<T: Entry>(list: &List<T>, seen: &mut HashSet<String>, problems: &mut Problems) {
    for entry in &list.entries {
        let name = entry.name();
        let mut add = |what: &str| problems.add(list.file, Some(name), what);
        if name.is_empty() || name.trim() != name {
            add("the name is empty or has spaces around it");
        }
        if !seen.insert(name.to_owned()) {
            add("there are two");
        }
        if entry.page() == 0 {
            add("pages start at 1");
        }
        if entry.text().is_some_and(|text| text.trim().is_empty()) {
            add("the text is empty");
        }
    }
}

fn expect_skill(
    name: &str,
    skills: &List<Skill>,
    (file, entry): (&'static str, &str),
    problems: &mut Problems,
) {
    // If the skills couldn't be read at all, that's the problem to report.
    if let Some(names) = &skills.names
        && !names.iter().any(|known| known == name)
    {
        problems.add(file, Some(entry), format!("no skill is called {name}"));
    }
}

pub fn skills(skills: &List<Skill>, problems: &mut Problems) {
    common(skills, &mut HashSet::new(), problems);
}

pub fn backgrounds(list: &List<Background>, skills: &List<Skill>, problems: &mut Problems) {
    common(list, &mut HashSet::new(), problems);
    for background in &list.entries {
        let at = (list.file, background.name.as_str());
        let grown = background.growth.iter().filter_map(|growth| match growth {
            Growth::Skill(pick) => Some(pick),
            Growth::AnyAttribute(_) | Growth::Physical(_) | Growth::Mental(_) => None,
        });
        let picks = std::iter::once(&background.free_skill)
            .chain(&background.quick_skills)
            .chain(grown)
            .chain(&background.learning);
        let mut mentioned = HashSet::new();
        for name in picks.flat_map(SkillPick::names) {
            if mentioned.insert(name) {
                expect_skill(name, skills, at, problems);
            }
        }

        let mut add = |what: String| problems.add(list.file, Some(&background.name), what);
        let quick = background.quick_skills.len();
        if quick != 3 {
            add(format!("there are {quick} quick skills instead of 3"));
        }
        if !background.quick_skills.contains(&background.free_skill) {
            add(format!(
                "the quick skills leave out the free skill {}",
                background.free_skill
            ));
        }
        for (table, results, sides) in [
            ("growth", background.growth.len(), 6),
            ("learning", background.learning.len(), 8),
        ] {
            if results != sides {
                add(format!("{table} has {results} results instead of {sides}"));
            }
        }
    }
}

pub fn foci(list: &List<Focus>, skills: &List<Skill>, problems: &mut Problems) {
    common(list, &mut HashSet::new(), problems);
    for focus in &list.entries {
        let levels = focus.levels.len();
        if !(1..=2).contains(&levels) {
            problems.add(
                list.file,
                Some(&focus.name),
                format!("a focus has 1 or 2 levels, not {levels}"),
            );
        }
        for level in &focus.levels {
            if level.text.trim().is_empty() {
                problems.add(list.file, Some(&focus.name), "the text of a level is empty");
            }
            for effect in &level.effects {
                let names = match effect {
                    Effect::BonusSkill(pick) => pick.names(),
                    Effect::SkillDamage(name) => std::slice::from_ref(name),
                    _ => &[],
                };
                for name in names {
                    expect_skill(name, skills, (list.file, &focus.name), problems);
                }
            }
        }
    }
}

pub fn techniques(list: &List<Technique>, problems: &mut Problems) {
    common(list, &mut HashSet::new(), problems);
    for technique in &list.entries {
        let mut add = |what: String| problems.add(list.file, Some(&technique.name), what);
        let described = technique.by_level.len();
        if technique.by_level.iter().any(|text| text.trim().is_empty()) {
            add("the text of a level is empty".into());
        }
        match technique.level {
            0 if described != 5 => add(format!(
                "a core technique describes 5 levels, not {described}"
            )),
            0 => {}
            level @ 5.. => add(format!("techniques go from level 0 to 4, not {level}")),
            _ if described > 0 => add("only core techniques describe levels".into()),
            _ => {}
        }
    }
    // An entry that couldn't be read may be the missing one.
    let complete = list
        .names
        .as_ref()
        .is_some_and(|names| names.len() == list.entries.len());
    if complete {
        for discipline in Discipline::ALL {
            let cores = list
                .entries
                .iter()
                .filter(|technique| technique.discipline == discipline && technique.level == 0)
                .count();
            if cores != 1 {
                problems.add(
                    list.file,
                    None,
                    format!("{discipline} has {cores} core techniques instead of 1"),
                );
            }
        }
    }
}

pub fn equipment(
    armor: &List<Armor>,
    weapons: &List<Weapon>,
    gear: &List<Gear>,
    skills: &List<Skill>,
    problems: &mut Problems,
) {
    // Packages look for a name in all three.
    let mut seen = HashSet::new();
    common(armor, &mut seen, problems);
    for entry in &armor.entries {
        tech_level(entry.tech_level, (armor.file, &entry.name), problems);
    }
    common(weapons, &mut seen, problems);
    for entry in &weapons.entries {
        tech_level(entry.tech_level, (weapons.file, &entry.name), problems);
        for skill in &entry.skills {
            expect_skill(skill, skills, (weapons.file, &entry.name), problems);
        }
        let mut add = |what: &str| problems.add(weapons.file, Some(&entry.name), what);
        match (entry.skills.is_empty(), entry.attributes.is_empty()) {
            (true, false) => add("it has an attribute but no skill"),
            (false, true) => add("it has a skill but no attribute"),
            _ => {}
        }
        // Skills that are unknown or couldn't be read are reported elsewhere.
        let kinds: Option<Vec<SkillKind>> = (entry.skills.iter())
            .map(|name| skills.entries.iter().find(|skill| skill.name == *name))
            .map(|skill| skill.map(|skill| skill.kind))
            .collect();
        if kinds.is_some_and(|kinds| !kinds.is_empty() && !kinds.contains(&SkillKind::Combat)) {
            add("none of its skills is a combat skill");
        }
        match (entry.kind, entry.range) {
            (WeaponKind::Melee, Some(_)) => add("a melee weapon has no range"),
            (WeaponKind::Ranged | WeaponKind::Heavy, None) => {
                add("a ranged or heavy weapon needs a range");
            }
            (_, Some([normal, maximum])) if normal > maximum => {
                add("the normal range is longer than the maximum");
            }
            _ => {}
        }
        if entry.kind != WeaponKind::Melee && entry.shock.is_some() {
            add("only melee weapons have Shock");
        }
        match (entry.magazine, &entry.ammunition) {
            (Some(0), _) => add("a magazine holds at least 1"),
            (Some(_), None) => add("it has a magazine, but takes no ammunition"),
            (None, Some(_)) => add("it takes ammunition, but has no magazine"),
            _ => {}
        }
        if let Some(Ammunition::Item(name)) = &entry.ammunition {
            // If the gear couldn't be read, or this entry of it, that's the problem to report.
            if (gear.names.as_ref()).is_some_and(|names| !names.contains(name)) {
                add(&format!("no gear is called {name}"));
            }
            let known = gear.entries.iter().find(|known| known.name == *name);
            if known.is_some_and(|known| known.rounds.is_none() && !known.rechargeable) {
                add(&format!(
                    "{name} has no rounds and can't be recharged, so it's no ammunition"
                ));
            }
        }
    }
    common(gear, &mut seen, problems);
    for entry in &gear.entries {
        tech_level(entry.tech_level, (gear.file, &entry.name), problems);
        if entry.bundle == 0 {
            problems.add(gear.file, Some(&entry.name), "a bundle holds at least 1");
        }
        match entry.rounds {
            Some(0) => problems.add(gear.file, Some(&entry.name), "0 rounds"),
            Some(_) if entry.rechargeable => problems.add(
                gear.file,
                Some(&entry.name),
                "it's either loose rounds or recharged, not both",
            ),
            _ => {}
        }
    }
}

fn tech_level(level: u8, (file, entry): (&'static str, &str), problems: &mut Problems) {
    if level > 6 {
        problems.add(
            file,
            Some(entry),
            format!("tech levels go from 0 to 6, not {level}"),
        );
    }
}

pub fn packages(
    list: &List<Package>,
    armor: &List<Armor>,
    weapons: &List<Weapon>,
    gear: &List<Gear>,
    problems: &mut Problems,
) {
    common(list, &mut HashSet::new(), problems);
    let known: Option<Vec<&String>> = [&armor.names, &weapons.names, &gear.names]
        .into_iter()
        .map(Option::as_ref)
        .collect::<Option<Vec<_>>>()
        .map(|lists| lists.into_iter().flatten().collect());
    for package in &list.entries {
        for item in &package.items {
            let mut add = |what: String| problems.add(list.file, Some(&package.name), what);
            if known
                .as_ref()
                .is_some_and(|names| !names.contains(&&item.item))
            {
                add(format!("no item is called {}", item.item));
            }
            if item.count == 0 {
                add(format!("0 of {}", item.item));
            }
        }
    }
}
