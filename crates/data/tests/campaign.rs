//! Campaign files on disk. Each test closes the file and opens it again where that matters.

#[path = "../../content/tests/made/mod.rs"]
mod made;

use std::path::PathBuf;

use dataslab_content::built_in;
use dataslab_core::advance::{Character, Event, Gain, Points, Start, What, career, obstacles};
use dataslab_core::creation::{ClassChoice, Creation, Equipment, Status, Step, review};
use dataslab_core::play::{Action, Place, Played, Until, act, playing};
use dataslab_core::snapshot::{Belonging, KnownFocus, Snapshot};
use dataslab_data::{Campaign, Error, Stored};
use made::{focus, of_class, scholar};
use rusqlite::Connection;
use tempfile::TempDir;

fn place() -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("test.slab");
    (folder, path)
}

#[track_caller]
fn creation_of(stored: &Stored) -> Creation {
    match &stored.character.as_ref().unwrap().start {
        Start::Creation(creation) => creation.clone(),
        Start::Snapshot(_) => panic!("it's a snapshot"),
    }
}

/// Changes a campaign file behind the app's back.
fn tamper(path: &PathBuf, sql: &str) {
    Connection::open(path).unwrap().execute_batch(sql).unwrap();
}

#[test]
fn every_class_is_the_same_after_reopening() {
    let content = built_in().unwrap();
    for class in [
        ClassChoice::Expert,
        ClassChoice::Psychic,
        ClassChoice::Warrior,
        ClassChoice::ExpertPsychic,
        ClassChoice::ExpertWarrior,
        ClassChoice::PsychicWarrior,
    ] {
        let (_folder, path) = place();
        let made = of_class(class);
        let campaign = Campaign::create(&path, "Test").unwrap();
        let id = campaign.add(made.clone()).unwrap().id;
        campaign.close().unwrap();

        let campaign = Campaign::open(&path).unwrap();
        let stored = creation_of(&campaign.character(id).unwrap());
        assert_eq!(stored, made, "{class:?}");
        assert_eq!(review(&stored, &content), review(&made, &content));
    }
}

#[test]
fn unfinished_and_allowed_characters_are_kept() {
    let content = built_in().unwrap();
    let (_folder, path) = place();
    let mut allowed = scholar();
    allowed.foci.warrior = focus("Hacker");
    let notes = review(&allowed, &content).steps;
    let foci = notes.iter().find(|s| s.step == Step::Foci).unwrap();
    let key = foci.notes[0].key.clone().unwrap();
    allowed.accepted.insert(key, "Fights with drones".into());
    let unfinished = Creation {
        name: "Só \"half\" made'); --".into(),
        class: Some(ClassChoice::PsychicWarrior),
        ..Creation::default()
    };

    let campaign = Campaign::create(&path, "Test").unwrap();
    campaign.add(allowed.clone()).unwrap();
    campaign.add(unfinished.clone()).unwrap();
    campaign.close().unwrap();

    let all = Campaign::open(&path).unwrap().characters().unwrap();
    let all: Vec<_> = all.into_iter().map(|s| creation_of(&s)).collect();
    assert_eq!(all, [allowed, unfinished]);
    let steps = review(&all[0], &content).steps;
    let foci = steps.iter().find(|s| s.step == Step::Foci).unwrap();
    assert_eq!(foci.status, Status::Allowed);
}

#[test]
fn the_name_is_kept() {
    let (_folder, path) = place();
    Campaign::create(&path, "Long Haul").unwrap();
    assert_eq!(Campaign::open(&path).unwrap().name().unwrap(), "Long Haul");
}

#[test]
fn a_new_name_is_kept_and_changes_nothing_else() {
    let (_folder, path) = place();
    let campaign = Campaign::create(&path, "Before").unwrap();
    let added = campaign.add(of_class(ClassChoice::Expert)).unwrap();
    campaign.rename("After").unwrap();
    campaign.close().unwrap();
    let campaign = Campaign::open(&path).unwrap();
    assert_eq!(campaign.name().unwrap(), "After");
    assert_eq!(campaign.characters().unwrap(), [added]);
}

