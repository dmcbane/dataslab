//! Campaign files on disk. Each test closes the file and opens it again where that matters.

#[path = "../../content/tests/made/mod.rs"]
mod made;

use std::path::PathBuf;

use dataslab_content::built_in;
use dataslab_core::creation::{ClassChoice, Creation, Status, Step, review};
use dataslab_data::{Campaign, Error};
use made::{focus, of_class, scholar};
use rusqlite::Connection;
use tempfile::TempDir;

fn place() -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("test.slab");
    (folder, path)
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
        let id = campaign.add(&made).unwrap().id;
        campaign.close().unwrap();

        let campaign = Campaign::open(&path).unwrap();
        let stored = campaign.character(id).unwrap().creation.unwrap();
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
    campaign.add(&allowed).unwrap();
    campaign.add(&unfinished).unwrap();
    campaign.close().unwrap();

    let all = Campaign::open(&path).unwrap().characters().unwrap();
    let all: Vec<_> = all.into_iter().map(|s| s.creation.unwrap()).collect();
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
    tamper(&path, "PRAGMA user_version = 2");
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
    let first = campaign.add(&scholar()).unwrap();
    let other = campaign.add(&scholar()).unwrap();
    let mut changed = scholar();
    changed.name = "Renamed".into();
    let revision = campaign.save(first.id, first.revision, &changed).unwrap();
    assert_ne!(revision, first.revision);
    let stored = campaign.character(first.id).unwrap();
    assert_eq!(stored.revision, revision);
    assert_eq!(stored.creation.unwrap(), changed);
    assert_eq!(campaign.character(other.id).unwrap(), other);
}

/// Two windows can have the same file open.
#[test]
fn a_change_from_elsewhere_is_not_overwritten() {
    let (_folder, path) = place();
    let here = Campaign::create(&path, "Test").unwrap();
    let stored = here.add(&scholar()).unwrap();
    let there = Campaign::open(&path).unwrap();
    let mut changed = scholar();
    changed.name = "From there".into();
    there.save(stored.id, stored.revision, &changed).unwrap();

    let error = here.save(stored.id, stored.revision, &scholar());
    assert!(matches!(error, Err(Error::ChangedElsewhere)), "{error:?}");
    let error = here.delete(stored.id, stored.revision);
    assert!(matches!(error, Err(Error::ChangedElsewhere)), "{error:?}");
    let kept = here.character(stored.id).unwrap().creation.unwrap();
    assert_eq!(kept.name, "From there");
}

#[test]
fn a_deleted_character_is_gone() {
    let (_folder, path) = place();
    let campaign = Campaign::create(&path, "Test").unwrap();
    let stored = campaign.add(&scholar()).unwrap();
    campaign.delete(stored.id, stored.revision).unwrap();
    assert_eq!(campaign.characters().unwrap(), []);
    for error in [
        campaign.character(stored.id).map(|_| ()),
        campaign.delete(stored.id, stored.revision),
        (campaign.save(stored.id, stored.revision, &scholar())).map(|_| ()),
    ] {
        assert!(matches!(error, Err(Error::NoCharacter)), "{error:?}");
    }
    // A late save must not hit another character.
    assert_ne!(campaign.add(&scholar()).unwrap().id, stored.id);
}

/// One character that can't be read doesn't hide the others, and isn't overwritten.
#[test]
fn unreadable_characters_are_reported() {
    for (sql, reason) in [
        ("UPDATE characters SET format = 2 WHERE id = 1", "newer"),
        (
            "UPDATE characters SET creation = '{\"luck\": 7}' WHERE id = 1",
            "luck",
        ),
    ] {
        let (_folder, path) = place();
        let campaign = Campaign::create(&path, "Test").unwrap();
        let broken = campaign.add(&scholar()).unwrap();
        campaign.add(&scholar()).unwrap();
        campaign.close().unwrap();
        tamper(&path, sql);

        let campaign = Campaign::open(&path).unwrap();
        let all = campaign.characters().unwrap();
        let problem = all[0].creation.as_ref().unwrap_err();
        assert!(problem.contains(reason), "{problem}");
        assert!(all[1].creation.is_ok());
        let error = campaign.save(broken.id, broken.revision, &scholar());
        assert!(matches!(error, Err(Error::Unreadable(_))), "{error:?}");
    }
}
