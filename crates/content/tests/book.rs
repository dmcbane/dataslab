//! Checks the real content in `/content/`.

use std::path::Path;

use dataslab_content::load_folder;
use dataslab_core::content::{Ammunition, Content, Effect, Entry, Focus, SkillPick};

fn book() -> Content {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    load_folder(&folder).unwrap_or_else(|problems| panic!("{problems}"))
}

#[test]
fn everything_is_there() {
    let book = book();
    assert_eq!(book.skills.len(), 19);
    assert_eq!(book.backgrounds.len(), 20);
    assert_eq!(book.foci.len(), 25);
    assert_eq!(book.techniques.len(), 69);
    assert_eq!(book.armor.len(), 18);
    assert_eq!(book.weapons.len(), 42);
    assert_eq!(book.gear.len(), 65);
    assert_eq!(book.packages.len(), 10);
    assert!(book.notice.contains("Kevin Crawford"));
}

/// Permission is for the rules, not the setting.
#[test]
fn the_setting_is_left_out() {
    let book = book();
    fn texts<T: Entry>(entries: &[T]) -> impl Iterator<Item = (String, String)> {
        entries
            .iter()
            .map(|entry| (entry.name().into(), entry.text().unwrap_or_default().into()))
    }
    let levels = book.foci.iter().flat_map(|focus| {
        let name = &focus.name;
        focus.levels.iter().map(|l| (name.clone(), l.text.clone()))
    });
    let cores = book.techniques.iter().flat_map(|technique| {
        let name = &technique.name;
        technique.by_level.iter().map(|t| (name.clone(), t.clone()))
    });
    let all = texts(&book.skills)
        .chain(texts(&book.backgrounds))
        .chain(texts(&book.foci))
        .chain(texts(&book.techniques))
        .chain(texts(&book.armor))
        .chain(texts(&book.weapons))
        .chain(texts(&book.gear))
        .chain(levels)
        .chain(cores);
    for (name, text) in all {
        for word in [
            "Scream",
            "Silence",
            "Mandate",
            "Terra",
            "MES",
            "lostworld",
            "lost world",
            "psitech",
            "manufactories",
        ] {
            assert!(!text.contains(word), "{name} mentions {word}: {text}");
        }
    }
}

/// Effects are written by hand, so they're compared with what the text says.
#[test]
fn bonus_skills_match_the_text() {
    for focus in book().foci {
        for level in &focus.levels {
            let granted = level.effects.iter().find_map(|effect| match effect {
                Effect::BonusSkill(pick) => Some(pick),
                _ => None,
            });
            let expected = granted.map(|pick| match pick {
                SkillPick::AnyPsychic => "Gain any psychic skill as a bonus".into(),
                SkillPick::AnyNonCombat => "Gain a non-combat, non-psychic skill as a bonus".into(),
                SkillPick::AnyCombat => "Gain any combat skill as a bonus skill".into(),
                pick => format!("Gain {pick} as a bonus skill"),
            });
            match expected {
                Some(start) => assert!(level.text.starts_with(&start), "{}", focus.name),
                None => assert!(!level.text.starts_with("Gain "), "{}", focus.name),
            }
        }
    }
}

#[test]
fn other_effects() {
    let book = book();
    let focus = |name: &str| -> &Focus { book.foci.iter().find(|f| f.name == name).unwrap() };
    let effects = |name: &str, level: usize| focus(name).levels[level - 1].effects.clone();
    assert_eq!(effects("Die Hard", 1), [Effect::HitPointsPerLevel(2)]);
    assert_eq!(
        effects("Ironhide", 1),
        [Effect::InnateArmorClass {
            base: 15,
            half_level: true
        }]
    );
    assert_eq!(effects("Psychic Training", 1)[1], Effect::MaximumEffort(1));
    assert_eq!(
        effects("Psychic Training", 2),
        [Effect::PsychicPointsPerLevel(1)]
    );
    assert_eq!(
        effects("Wild Psychic Talent", 2),
        [Effect::FixedEffort(2), Effect::LoneTechniques(1)]
    );
}

/// Pages 66 to 71.
#[test]
fn what_weapons_fire() {
    let book = book();
    let takes = |name: &str| {
        let weapon = book.weapons.iter().find(|w| w.name == name).unwrap();
        weapon.ammunition.clone()
    };
    let item = |name: &str| Some(Ammunition::Item(name.into()));
    // Any bullet fits any projectile weapon, and mag weapons need no cells.
    for name in [
        "Primitive Bow",
        "Revolver",
        "Void Carbine",
        "Mag Rifle",
        "Spike Thrower",
    ] {
        assert_eq!(takes(name), item("Ammo, 20 rounds"), "{name}");
    }
    for name in ["Laser Pistol", "Shear Rifle", "Distortion Cannon"] {
        assert_eq!(takes(name), item("Power cell, type A"), "{name}");
    }
    assert_eq!(takes("Anti-Vehicle Laser"), item("Power cell, type B"));
    assert_eq!(takes("Rocket Launcher"), item("Ammo, missile"));
    for (name, credits) in [
        ("Heavy Machine Gun", 25),
        ("Railgun", 50),
        ("Hydra Array", 150),
        ("Wheatcutter Belt", 200),
    ] {
        assert_eq!(takes(name), Some(Ammunition::Credits(credits)), "{name}");
    }
    assert_eq!(takes("Grenade"), None);
}
