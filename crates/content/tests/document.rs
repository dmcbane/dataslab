//! Sheets to print or to keep as notes. Expected numbers are worked out by hand from the book.

mod made;

use std::sync::LazyLock;

use dataslab_content::built_in;
use dataslab_core::advance::{Character, Event, Points, Start};
use dataslab_core::content::Content;
use dataslab_core::creation::{ClassChoice, Creation};
use dataslab_core::document::{Document, document};
use dataslab_core::language::Language;
use dataslab_core::play::{Action, Place, Played, act};
use dataslab_core::snapshot::{Belonging, KnownFocus, Snapshot};
use made::{of_class, scholar};
use yaml_rust2::{Yaml, YamlLoader};

static CONTENT: LazyLock<Content> =
    LazyLock::new(|| built_in().unwrap_or_else(|problems| panic!("{problems}")));

fn play(character: &mut Character, action: Action) {
    let outcome = act(character, &action, &CONTENT).unwrap();
    character.play.push(Played::Deed(outcome.deed));
}

fn hurt(points: u32) -> Action {
    Action::Hurt {
        points,
        lethal: true,
    }
}

fn plain(character: &Character) -> Document {
    document(character, &CONTENT, false, &Language::default())
}

fn named(name: &str) -> Character {
    Character::new(Creation {
        name: name.into(),
        ..scholar()
    })
}

fn properties(note: &str) -> Yaml {
    let (block, _) = (note.strip_prefix("---\n").unwrap())
        .split_once("\n---\n")
        .unwrap();
    let mut all = YamlLoader::load_from_str(block).unwrap_or_else(|e| panic!("{e}\n{block}"));
    assert_eq!(all.len(), 1);
    all.remove(0)
}

#[test]
fn everything_of_a_sheet_is_in_it() {
    let mut vela = Character::new(scholar());
    play(&mut vela, hurt(4));
    let made = plain(&vela);
    assert_eq!(made.name, "Test Scholar");
    let facts: Vec<_> = (made.facts.iter())
        .map(|fact| (fact.label.as_str(), fact.value.as_str()))
        .collect();
    assert_eq!(
        facts,
        [
            ("Class", "Warrior"),
            ("Level", "1"),
            ("Background", "Scholar"),
            ("Goal", "")
        ]
    );
    let number = |label: &str| {
        let found = made.numbers.iter().find(|number| number.label == label);
        found.unwrap_or_else(|| panic!("no {label}")).value.clone()
    };
    assert_eq!(number("Armor class").as_deref(), Some("16"));
    assert_eq!(number("Attack bonus").as_deref(), Some("+1"));
    assert_eq!(number("Evasion save").as_deref(), Some("13"));
    let trackers: Vec<_> = (made.trackers.iter())
        .map(|tracker| (tracker.label.as_str(), tracker.now, tracker.of))
        .collect();
    assert_eq!(
        trackers,
        [
            ("Hit points", Some(2), Some(6)),
            ("System Strain", Some(0), Some(13)),
            ("Credits", Some(100), None),
            ("Experience", None, Some(3)),
        ]
    );
    let rifle = &made.attacks[0];
    assert_eq!(rifle.name, "Combat Rifle");
    assert_eq!(rifle.hit.as_deref(), Some("+3"));
    assert_eq!(rifle.range.as_deref(), Some("100/300 m"));
    assert_eq!(rifle.magazine, Some(30));
    assert_eq!(rifle.modes, ["burst"]);
    let places: Vec<_> = made.gear.iter().map(|pile| pile.place).collect();
    assert_eq!(places, [Place::Readied, Place::Stowed]);
    assert!(made.load.unwrap().starts_with("Readied 5 of 5"));
}

/// Nothing of it is known, and none of it fails.
#[test]
fn an_unfinished_character_has_blanks() {
    let made = plain(&Character::default());
    assert_eq!(made.name, "Unnamed character");
    assert!(made.numbers.iter().all(|number| number.value.is_none()));
    assert!(made.trackers.iter().all(|tracker| tracker.now.is_none()));
    let note = made.to_markdown(&Language::default());
    let all = properties(&note);
    assert_eq!(all["ac"], Yaml::Null);
    assert_eq!(all["class"], Yaml::Null);
}

