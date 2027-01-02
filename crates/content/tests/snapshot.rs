//! Characters that start from a sheet without a history. Expected numbers are worked out by hand from the book.

mod made;

use std::collections::BTreeMap;
use std::sync::LazyLock;

use dataslab_content::built_in;
use dataslab_core::Attribute;
use dataslab_core::advance::{
    Character, Event, Gain, Points, Start, What, career, obstacles, preview,
};
use dataslab_core::content::Content;
use dataslab_core::creation::{ClassChoice, FocusChoice, Status, StepReport};
use dataslab_core::snapshot::{Area, Belonging, KnownFocus, Snapshot, inspect};

static CONTENT: LazyLock<Content> =
    LazyLock::new(|| built_in().unwrap_or_else(|problems| panic!("{problems}")));

fn known(name: &str, level: u8) -> KnownFocus {
    KnownFocus {
        name: name.into(),
        level,
        skill: None,
    }
}

/// Level 3, and complete.
fn medium() -> Snapshot {
    Snapshot {
        name: "Test Medium".into(),
        level: 3,
        background: Some("Criminal".into()),
        class: Some(ClassChoice::PsychicWarrior),
        scores: [10, 12, 14, 13, 14, 9].map(Some),
        boosts: Some(1),
        unspent: Some(Points {
            general: 1,
            ..Points::default()
        }),
        skills: [("Notice", 1), ("Stab", 0), ("Telepathy", 1)]
            .map(|(name, level)| (name.to_owned(), level))
            .into(),
        foci: vec![known("Alert", 1), known("Psychic Training", 1)],
        techniques: vec!["Facile Mind".into()],
        hit_points: Some(20),
        items: vec![
            Belonging {
                name: "Secure Clothing".into(),
                called: None,
                count: 1,
                place: None,
            },
            Belonging {
                name: "Small advanced weapon".into(),
                called: Some("Lucky knife".into()),
                count: 1,
                place: None,
            },
            Belonging {
                name: "Lucky coin".into(),
                called: None,
                count: 2,
                place: None,
            },
        ],
        credits: Some(75),
        ..Snapshot::default()
    }
}

/// Level 4 without anything that changes hit points.
fn clerk() -> Snapshot {
    Snapshot {
        name: "Test Clerk".into(),
        level: 4,
        class: Some(ClassChoice::Expert),
        scores: [Some(10); 6],
        boosts: Some(0),
        unspent: Some(Points::default()),
        skills: [("Talk".to_owned(), 0)].into(),
        hit_points: Some(12),
        ..Snapshot::default()
    }
}

fn character(snapshot: Snapshot) -> Character {
    Character {
        start: Start::Snapshot(snapshot),
        events: Vec::new(),
        play: Vec::new(),
    }
}

fn level_up(dice: &[u8], gains: Vec<Gain>) -> Event {
    Event::LevelUp {
        dice: dice.iter().copied().map(Some).collect(),
        gains,
        accepted: BTreeMap::new(),
    }
}

fn gain(what: What) -> Gain {
    Gain {
        what,
        picks: BTreeMap::new(),
    }
}

fn focus(name: &str) -> Gain {
    gain(What::Focus(FocusChoice {
        name: name.into(),
        again: false,
    }))
}

fn area(steps: &[StepReport<Area>], area: Area) -> &StepReport<Area> {
    steps.iter().find(|report| report.step == area).unwrap()
}

fn texts(snapshot: &Snapshot, of: Area) -> Vec<String> {
    let steps = inspect(snapshot, &CONTENT);
    let notes = area(&steps, of).notes.iter();
    notes.map(|note| note.text.to_string()).collect()
}

#[test]
fn a_snapshot_gives_a_whole_sheet() {
    let now = career(&character(medium()), &CONTENT);
    let value = |total: &Option<dataslab_core::Total>| total.as_ref().unwrap().value();
    assert_eq!(now.level, 3);
    assert_eq!(value(&now.sheet.physical), 12); // 16 - 3 - 1
    assert_eq!(value(&now.sheet.evasion), 13); // 16 - 3
    assert_eq!(value(&now.sheet.mental), 12); // 16 - 3 - 1
    assert_eq!(value(&now.sheet.attack_bonus), 2); // 3 / 2 + 1
    assert_eq!(value(&now.sheet.effort), 4); // 1 + Telepathy 1 + Wisdom 1 + Psychic Training 1
    assert_eq!(value(&now.sheet.hit_points), 20);
    assert_eq!(value(&now.sheet.armor_class), 13);
    assert_eq!(now.sheet.credits, Some(75));
    // The core technique comes with the discipline.
    assert_eq!(
        now.sheet.techniques,
        ["Facile Mind", "Telepathic Contact"].map(String::from)
    );
    let items: Vec<_> = (now.sheet.items.iter())
        .map(|item| (item.name.as_str(), item.count))
        .collect();
    assert_eq!(
        items,
        [
            ("Secure Clothing", 1),
            ("Lucky knife", 1),
            ("Lucky coin", 2)
        ]
    );
    // 2 for the attack bonus, 0 for Stab-0 and 0 for Dexterity 12.
    assert_eq!(now.sheet.attacks[0].name, "Lucky knife");
    assert_eq!(value(&now.sheet.attacks[0].hit), 2);
    assert_eq!(now.points.general, 1);
    assert_eq!(now.next_level_at, 12);
    assert!(!now.locked);
    assert!(now.history.is_empty());
}

