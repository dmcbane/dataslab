//! Compares the engine with real sheets. They belong to players, so they're only on the owner's computer:
//! `make sheets`, then `make test-sheets`.
//!
//! Sheets contain mistakes. Differences that were looked into are listed in `known_differences.txt` beside
//! them, a line each; anything else fails, and so does a known difference that's gone.

use std::collections::BTreeSet;
use std::path::Path;

use dataslab_core::{
    Attributes, Bonus, Class, Discipline, Level, Load, Mix, Save, Score, SkillLevel, attack_bonus,
    carrying, maximum_effort, save,
};

fn discipline(name: &str) -> Discipline {
    match name {
        "Biopsionics" => Discipline::Biopsionics,
        "Metapsionics" => Discipline::Metapsionics,
        "Precognition" => Discipline::Precognition,
        "Telekinesis" => Discipline::Telekinesis,
        "Telepathy" => Discipline::Telepathy,
        "Teleportation" => Discipline::Teleportation,
        _ => panic!("unknown discipline {name}"),
    }
}

fn class(name: &str, skills: &[(Discipline, SkillLevel)]) -> Class {
    let own = || {
        skills
            .first()
            .expect("a partial psychic has a discipline")
            .0
    };
    match name {
        "Expert" => Class::Expert,
        "Psychic" => Class::Psychic,
        "Warrior" => Class::Warrior,
        "Expert/Warrior" => Class::Adventurer(Mix::ExpertWarrior),
        "Expert/Psychic" => Class::Adventurer(Mix::ExpertPsychic(own())),
        "Psychic/Warrior" => Class::Adventurer(Mix::PsychicWarrior(own())),
        _ => panic!("unknown class {name}"),
    }
}

#[test]
#[ignore = "needs the players' own sheets in vendor/characters/, see `make test-sheets`"]
fn real_sheets() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/characters");
    let read = |name: &str| {
        std::fs::read_to_string(folder.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
    };
    let sheets = read("sheets.tsv");
    let known: BTreeSet<String> = read("known_differences.txt")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect();

    let mut compared = 0;
    let mut found = BTreeSet::new();
    for line in sheets.lines().skip(1) {
        let cells: Vec<&str> = line.split('\t').collect();
        assert_eq!(cells.len(), 19, "{line}");
        let number = |i: usize| cells[i].parse::<i32>().unwrap();
        let attributes =
            Attributes::new(std::array::from_fn(|i| cells[3 + i].parse().unwrap())).unwrap();
        let level = Level::new(cells[1].parse().unwrap()).unwrap();
        let skills: Vec<_> = cells[14]
            .split(',')
            .filter_map(|skill| skill.split_once('='))
            .map(|(d, n)| (discipline(d), SkillLevel::new(n.parse().unwrap()).unwrap()))
            .collect();
        let class = class(cells[2], &skills);

        let mut compare = |what: &str, sheet: i32, engine: String, value: i32| {
            compared += 1;
            if sheet != value {
                found.insert(format!("{}: {what} {sheet}, engine {engine}", cells[0]));
            }
        };
        for (i, which) in [(9, Save::Physical), (10, Save::Evasion), (11, Save::Mental)] {
            let total = save(which, &attributes, level);
            compare(
                &format!("{which:?}"),
                number(i),
                total.to_string(),
                total.value(),
            );
        }
        let attack = attack_bonus(class, level);
        compare("attack", number(12), attack.to_string(), attack.value());

        let training: Vec<Bonus> = (cells[15] == "1")
            .then(|| Bonus::new("Psychic Training", 1))
            .into_iter()
            .collect();
        // Sheets of non-psychics say 0 or nothing.
        let effort = maximum_effort(class, &attributes, &skills, &training)
            .unwrap()
            .unwrap_or_default();
        let on_sheet = cells[13].parse().unwrap_or(0);
        compare("Effort", on_sheet, effort.to_string(), effort.value());

        if cells[16] != "-" {
            let load = Load {
                readied: cells[16].parse().unwrap(),
                stowed: cells[17].parse().unwrap(),
            };
            let strength = Score::new(cells[3].parse().unwrap()).unwrap();
            let move_ = carrying(strength, load)
                .level
                .metres_per_round()
                .unwrap_or(0) as i32;
            compare("move", number(18), move_.to_string(), move_);
        }
    }
    println!("{compared} numbers compared, {} differ", found.len());
    assert!(compared > 0, "sheets.tsv has no sheets");
    assert_eq!(found, known, "left: found now, right: known");
}