/// What armor stops depends on its kind, and not only on its armor class.
#[test]
fn armor_and_class_abilities() {
    let item = |name: &str, place| Belonging {
        name: name.into(),
        called: None,
        count: 1,
        place: Some(place),
    };
    let made = plain(&Character::new(Snapshot {
        name: "Test".into(),
        class: Some(ClassChoice::ExpertWarrior),
        level: 1,
        scores: [10; 6].map(Some),
        items: vec![
            item("Woven Body Armor", Place::Readied),
            item("Shield", Place::Stowed),
            item("Compad", Place::Stowed),
        ],
        ..Snapshot::default()
    }));
    let armor: Vec<_> = (made.armor.iter())
        .map(|row| {
            (
                row.name.as_str(),
                row.armor_class.as_str(),
                row.place.as_str(),
            )
        })
        .collect();
    assert_eq!(
        armor,
        [
            ("Woven Body Armor", "15", "Readied"),
            ("Shield", "13, or +1", "Stowed")
        ]
    );
    assert_eq!(made.armor[0].protection, "Modern");
    assert!(made.armor[1].protection.starts_with("Primitive"));
    // An Adventurer has neither class's own ability, only what the partial classes gain.
    assert!(made.abilities.is_empty());
    let note = made.to_markdown(&Language::default());
    assert!(
        note.contains("| Woven Body Armor | 15 | Modern | Readied |"),
        "{note}"
    );

    let warrior = plain(&Character::new(scholar()));
    assert_eq!(warrior.abilities.len(), 1);
    assert!(
        warrior
            .to_markdown(&Language::default())
            .contains(&format!("- {}\n", warrior.abilities[0]))
    );
}

#[test]
fn psychics_have_effort_and_techniques() {
    let made = plain(&Character::new(of_class(ClassChoice::Psychic)));
    let effort = (made.trackers.iter()).find(|tracker| tracker.label == "Effort");
    assert!(effort.unwrap().now.is_some());
    assert!(!made.techniques.is_empty());
    assert!(made.techniques.iter().all(|entry| entry.text.is_empty()));
    assert_eq!(made.notice, None);
}

/// A core technique is told up to the skill's level, and foci up to theirs.
#[test]
fn the_rules_text_goes_as_far_as_the_character() {
    let made = Character::new(Snapshot {
        name: "Test".into(),
        class: Some(ClassChoice::Psychic),
        level: 3,
        scores: [10; 6].map(Some),
        boosts: Some(0),
        background: Some("Soldier".into()),
        skills: [("Telepathy".to_owned(), 2)].into(),
        foci: vec![KnownFocus {
            name: "Alert".into(),
            level: 1,
            skill: None,
        }],
        techniques: vec!["Facile Mind".into()],
        hit_points: Some(9),
        ..Snapshot::default()
    });
    let whole = document(&made, &CONTENT, true, &Language::default());
    assert!(whole.notice.as_ref().unwrap().contains("Kevin Crawford"));
    let read = |entry: &dataslab_core::document::Entry| {
        let pieces = entry.text.iter().flatten();
        pieces.map(|piece| piece.text.as_str()).collect::<String>()
    };
    let core = (whole.techniques.iter())
        .find(|entry| entry.about.as_deref() == Some("Telepathy, core technique"))
        .unwrap();
    let text = read(core);
    assert!(text.contains("Level-2: ") && !text.contains("Level-3: "));
    let alert = CONTENT.foci.iter().find(|f| f.name == "Alert").unwrap();
    assert_eq!(whole.foci[0].title, "Alert 1");
    assert_eq!(whole.foci[0].text.len(), 1);
    assert!(
        alert.levels[0]
            .text
            .starts_with(&whole.foci[0].text[0][0].text)
    );
    let note = whole.to_markdown(&Language::default());
    assert!(note.contains("\n> [!abstract]- Alert 1\n> "), "{note}");
    assert!(note.contains("Kevin Crawford"));
}

#[test]
fn what_is_left_to_spend_and_the_notes() {
    let snapshot = Snapshot {
        name: "Test".into(),
        notes: "- Born on a ship\n# 3 cats | 1 [[dog]]".into(),
        unspent: Some(Points {
            general: 2,
            ..Points::default()
        }),
        items: vec![Belonging {
            name: "Coin | of <luck>\nand more".into(),
            called: None,
            count: 2,
            place: None,
        }],
        ..Snapshot::default()
    };
    let made = plain(&Character::new(Start::Snapshot(snapshot)));
    assert_eq!(made.points, ["2 for anything"]);
    let note = made.to_markdown(&Language::default());
    assert!(
        note.contains("\n\\- Born on a ship  \n\\# 3 cats \\| 1 \\[\\[dog\\]\\]\n"),
        "{note}"
    );
    assert!(
        note.contains("2 × Coin \\| of \\<luck\\> and more"),
        "{note}"
    );
}