#[test]
fn hit_points_go_on_from_the_sheet() {
    let hit_points = |snapshot: Snapshot, event: &Event| {
        let sheet = preview(&character(snapshot), event, &CONTENT).sheet;
        sheet.hit_points.unwrap().value()
    };
    // 4 dice, each with 1 from Constitution and 2 from the class.
    assert_eq!(hit_points(medium(), &level_up(&[6; 4], vec![])), 36);
    // 16 is no more than 20.
    assert_eq!(hit_points(medium(), &level_up(&[1; 4], vec![])), 21);
    // Die Hard counts for the earlier levels as well: 12 + 8 before, 5 + 10 now.
    let tough = level_up(&[1; 5], vec![focus("Die Hard")]);
    assert_eq!(hit_points(clerk(), &tough), 21);
    // Here the sheet's 12 have it already, and 15 is more.
    let mut hardened = clerk();
    hardened.foci = vec![known("Die Hard", 1)];
    assert_eq!(
        hit_points(hardened, &level_up(&[1; 5], vec![focus("Ironhide")])),
        15
    );
}

#[test]
fn levels_follow_a_snapshot_and_can_be_undone() {
    let mut vela = character(medium());
    let before = career(&vela, &CONTENT);
    let event = level_up(&[3; 4], vec![gain(What::Attribute(Attribute::Wisdom))]);
    assert_eq!(obstacles(&vela, &event, &CONTENT), [""; 0]);
    vela.events.push(event);
    let after = career(&vela, &CONTENT);
    assert_eq!(after.level, 4);
    assert!(after.locked);
    // 1 left over and 2 for the level, less 2 as it's the second time an attribute rises.
    assert_eq!(after.points.general, 1);
    assert_eq!(after.points.psychic, 1);
    vela.events.push(Event::Undo);
    let undone = career(&vela, &CONTENT);
    assert_eq!(undone.sheet, before.sheet);
    assert_eq!(undone.points, before.points);
}

#[test]
fn what_the_sheet_does_not_say_is_asked_for() {
    let mut snapshot = medium();
    snapshot.boosts = None;
    snapshot.unspent = None;
    assert_eq!(
        texts(&snapshot, Area::Attributes),
        ["How often were attributes raised with skill points?"]
    );
    assert_eq!(
        texts(&snapshot, Area::Skills),
        ["How many skill points are left to spend?"]
    );
    let against = obstacles(
        &character(snapshot.clone()),
        &level_up(&[3; 4], vec![]),
        &CONTENT,
    );
    assert_eq!(against.len(), 2);
    assert!(
        against[0].starts_with("The sheet isn't complete. "),
        "{against:?}"
    );

    // Nobody has gained any points at level 1.
    snapshot.level = 1;
    assert_eq!(texts(&snapshot, Area::Attributes), [""; 0]);
    assert_eq!(texts(&snapshot, Area::Skills), [""; 0]);
}

#[test]
fn an_empty_snapshot_says_what_is_missing() {
    let steps = inspect(&Snapshot::default(), &CONTENT);
    let missing: Vec<Area> = (steps.iter())
        .filter(|step| !matches!(step.status, Status::Done | Status::Optional))
        .map(|step| step.step)
        .collect();
    assert_eq!(missing, [Area::Identity, Area::Attributes, Area::HitPoints]);
    let now = career(&character(Snapshot::default()), &CONTENT);
    assert_eq!(now.sheet.hit_points, None);
}

#[test]
fn a_complete_snapshot_has_nothing_open() {
    let steps = inspect(&medium(), &CONTENT);
    let open: Vec<_> = (steps.iter())
        .filter(|step| !matches!(step.status, Status::Done | Status::Optional))
        .collect();
    assert!(open.is_empty(), "{open:?}");
}

#[test]
fn a_focus_for_one_of_several_skills_needs_to_know_which() {
    let mut snapshot = clerk();
    snapshot.foci = vec![known("Specialist", 1)];
    let question = "Specialist: which skill is it for?";
    assert_eq!(texts(&snapshot, Area::Foci), [question]);
    snapshot.foci[0].skill = Some("Talk".into());
    assert_eq!(texts(&snapshot, Area::Foci), [""; 0]);
    snapshot.foci[0].skill = Some("Stab".into());
    assert_eq!(
        texts(&snapshot, Area::Foci),
        ["Specialist: Stab can't be chosen here"]
    );

    // A psychic has several disciplines, a partial one doesn't.
    let mut psychic = medium();
    assert_eq!(texts(&psychic, Area::Foci), [""; 0]);
    psychic.class = Some(ClassChoice::Psychic);
    psychic.skills.insert("Teleportation".into(), 0);
    assert_eq!(
        texts(&psychic, Area::Foci),
        ["Psychic Training: which skill is it for?"]
    );
}