#[test]
fn a_new_campaign_overwrites_nothing() {
    let (_folder, path) = place();
    std::fs::write(&path, "my notes").unwrap();
    let error = Campaign::create(&path, "Test").err().unwrap();
    assert!(matches!(error, Error::Exists(_)), "{error}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "my notes");
}

#[test]
fn opening_makes_no_file() {
    let (_folder, path) = place();
    let error = Campaign::open(&path).err().unwrap();
    assert!(matches!(error, Error::Missing(_)), "{error}");
    assert!(!path.exists());
}

#[test]
fn other_files_are_refused() {
    let (_folder, path) = place();
    for bytes in [&b""[..], b"my notes, which are longer than a header"] {
        std::fs::write(&path, bytes).unwrap();
        let error = Campaign::open(&path).err().unwrap();
        assert!(matches!(error, Error::NotACampaign(_)), "{error}");
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
    std::fs::remove_file(&path).unwrap();
    tamper(&path, "CREATE TABLE characters (id INTEGER)");
    let error = Campaign::open(&path).err().unwrap();
    assert!(matches!(error, Error::NotACampaign(_)), "{error}");
}

#[test]
fn a_newer_campaign_is_refused() {
    let (_folder, path) = place();
    Campaign::create(&path, "Test").unwrap();
    tamper(&path, "PRAGMA user_version = 4");
    let error = Campaign::open(&path).err().unwrap();
    assert!(matches!(error, Error::Newer), "{error}");
}

/// Triggers in the file would run on our own statements.
#[test]
fn a_changed_schema_is_refused() {
    for sql in [
        "CREATE TRIGGER t AFTER UPDATE ON characters BEGIN DELETE FROM characters; END",
        "CREATE VIEW v AS SELECT 1",
        "ALTER TABLE characters ADD COLUMN extra TEXT",
        "DROP TABLE campaign",
        "DROP TABLE events",
        "DROP TABLE play",
        "CREATE TRIGGER t AFTER INSERT ON events BEGIN DELETE FROM characters; END",
    ] {
        let (_folder, path) = place();
        Campaign::create(&path, "Test").unwrap();
        tamper(&path, sql);
        let error = Campaign::open(&path).err().unwrap();
        assert!(matches!(error, Error::OtherSchema), "{sql}: {error}");
    }
}

#[test]
fn saving_replaces_one_character() {
    let (_folder, path) = place();
    let campaign = Campaign::create(&path, "Test").unwrap();
    let first = campaign.add(scholar()).unwrap();
    let other = campaign.add(scholar()).unwrap();
    let mut changed = scholar();
    changed.name = "Renamed".into();
    let revision = campaign
        .save(first.id, first.revision, changed.clone())
        .unwrap();
    assert_ne!(revision, first.revision);
    let stored = campaign.character(first.id).unwrap();
    assert_eq!(stored.revision, revision);
    assert_eq!(creation_of(&stored), changed);
    assert_eq!(campaign.character(other.id).unwrap(), other);
}

/// Two windows can have the same file open.
#[test]
fn a_change_from_elsewhere_is_not_overwritten() {
    let (_folder, path) = place();
    let here = Campaign::create(&path, "Test").unwrap();
    let stored = here.add(scholar()).unwrap();
    let there = Campaign::open(&path).unwrap();
    let mut changed = scholar();
    changed.name = "From there".into();
    there
        .save(stored.id, stored.revision, changed.clone())
        .unwrap();

    let error = here.save(stored.id, stored.revision, scholar());
    assert!(matches!(error, Err(Error::ChangedElsewhere)), "{error:?}");
    let error = here.delete(stored.id, stored.revision);
    assert!(matches!(error, Err(Error::ChangedElsewhere)), "{error:?}");
    let kept = creation_of(&here.character(stored.id).unwrap());
    assert_eq!(kept.name, "From there");
}

#[test]
fn a_deleted_character_is_gone() {
    let (_folder, path) = place();
    let campaign = Campaign::create(&path, "Test").unwrap();
    let stored = campaign.add(scholar()).unwrap();
    campaign.delete(stored.id, stored.revision).unwrap();
    assert_eq!(campaign.characters().unwrap(), []);
    for error in [
        campaign.character(stored.id).map(|_| ()),
        campaign.delete(stored.id, stored.revision),
        (campaign.save(stored.id, stored.revision, scholar())).map(|_| ()),
    ] {
        assert!(matches!(error, Err(Error::NoCharacter)), "{error:?}");
    }
    // A late save must not hit another character.
    assert_ne!(campaign.add(scholar()).unwrap().id, stored.id);
}

/// One character that can't be read doesn't hide the others, and isn't overwritten.
#[test]
fn unreadable_characters_are_reported() {
    for (sql, reason) in [
        ("UPDATE characters SET format = 3 WHERE id = 1", "newer"),
        (
            "UPDATE characters SET creation = '{\"luck\": 7}' WHERE id = 1",
            "luck",
        ),
        ("UPDATE events SET format = 3 WHERE character = 1", "newer"),
        (
            "UPDATE events SET event = '{\"party\": 7}' WHERE character = 1",
            "party",
        ),
        // Leaving one out would change everything after it.
        ("DELETE FROM events WHERE number = 1", "event 1"),
        ("UPDATE play SET format = 3 WHERE character = 1", "newer"),
        (
            "UPDATE play SET deed = '{\"party\": 7}' WHERE character = 1",
            "party",
        ),
        ("DELETE FROM play WHERE number = 1", "deed 1"),
    ] {
        let (_folder, path) = place();
        let campaign = Campaign::create(&path, "Test").unwrap();
        let broken = campaign.add(scholar()).unwrap();
        campaign.add(scholar()).unwrap();
        let revision = campaign.append(1, 1, &level_2(3)).unwrap();
        let revision = campaign.append(1, revision, &Event::Undo).unwrap();
        let revision = campaign.play(1, revision, &hurt(1)).unwrap();
        campaign.play(1, revision, &Played::Undo).unwrap();
        campaign.close().unwrap();
        tamper(&path, sql);

        let campaign = Campaign::open(&path).unwrap();
        let all = campaign.characters().unwrap();
        let problem = all[0].character.as_ref().unwrap_err();
        assert!(problem.contains(reason), "{problem}");
        assert!(all[1].character.is_ok());
        let error = campaign.save(broken.id, broken.revision, scholar());
        assert!(matches!(error, Err(Error::Unreadable(_))), "{error:?}");
    }
}

fn level_2(die: u8) -> Event {
    Event::LevelUp {
        dice: vec![Some(die); 2],
        gains: vec![Gain {
            what: What::Focus(focus("Alert").unwrap()),
            ..Gain::default()
        }],
        accepted: [("key".into(), "Só \"said\" the GM'); --".into())].into(),
    }
}

/// The step's promise: undoing brings back the exact state, also after the file was closed.
#[test]
fn undoing_works_after_reopening() {
    let content = built_in().unwrap();
    let (_folder, path) = place();
    let campaign = Campaign::create(&path, "Test").unwrap();
    let made = campaign.add(scholar()).unwrap();
    campaign
        .append(made.id, made.revision, &level_2(6))
        .unwrap();
    campaign.close().unwrap();

    let campaign = Campaign::open(&path).unwrap();
    let at_2 = campaign.character(made.id).unwrap();
    let before = at_2.character.clone().unwrap();
    assert_eq!(before.events, [level_2(6)]);
    let training = Event::Training {
        gains: vec![Gain {
            what: What::Skill("Stab".into()),
            ..Gain::default()
        }],
        accepted: Default::default(),
    };
    let revision = campaign.append(made.id, at_2.revision, &training).unwrap();
    campaign.close().unwrap();

    let campaign = Campaign::open(&path).unwrap();
    let trained = campaign.character(made.id).unwrap();
    assert_eq!(trained.revision, revision);
    let (was, is) = (
        career(&before, &content),
        career(&trained.character.unwrap(), &content),
    );
    assert_ne!(was.sheet, is.sheet);
    let revision = campaign.append(made.id, revision, &Event::Undo).unwrap();
    campaign.close().unwrap();

    let campaign = Campaign::open(&path).unwrap();
    let undone = campaign.character(made.id).unwrap().character.unwrap();
    let again = career(&undone, &content);
    assert_eq!((&again.sheet, &again.points), (&was.sheet, &was.points));
    // Nothing was deleted.
    assert_eq!(undone.events, [level_2(6), training, Event::Undo]);
    campaign.append(made.id, revision, &Event::Undo).unwrap();
    let start = campaign.character(made.id).unwrap().character.unwrap();
    assert_eq!(
        career(&start, &content).sheet,
        review(&scholar(), &content).sheet
    );
}

#[test]
fn an_event_needs_the_last_revision() {
    let (_folder, path) = place();
    let here = Campaign::create(&path, "Test").unwrap();
    let stored = here.add(scholar()).unwrap();
    let there = Campaign::open(&path).unwrap();
    there
        .append(stored.id, stored.revision, &level_2(1))
        .unwrap();
    let error = here.append(stored.id, stored.revision, &level_2(6));
    assert!(matches!(error, Err(Error::ChangedElsewhere)), "{error:?}");
    let error = here.delete(stored.id, stored.revision);
    assert!(matches!(error, Err(Error::ChangedElsewhere)), "{error:?}");
    let kept = here.character(stored.id).unwrap();
    assert_eq!(kept.character.unwrap().events, [level_2(1)]);
    let revision = here.play(stored.id, kept.revision, &hurt(1)).unwrap();
    let error = here.play(stored.id, kept.revision, &hurt(1));
    assert!(matches!(error, Err(Error::ChangedElsewhere)), "{error:?}");
    here.delete(stored.id, revision).unwrap();
    let error = here.append(stored.id, kept.revision, &level_2(6));
    assert!(matches!(error, Err(Error::NoCharacter)), "{error:?}");
    here.close().unwrap();
    there.close().unwrap();
    let file = Connection::open(&path).unwrap();
    for table in ["events", "play"] {
        let sql = format!("SELECT count(*) FROM {table}");
        let left = file.query_row(&sql, [], |row| row.get::<_, i64>(0));
        assert_eq!(left.unwrap(), 0, "{table}");
    }
}

/// The levels after it were built on it.
#[test]
fn the_creation_is_locked_while_levels_count() {
    let (_folder, path) = place();
    let campaign = Campaign::create(&path, "Test").unwrap();
    let stored = campaign.add(scholar()).unwrap();
    let revision = campaign
        .append(stored.id, stored.revision, &level_2(3))
        .unwrap();
    let mut renamed = scholar();
    renamed.name = "Renamed".into();
    renamed.goal = "See it all".into();
    let revision = campaign.save(stored.id, revision, renamed.clone()).unwrap();
    let mut other = renamed.clone();
    other.hit_die = Some(6);
    let error = campaign.save(stored.id, revision, other.clone());
    assert!(matches!(error, Err(Error::Locked)), "{error:?}");
    let kept = campaign.character(stored.id).unwrap();
    assert_eq!(kept.revision, revision);
    assert_eq!(creation_of(&kept), renamed);

    let revision = campaign.append(stored.id, revision, &Event::Undo).unwrap();
    campaign.save(stored.id, revision, other.clone()).unwrap();
}

/// The file in `tests/files` was written by Dataslab 0.3.0.
#[test]
fn files_of_version_1_are_brought_up_to_date() {
    let content = built_in().unwrap();
    let (_folder, path) = place();
    std::fs::copy("tests/files/version-1.slab", &path).unwrap();
    let campaign = Campaign::open(&path).unwrap();
    assert_eq!(campaign.name().unwrap(), "Made with 0.3.0");
    let all = campaign.characters().unwrap();
    let made: Vec<_> = (all.iter()).map(creation_of).collect();
    let expected = [ClassChoice::Warrior, ClassChoice::Psychic].map(of_class);
    assert_eq!(made, expected);
    let Event::LevelUp { dice, gains, .. } = level_2(3) else {
        unreachable!()
    };
    let event = Event::LevelUp {
        dice,
        gains,
        accepted: Default::default(),
    };
    let first = all[0].character.as_ref().unwrap();
    assert_eq!(obstacles(first, &event, &content), [""; 0]);
    campaign.append(all[0].id, all[0].revision, &event).unwrap();
    campaign.close().unwrap();

    let again = Campaign::open(&path).unwrap().characters().unwrap();
    assert_eq!(again[0].character.as_ref().unwrap().events, [event]);
    assert_eq!(again[1], all[1]);
}

/// The file was written by Dataslab 0.5.0.
#[test]
fn files_of_version_2_are_brought_up_to_date() {
    let content = built_in().unwrap();
    let (_folder, path) = place();
    std::fs::copy("tests/files/version-2.slab", &path).unwrap();
    let campaign = Campaign::open(&path).unwrap();
    assert_eq!(campaign.name().unwrap(), "Made with 0.5.0");
    let all = campaign.characters().unwrap();
    let warrior = all[0].character.as_ref().unwrap();
    assert_eq!(career(warrior, &content).level, 2);
    let Start::Snapshot(clerk) = &all[1].character.as_ref().unwrap().start else {
        panic!("it was made here")
    };
    // There was no place for things then.
    assert_eq!((clerk.items[0].count, clerk.items[0].place), (2, None));
    campaign.play(all[0].id, all[0].revision, &hurt(1)).unwrap();
    campaign.close().unwrap();
    let again = Campaign::open(&path).unwrap().characters().unwrap();
    assert_eq!(again[0].character.as_ref().unwrap().play, [hurt(1)]);
    assert_eq!(again[1], all[1]);
}

/// A deed as the rules make it.
fn deed(character: &Character, action: Action) -> Played {
    let content = built_in().unwrap();
    Played::Deed(act(character, &action, &content).unwrap().deed)
}

fn hurt(points: u32) -> Played {
    deed(
        &Character::new(scholar()),
        Action::Hurt {
            points,
            lethal: true,
        },
    )
}

#[test]
fn play_is_the_same_after_reopening() {
    let content = built_in().unwrap();
    let (_folder, path) = place();
    let campaign = Campaign::create(&path, "Test").unwrap();
    let stored = campaign.add(of_class(ClassChoice::Psychic)).unwrap();
    let mut made = stored.character.unwrap();
    let mut revision = stored.revision;
    for action in [
        Action::Hurt {
            points: 2,
            lethal: true,
        },
        Action::Commit {
            what: "Só \"said\" the GM'); --".into(),
            until: Until::Day,
        },
        Action::Credits {
            change: -5,
            what: "Tea".into(),
        },
    ] {
        made.play.push(deed(&made, action));
        revision = (campaign.play(stored.id, revision, made.play.last().unwrap())).unwrap();
    }
    made.play.push(Played::Undo);
    campaign.play(stored.id, revision, &Played::Undo).unwrap();
    campaign.close().unwrap();

    let again = Campaign::open(&path).unwrap().character(stored.id).unwrap();
    let again = again.character.unwrap();
    assert_eq!(again, made);
    assert_eq!(playing(&again, &content), playing(&made, &content));
}

/// Deeds had their texts in English alone before there were other languages, and now they have the parts as well.
#[test]
fn deeds_from_before_the_translations_are_read() {
    let (_folder, path) = place();
    let campaign = Campaign::create(&path, "Test").unwrap();
    let Stored { id, revision, .. } = campaign.add(scholar()).unwrap();
    let revision = campaign.play(id, revision, &hurt(1)).unwrap();
    campaign.play(id, revision, &hurt(1)).unwrap();
    campaign.close().unwrap();
    let old = r#"{"deed":{"text":"Old damage","broken":["A rule"],"reason":"Yes","body":null,"effort":null,"gear":null}}"#;
    tamper(
        &path,
        &format!("UPDATE play SET format = 1, deed = '{old}' WHERE number = 1"),
    );

    let character = Campaign::open(&path).unwrap().character(id).unwrap();
    let play = character.character.unwrap().play;
    let [Played::Deed(before), Played::Deed(after)] = &play[..] else {
        panic!("{play:?}");
    };
    assert_eq!(before.text, "Old damage");
    assert_eq!(before.broken, ["A rule"]);
    assert_eq!(before.text.template(), "");
    assert_eq!(after.text, "1 damage, 5 hit points left");
    assert_eq!(after.text.template(), "{damage}, {n} hit points left");
    assert_eq!(after.text.args().len(), 2);
}

#[test]
fn gear_is_locked_once_it_has_changed() {
    let (_folder, path) = place();
    let campaign = Campaign::create(&path, "Test").unwrap();
    let Stored { id, revision, .. } = campaign.add(scholar()).unwrap();
    // Anything else than gear locks nothing.
    let revision = campaign.play(id, revision, &hurt(1)).unwrap();
    let mut richer = scholar();
    richer.equipment = Some(Equipment::Package {
        name: "Blade".into(),
    });
    let revision = campaign.save(id, revision, richer.clone()).unwrap();
    let pay = Action::Credits {
        change: -1,
        what: String::new(),
    };
    let pay = deed(&Character::new(richer.clone()), pay);
    let revision = campaign.play(id, revision, &pay).unwrap();
    let error = campaign.save(id, revision, scholar());
    assert!(matches!(error, Err(Error::GearLocked)), "{error:?}");
    let mut sturdier = richer;
    sturdier.hit_die = Some(6);
    let revision = campaign.save(id, revision, sturdier).unwrap();
    let revision = campaign.play(id, revision, &Played::Undo).unwrap();
    campaign.save(id, revision, scholar()).unwrap();
}

/// It's looked at before anything in it is used or changed.
#[test]
fn a_changed_file_of_version_1_is_refused() {
    let (_folder, path) = place();
    std::fs::copy("tests/files/version-1.slab", &path).unwrap();
    tamper(
        &path,
        "CREATE TRIGGER t AFTER UPDATE ON characters BEGIN DELETE FROM characters; END",
    );
    let before = std::fs::read(&path).unwrap();
    let error = Campaign::open(&path).err().unwrap();
    assert!(matches!(error, Error::OtherSchema), "{error}");
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

/// Level 3, from a sheet.
fn taken_over() -> Snapshot {
    Snapshot {
        name: "Test Clerk".into(),
        goal: "Retire".into(),
        notes: "From elsewhere".into(),
        background: Some("Lighthouse keeper".into()),
        class: Some(ClassChoice::Expert),
        level: 3,
        scores: [Some(10); 6],
        boosts: Some(1),
        skills: [("Talk".to_owned(), 1)].into(),
        unspent: Some(Points {
            general: 2,
            credit: [("Talk".to_owned(), 1)].into(),
            ..Points::default()
        }),
        foci: vec![KnownFocus {
            name: "Specialist".into(),
            level: 1,
            skill: Some("Talk".into()),
        }],
        techniques: vec![],
        hit_points: Some(12),
        items: vec![Belonging {
            name: "Lucky coin".into(),
            called: Some("Old Faithful".into()),
            count: 2,
            place: Some(Place::Elsewhere),
        }],
        credits: Some(-5),
    }
}

#[test]
fn a_snapshot_is_the_same_after_reopening() {
    let (_folder, path) = place();
    let campaign = Campaign::create(&path, "Test").unwrap();
    let stored = campaign.add(taken_over()).unwrap();
    campaign.add(Snapshot::default()).unwrap();
    campaign.close().unwrap();
    let campaign = Campaign::open(&path).unwrap();
    let all = campaign.characters().unwrap();
    assert_eq!(all[0], stored);
    let starts: Vec<Start> = (all.into_iter())
        .map(|stored| stored.character.unwrap().start)
        .collect();
    assert_eq!(
        starts,
        [taken_over().into(), Start::from(Snapshot::default())]
    );
}

/// Earlier versions say that it was made with a newer one, rather than that it's broken.
#[test]
fn a_snapshot_has_its_own_format() {
    let (_folder, path) = place();
    let campaign = Campaign::create(&path, "Test").unwrap();
    campaign.add(scholar()).unwrap();
    campaign.add(taken_over()).unwrap();
    campaign.close().unwrap();
    let file = Connection::open(&path).unwrap();
    let mut statement = file.prepare("SELECT format FROM characters").unwrap();
    let formats: Vec<i64> = (statement.query_map([], |row| row.get(0)).unwrap())
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(formats, [1, 2]);
}

#[test]
fn a_snapshot_is_locked_like_a_creation() {
    let (_folder, path) = place();
    let campaign = Campaign::create(&path, "Test").unwrap();
    let stored = campaign.add(taken_over()).unwrap();
    let mut changed = taken_over();
    changed.hit_points = Some(13);
    let revision = (campaign.save(stored.id, stored.revision, changed.clone())).unwrap();
    let revision = campaign.append(stored.id, revision, &level_2(3)).unwrap();
    let error = campaign.save(stored.id, revision, taken_over());
    assert!(matches!(error, Err(Error::Locked)), "{error:?}");
    changed.notes = "Another note".into();
    campaign.save(stored.id, revision, changed.clone()).unwrap();
    let kept = campaign.character(stored.id).unwrap().character.unwrap();
    assert_eq!(kept.start, changed.into());
}

/// That could only be a mistake, and would lose what was there.
#[test]
fn a_character_never_changes_its_kind() {
    let (_folder, path) = place();
    let campaign = Campaign::create(&path, "Test").unwrap();
    let made = campaign.add(scholar()).unwrap();
    let taken = campaign.add(taken_over()).unwrap();
    for error in [
        campaign.save(made.id, made.revision, taken_over()),
        campaign.save(taken.id, taken.revision, scholar()),
    ] {
        assert!(matches!(error, Err(Error::OtherKind)), "{error:?}");
    }
    assert_eq!(campaign.characters().unwrap(), [made, taken]);
}
