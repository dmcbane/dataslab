//! Reads game content from TOML files and checks it. All problems are reported together, so a folder can be
//! put right in one go. The format is described in `docs/content-format.md`.

mod checks;
mod problem;

use std::io;
use std::path::Path;

use dataslab_core::content::{Content, Entry};
use serde::Deserialize;
use serde::de::DeserializeOwned;

pub use problem::{Problem, Problems};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct About {
    title: String,
    notice: String,
    counts: Counts,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Counts {
    skills: usize,
    backgrounds: usize,
    foci: usize,
    techniques: usize,
    armor: usize,
    weapons: usize,
    gear: usize,
    packages: usize,
}

/// One file of entries.
struct List<T> {
    file: &'static str,
    entries: Vec<T>,
    /// The names of all entries, also of those that couldn't be read. `None` if the file couldn't be.
    names: Option<Vec<String>>,
}

/// The free edition's content, which is part of the program.
pub fn built_in() -> Result<Content, Problems> {
    load(|name| {
        let text = match name {
            "about.toml" => include_str!("../../../content/about.toml"),
            "skills.toml" => include_str!("../../../content/skills.toml"),
            "backgrounds.toml" => include_str!("../../../content/backgrounds.toml"),
            "foci.toml" => include_str!("../../../content/foci.toml"),
            "techniques.toml" => include_str!("../../../content/techniques.toml"),
            "armor.toml" => include_str!("../../../content/armor.toml"),
            "weapons.toml" => include_str!("../../../content/weapons.toml"),
            "gear.toml" => include_str!("../../../content/gear.toml"),
            "packages.toml" => include_str!("../../../content/packages.toml"),
            _ => return Err(io::ErrorKind::NotFound.into()),
        };
        Ok(text.to_owned())
    })
}

/// Loads the content of a folder.
pub fn load_folder(folder: &Path) -> Result<Content, Problems> {
    load(|name| std::fs::read_to_string(folder.join(name)))
}

/// Loads content from files that `read` finds by name.
pub fn load(read: impl Fn(&str) -> io::Result<String>) -> Result<Content, Problems> {
    let mut problems = Problems::default();
    let about: Option<About> = table(&read, "about.toml", &mut problems).and_then(|table| {
        toml::Value::Table(table)
            .try_into()
            .map_err(|e| problems.add("about.toml", None, one_line(&e)))
            .ok()
    });
    if let Some(about) = &about {
        for (what, text) in [("title", &about.title), ("notice", &about.notice)] {
            if text.trim().is_empty() {
                problems.add("about.toml", None, format!("the {what} is empty"));
            }
        }
    }
    let counts = about.as_ref().map(|about| &about.counts);

    let found = &mut problems;
    let skills = list(
        &read,
        "skills.toml",
        "skill",
        counts.map(|c| c.skills),
        found,
    );
    let backgrounds = list(
        &read,
        "backgrounds.toml",
        "background",
        counts.map(|c| c.backgrounds),
        found,
    );
    let foci = list(&read, "foci.toml", "focus", counts.map(|c| c.foci), found);
    let techniques = list(
        &read,
        "techniques.toml",
        "technique",
        counts.map(|c| c.techniques),
        found,
    );
    let armor = list(&read, "armor.toml", "armor", counts.map(|c| c.armor), found);
    let weapons = list(
        &read,
        "weapons.toml",
        "weapon",
        counts.map(|c| c.weapons),
        found,
    );
    let gear = list(&read, "gear.toml", "gear", counts.map(|c| c.gear), found);
    let packages = list(
        &read,
        "packages.toml",
        "package",
        counts.map(|c| c.packages),
        found,
    );

    checks::skills(&skills, found);
    checks::backgrounds(&backgrounds, &skills, found);
    checks::foci(&foci, &skills, found);
    checks::techniques(&techniques, found);
    checks::equipment(&armor, &weapons, &gear, &skills, found);
    checks::packages(&packages, &armor, &weapons, &gear, found);

    match about {
        Some(about) if problems.is_empty() => Ok(Content {
            title: about.title,
            notice: about.notice,
            skills: skills.entries,
            backgrounds: backgrounds.entries,
            foci: foci.entries,
            techniques: techniques.entries,
            armor: armor.entries,
            weapons: weapons.entries,
            gear: gear.entries,
            packages: packages.entries,
        }),
        _ => Err(problems),
    }
}

fn table(
    read: &impl Fn(&str) -> io::Result<String>,
    file: &'static str,
    problems: &mut Problems,
) -> Option<toml::Table> {
    let text = read(file)
        .map_err(|e| problems.add(file, None, e.to_string()))
        .ok()?;
    // The message shows the place in the file.
    text.parse()
        .map_err(|e: toml::de::Error| problems.add(file, None, e.to_string()))
        .ok()
}

fn list<T: DeserializeOwned + Entry>(
    read: &impl Fn(&str) -> io::Result<String>,
    file: &'static str,
    key: &str,
    count: Option<usize>,
    problems: &mut Problems,
) -> List<T> {
    let mut list = List {
        file,
        entries: Vec::new(),
        names: None,
    };
    let Some(mut table) = table(read, file, problems) else {
        return list;
    };
    let values = match table.remove(key) {
        Some(toml::Value::Array(values)) => values,
        Some(_) => {
            problems.add(
                file,
                None,
                format!("`{key}` isn't a list, write `[[{key}]]`"),
            );
            return list;
        }
        None => Vec::new(),
    };
    for unknown in table.keys() {
        problems.add(
            file,
            None,
            format!("unknown `{unknown}`, only `{key}` belongs here"),
        );
    }
    if let Some(count) = count
        && count != values.len()
    {
        problems.add(
            file,
            None,
            format!("{} entries, but about.toml says {count}", values.len()),
        );
    }
    let mut names = Vec::new();
    for (value, number) in values.into_iter().zip(1..) {
        let name = match value.get("name").and_then(toml::Value::as_str) {
            Some(name) => name.to_owned(),
            None => format!("entry {number}"),
        };
        match value.try_into() {
            Ok(entry) => list.entries.push(entry),
            Err(e) => problems.add(file, Some(&name), one_line(&e)),
        }
        names.push(name);
    }
    list.names = Some(names);
    list
}

fn one_line(error: &toml::de::Error) -> String {
    error.to_string().trim().replace('\n', ", ")
}