#[test]
fn a_note_begins_with_what_is_looked_up_most() {
    let mut vela = named("Vela");
    play(&mut vela, hurt(4));
    let note = plain(&vela).to_markdown(&Language::default());
    assert!(
        note.contains("\n**AC: 16 | HP: 2/6 | Attack: +3 (Combat Rifle)**\n"),
        "{note}"
    );
    let all = properties(&note);
    assert_eq!(all["name"].as_str(), Some("Vela"));
    assert_eq!(all["class"].as_str(), Some("Warrior"));
    for (key, value) in [
        ("level", 1),
        ("ac", 16),
        ("hp", 2),
        ("hp_max", 6),
        ("attack_bonus", 1),
        ("strain", 0),
        ("strain_max", 13),
        ("credits", 100),
    ] {
        assert_eq!(all[key].as_i64(), Some(value), "{key}");
    }
    // No powers.
    assert_eq!(all["effort"], Yaml::Null);
}

#[test]
fn any_name_is_a_property() {
    for name in [
        "a: b # c",
        "\"quoted\" 'x'",
        "- x",
        "null",
        "12",
        "{[&*!|>%@`",
        "back\\slash",
        "two\nlines\ttab",
        "--- x",
        "nel\u{85}ls\u{2028}x\u{1}",
        "ünïcode 名",
    ] {
        let note = plain(&named(name)).to_markdown(&Language::default());
        assert_eq!(properties(&note)["name"].as_str(), Some(name), "{note}");
    }
}

/// What's written by hand around the sheet stays.
#[test]
fn a_note_is_brought_up_to_date() {
    let mut vela = named("Vela");
    let first = plain(&vela).to_markdown(&Language::default());
    let edited = format!(
        "{}\n## Session 3\n\nMet hp: 3 pirates.\n",
        first
            .replacen("---\n", "---\ntags:\n  - pc\nhp_note: mine\n", 1)
            .replacen("\n---\n", "\naliases: [V]\n---\nAbove the sheet.\n", 1)
    );
    play(&mut vela, hurt(4));
    let now = plain(&vela);
    let updated = now.update(&edited, &Language::default()).unwrap();
    let all = properties(&updated);
    assert_eq!(all["hp"].as_i64(), Some(2));
    assert_eq!(all["tags"][0].as_str(), Some("pc"));
    assert_eq!(all["hp_note"].as_str(), Some("mine"));
    assert_eq!(all["aliases"][0].as_str(), Some("V"));
    assert!(updated.contains("\n---\nAbove the sheet.\n"));
    assert!(updated.ends_with("\n## Session 3\n\nMet hp: 3 pirates.\n"));
    assert!(updated.contains("HP: 2/6") && !updated.contains("HP: 6/6"));
    // Doing it again changes nothing.
    assert_eq!(now.update(&updated, &Language::default()).unwrap(), updated);
    assert_eq!(
        now.update(&now.to_markdown(&Language::default()), &Language::default())
            .unwrap(),
        now.to_markdown(&Language::default())
    );
}

#[test]
fn a_note_keeps_its_line_ends() {
    let vela = plain(&named("Vela"));
    let windows = vela.to_markdown(&Language::default()).replace('\n', "\r\n") + "Mine.\r\n";
    assert_eq!(
        vela.update(&windows, &Language::default()).unwrap(),
        windows
    );
}

/// Obsidian writes long or several values over several lines.
#[test]
fn a_property_of_several_lines_is_replaced_whole() {
    let vela = plain(&named("Vela"));
    let note = (vela.to_markdown(&Language::default())).replacen(
        "name: \"Vela\"\n",
        "name: >-\n  Old\n\n  name\ncolor: red\n",
        1,
    );
    let updated = vela.update(&note, &Language::default()).unwrap();
    assert!(
        updated.starts_with("---\nname: \"Vela\"\ncolor: red\n"),
        "{updated}"
    );
}

#[test]
fn a_note_without_properties_gets_none() {
    let vela = plain(&named("Vela"));
    let note = vela.to_markdown(&Language::default());
    let (_, body) = note[4..].split_once("\n---\n").unwrap();
    assert_eq!(vela.update(body, &Language::default()).unwrap(), body);
}

#[test]
fn other_files_are_left_alone() {
    let vela = plain(&named("Vela"));
    let note = vela.to_markdown(&Language::default());
    let broken = note.replace("<!-- dataslab:end -->", "");
    for other in ["", "# My notes\n", &broken, &format!("{note}{note}")] {
        assert!(vela.update(other, &Language::default()).is_err(), "{other}");
    }
}

/// A name can't end the sheet early.
#[test]
fn marks_in_a_name_are_only_text() {
    let odd = plain(&named("<!-- dataslab:end -->"));
    let note = odd.to_markdown(&Language::default());
    assert_eq!(odd.update(&note, &Language::default()).unwrap(), note);
}

#[test]
fn undone_levels_and_deeds_are_not_in_it() {
    let mut vela = named("Vela");
    let before = plain(&vela);
    play(&mut vela, hurt(2));
    vela.play.push(Played::Undo);
    vela.events.push(Event::Undo);
    assert_eq!(plain(&vela), before);
}