#[test]
fn what_makes_no_sense_has_to_be_corrected() {
    let mut snapshot = medium();
    snapshot.level = 0;
    snapshot.scores[0] = Some(30);
    snapshot.skills.insert("Juggling".into(), 1);
    snapshot.skills.insert("Stab".into(), 7);
    snapshot.skills.insert("Precognition".into(), 0);
    snapshot.foci.push(known("Juggler", 1));
    snapshot.foci.push(known("Ironhide", 3));
    snapshot.techniques.push("Juggling".into());
    assert_eq!(
        texts(&snapshot, Area::Identity),
        ["Which level is the character?"]
    );
    assert_eq!(
        texts(&snapshot, Area::Attributes),
        ["Strength can't be 30, scores go from 3 to 18"]
    );
    assert_eq!(
        texts(&snapshot, Area::Skills),
        [
            "There's no skill called Juggling",
            "Stab can't be at level 7, skills go from 0 to 4",
        ]
    );
    assert_eq!(
        texts(&snapshot, Area::Foci),
        [
            "There's no focus called Juggler",
            "Ironhide can't be at level 3"
        ]
    );
    assert_eq!(
        texts(&snapshot, Area::Powers),
        [
            "A partial psychic has one discipline, not 2",
            "There's no technique called Juggling",
        ]
    );
    // And it still gives a sheet.
    career(&character(snapshot), &CONTENT);
}

#[test]
fn what_is_only_odd_gets_a_remark() {
    let mut snapshot = clerk();
    snapshot.background = Some("Lighthouse keeper".into());
    snapshot.boosts = Some(4);
    snapshot.skills.insert("Talk".into(), 3);
    snapshot.hit_points = Some(25);
    snapshot.techniques.push("Facile Mind".into());
    snapshot.items.push(Belonging {
        name: "Lucky coin".into(),
        called: None,
        count: 1,
        place: None,
    });
    let expected: [(Area, &[&str]); 6] = [
        (
            Area::Identity,
            &["Lighthouse keeper isn't a background of the book"],
        ),
        (
            Area::Attributes,
            &["Raising attributes for time 4 needs character level 6"],
        ),
        (Area::Skills, &["Talk-3 needs character level 6"]),
        // 4 dice of 1 to 6.
        (
            Area::HitPoints,
            &["By the book, they're from 4 to 24 at this level"],
        ),
        (Area::Powers, &["Facile Mind needs Telepathy-1"]),
        (Area::Equipment, &["The rules don't know Lucky coin"]),
    ];
    let steps = inspect(&snapshot, &CONTENT);
    for (of, notes) in expected {
        assert_eq!(texts(&snapshot, of), notes);
        assert_eq!(area(&steps, of).status, Status::Done, "{of:?}");
    }
    let event = level_up(&[6; 5], vec![focus("Alert")]);
    assert_eq!(obstacles(&character(snapshot), &event, &CONTENT), [""; 0]);
}

#[test]
fn a_wild_talent_is_known_by_its_technique() {
    let mut snapshot = clerk();
    snapshot.foci = vec![known("Wild Psychic Talent", 1)];
    assert_eq!(
        texts(&snapshot, Area::Powers),
        ["Wild Psychic Talent 1 gives 1 technique, and there are none"]
    );
    snapshot.techniques = vec!["Telepathic Contact".into()];
    assert_eq!(texts(&snapshot, Area::Powers), [""; 0]);
    // The second level may build on the first: Transmit Thought doesn't stand alone.
    let gains = Gain {
        what: What::Focus(FocusChoice {
            name: "Wild Psychic Talent".into(),
            again: false,
        }),
        picks: [
            ("discipline".to_owned(), "Telepathy".to_owned()),
            (
                "ability/Telepathy".to_owned(),
                "Transmit Thought".to_owned(),
            ),
        ]
        .into(),
    };
    let event = level_up(&[6; 5], vec![gains]);
    assert_eq!(obstacles(&character(snapshot), &event, &CONTENT), [""; 0]);
}

#[test]
fn only_name_goal_and_notes_do_not_matter_to_the_rules() {
    let start = Start::Snapshot(medium());
    let mut renamed = medium();
    renamed.name = "Another".into();
    renamed.goal = "A goal".into();
    renamed.notes = "A note".into();
    assert!(start.has_same_choices(&Start::Snapshot(renamed)));
    let mut changed = medium();
    changed.hit_points = Some(21);
    assert!(!start.has_same_choices(&Start::Snapshot(changed)));
    let creation = Start::Creation(made::of_class(ClassChoice::PsychicWarrior));
    assert!(!start.has_same_choices(&creation));
}

/// Nobody plays at that level, but anybody can type it.
#[test]
fn the_highest_number_for_a_level_is_no_trouble() {
    let highest = Snapshot {
        level: u8::MAX,
        ..medium()
    };
    inspect(&highest, &CONTENT);
    let character = character(highest);
    assert_eq!(career(&character, &CONTENT).level, u8::MAX);
    let after = preview(&character, &level_up(&[], vec![]), &CONTENT);
    assert!(!after.ready);
}
