//! Loads made-up content from `example/`, and the same with one mistake at a time.

use std::io;
use std::path::Path;

use dataslab_content::{load, load_folder};
use dataslab_core::content::{
    Ammunition, Audience, Content, Dice, Effect, Encumbrance, FocusKind, Growth, Price, Protection,
    SkillKind, SkillPick, WeaponKind,
};
use dataslab_core::{Attribute, Discipline};

const FILES: [(&str, &str); 9] = [
    ("about.toml", include_str!("example/about.toml")),
    ("skills.toml", include_str!("example/skills.toml")),
    ("backgrounds.toml", include_str!("example/backgrounds.toml")),
    ("foci.toml", include_str!("example/foci.toml")),
    ("techniques.toml", include_str!("example/techniques.toml")),
    ("armor.toml", include_str!("example/armor.toml")),
    ("weapons.toml", include_str!("example/weapons.toml")),
    ("gear.toml", include_str!("example/gear.toml")),
    ("packages.toml", include_str!("example/packages.toml")),
];

fn example() -> Content {
    load(|name| Ok(file(name).to_owned())).unwrap_or_else(|problems| panic!("{problems}"))
}

fn file(name: &str) -> &'static str {
    FILES.iter().find(|(n, _)| *n == name).unwrap().1
}

/// The problems after replacing the first `from` in a file.
fn problems(name: &str, from: &str, to: &str) -> Vec<String> {
    assert!(file(name).contains(from), "{from} isn't in {name}");
    problems_of(|n| {
        let text = file(n);
        Ok(if n == name {
            text.replacen(from, to, 1)
        } else {
            text.to_owned()
        })
    })
}

fn problems_of(read: impl Fn(&str) -> io::Result<String>) -> Vec<String> {
    match load(read) {
        Ok(_) => Vec::new(),
        Err(problems) => problems.iter().map(ToString::to_string).collect(),
    }
}

#[track_caller]
fn one_problem(name: &str, from: &str, to: &str, expected: &str) {
    assert_eq!(problems(name, from, to), [expected]);
}

fn pick(name: &str) -> SkillPick {
    SkillPick::Skill(name.into())
}

// What's read

#[test]
fn skills_and_backgrounds() {
    let content = example();
    assert_eq!(content.title, "The Tin Orchard");
    assert_eq!(content.notice, "Invented for the tests of Dataslab.");
    assert_eq!(content.skills.len(), 7);
    assert_eq!(content.skills[4].kind, SkillKind::Combat);

    let background = &content.backgrounds[0];
    assert_eq!(background.free_skill, pick("Gardening"));
    assert_eq!(content.backgrounds[1].free_skill, SkillPick::AnyCombat);
    assert_eq!(
        background.quick_skills,
        [pick("Gardening"), pick("Juggling"), SkillPick::AnyCombat]
    );
    assert_eq!(
        background.growth,
        [
            Growth::AnyAttribute(1),
            Growth::Physical(2),
            Growth::Physical(2),
            Growth::Mental(2),
            Growth::Skill(pick("Gardening")),
            Growth::Skill(SkillPick::Any),
        ]
    );
    assert_eq!(background.learning.len(), 8);
}

#[test]
fn foci_and_their_effects() {
    let foci = example().foci;
    assert_eq!(
        foci[0].levels[0].effects,
        [
            Effect::HitPointsPerLevel(3),
            Effect::InnateArmorClass {
                base: 12,
                half_level: true
            }
        ]
    );
    // An effect without a type is only text.
    assert_eq!(foci[0].levels[1].effects, []);
    assert_eq!(
        foci[1].levels[0].effects,
        [Effect::BonusSkill(SkillPick::OneOf(vec![
            "Slap".into(),
            "Poke".into()
        ]))]
    );
    assert!(foci[2].repeatable && !foci[0].repeatable);
    assert_eq!(foci[2].kind, FocusKind::NonCombat);
    assert_eq!(foci[3].audience, Audience::Psychics);
    assert_eq!(foci[4].audience, Audience::NotPsychics);
    assert_eq!(
        foci[4].levels[0].effects,
        [Effect::FixedEffort(1), Effect::LoneTechniques(1)]
    );
}

#[test]
fn techniques() {
    let techniques = example().techniques;
    assert_eq!(techniques[0].discipline, Discipline::Biopsionics);
    assert_eq!(techniques[0].level, 0);
    assert_eq!(techniques[0].by_level.len(), 5);
    assert!(!techniques[1].stands_alone);
}

#[test]
fn armor_weapons_and_gear() {
    let content = example();
    assert_eq!(content.armor[0].protection, Protection::Primitive);
    assert!(content.armor[1].shield);

    let [thrower, pin, cannon, melon, barrel, hands] = &content.weapons[..] else {
        panic!("six weapons")
    };
    assert_eq!(thrower.kind, WeaponKind::Ranged);
    assert_eq!(
        thrower.damage,
        Dice {
            count: 1,
            sides: 6,
            bonus: 1
        }
    );
    assert_eq!(thrower.damage.to_string(), "1d6+1");
    assert_eq!(thrower.range, Some([20, 60]));
    assert_eq!((thrower.burst, thrower.hit_bonus), (true, 1));
    assert_eq!(pin.attributes, [Attribute::Strength, Attribute::Dexterity]);
    assert_eq!(pin.shock.unwrap().armor_class, 12);
    assert_eq!(pin.reload_actions, 1);
    assert_eq!(melon.skills, ["Lob", "Juggling"]);
    assert!(barrel.skills.is_empty() && barrel.attributes.is_empty());
    assert_eq!((pin.adds_skill, hands.adds_skill), (false, true));
    assert_eq!(cannon.encumbrance, Encumbrance::Mounted);
    assert_eq!((cannon.suppresses, cannon.reload_actions), (true, 2));

    assert_eq!(thrower.ammunition, Some(Ammunition::Item("Apples".into())));
    assert_eq!(cannon.ammunition, Some(Ammunition::Credits(40)));
    assert_eq!(melon.ammunition, None);
    let [apples, whistle, ..] = &content.gear[..] else {
        panic!("more gear")
    };
    assert_eq!((apples.rounds, apples.rechargeable), (Some(4), false));
    assert_eq!((whistle.rounds, whistle.rechargeable), (None, false));

    assert_eq!((content.gear[0].bundle, content.gear[1].bundle), (3, 1));
    assert_eq!(content.gear[0].encumbrance, Encumbrance::Items(1));
    assert_eq!(content.gear[1].cost, Price::Credits(4));
    assert_eq!(content.gear[2].cost, Price::NotListed);

    let package = &content.packages[0];
    assert_eq!(package.credits, 40);
    assert_eq!(
        package.items[1].called.as_deref(),
        Some("Grandmother's pin")
    );
    assert_eq!((package.items[0].count, package.items[2].count), (1, 6));
}

#[test]
fn a_folder_is_read_as_well() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/example");
    assert_eq!(load_folder(&folder).unwrap(), example());
}

// What's reported

#[test]
fn a_missing_file() {
    let found = problems_of(|name| match name {
        "gear.toml" => Err(io::Error::new(io::ErrorKind::NotFound, "no such file")),
        _ => Ok(file(name).to_owned()),
    });
    // The package's Apples aren't called unknown.
    assert_eq!(found, ["gear.toml: no such file"]);
}

#[test]
fn a_file_that_is_not_toml() {
    let found = problems("skills.toml", "[[skill]]", "[[skill]");
    assert!(
        found.len() == 1 && found[0].starts_with("skills.toml: "),
        "{found:?}"
    );
}

#[test]
fn a_file_that_is_cut_short() {
    let text = file("gear.toml");
    let end = text.rfind("[[gear]]").unwrap();
    assert_eq!(
        problems_of(|name| Ok(match name {
            "gear.toml" => text[..end].to_owned(),
            _ => file(name).to_owned(),
        })),
        ["gear.toml: 2 entries, but about.toml says 3"]
    );
}

#[test]
fn unknown_fields_and_lists() {
    let found = problems("gear.toml", "bundle = 3", "bundel = 3");
    assert!(
        found[0].starts_with("gear.toml, Apples: unknown field `bundel`"),
        "{found:?}"
    );
    one_problem(
        "gear.toml",
        "[[gear]]",
        "typo = 1\n[[gear]]",
        "gear.toml: unknown `typo`, only `gear` belongs here",
    );
}

#[test]
fn every_mistake_is_reported_at_once() {
    let found = problems_of(|name| {
        Ok(match name {
            "gear.toml" => file(name)
                .replace("tech_level = 5", "tech_level = 9")
                .replace("page = 10", "page = 0"),
            "foci.toml" => file(name).replace("\"Slap\"", "\"Slip\""),
            _ => file(name).to_owned(),
        })
    });
    assert_eq!(
        found,
        [
            "foci.toml, Two Left Hands: no skill is called Slip",
            "gear.toml, Apples: pages start at 1",
            "gear.toml, Whistle: pages start at 1",
            "gear.toml, Golden Seed: pages start at 1",
            "gear.toml, Golden Seed: tech levels go from 0 to 6, not 9",
        ]
    );
}

#[test]
fn names_and_texts() {
    assert_eq!(
        problems("skills.toml", "\"Baking\"\n", "\"Juggling\"\n"),
        [
            "skills.toml, Juggling: there are two",
            "backgrounds.toml, Orchardist: no skill is called Baking",
        ]
    );
    // Armor, weapons and gear are looked up together.
    one_problem(
        "gear.toml",
        "\"Whistle\"",
        "\"Barrel Lid\"",
        "gear.toml, Barrel Lid: there are two",
    );
    one_problem(
        "gear.toml",
        "\"Loud and small.\"",
        "\" \"",
        "gear.toml, Whistle: the text is empty",
    );
    one_problem(
        "gear.toml",
        "\"Whistle\"",
        "\" Whistle\"",
        "gear.toml,  Whistle: the name is empty or has spaces around it",
    );
}

#[test]
fn backgrounds_that_do_not_fit() {
    let at = "backgrounds.toml, Orchardist";
    for (from, to, expected) in [
        (
            "= \"Gardening\"",
            "= \"Farming\"",
            "no skill is called Farming",
        ),
        ("\"+1 any\", ", "", "growth has 5 results instead of 6"),
        ("\"Poke\", ", "", "learning has 7 results instead of 8"),
        (
            ", \"any combat\"]",
            "]",
            "there are 2 quick skills instead of 3",
        ),
        (
            "[\"Gardening\", \"Juggling\", \"any",
            "[\"Baking\", \"Juggling\", \"any",
            "the quick skills leave out the free skill Gardening",
        ),
    ] {
        let found = problems("backgrounds.toml", from, to);
        assert!(found.contains(&format!("{at}: {expected}")), "{found:?}");
    }
}

#[test]
fn picks_that_make_no_sense() {
    for (from, to, expected) in [
        ("\"+1 any\"", "\"+1 social\"", "+1 social"),
        ("\"+1 any\"", "\"+x any\"", "+x any"),
        ("\"+1 any\"", "\"++1 any\"", "++1 any"),
        ("\"any\"]", "\"any sport\"]", "any sport"),
    ] {
        let found = problems("backgrounds.toml", from, to);
        assert!(
            found[0].starts_with("backgrounds.toml, Orchardist: ") && found[0].contains(expected),
            "{found:?}"
        );
    }
}

#[test]
fn foci_that_do_not_fit() {
    one_problem(
        "foci.toml",
        "[[focus.level]]\ntext = \"Practised with hands or sticks.\"\neffects = [{ bonus_skill = [\"Slap\", \"Poke\"] }]\n",
        "level = []\n",
        "foci.toml, Two Left Hands: a focus has 1 or 2 levels, not 0",
    );
    let found = problems("foci.toml", "maximum_effort", "maximal_effort");
    assert!(
        found[0].starts_with("foci.toml, Deep Roots: unknown variant `maximal_effort`"),
        "{found:?}"
    );
}

#[test]
fn techniques_that_do_not_fit() {
    one_problem(
        "techniques.toml",
        "level = 1",
        "level = 5",
        "techniques.toml, Mend Faster: techniques go from level 0 to 4, not 5",
    );
    one_problem(
        "techniques.toml",
        "\"A scratch.\", ",
        "",
        "techniques.toml, Mend Bark: a core technique describes 5 levels, not 4",
    );
    one_problem(
        "techniques.toml",
        "text = \"The same in half the time.\"",
        "text = \"The same in half the time.\"\nby_level = [\"Quick.\"]",
        "techniques.toml, Mend Faster: only core techniques describe levels",
    );
    assert_eq!(
        problems(
            "techniques.toml",
            "discipline = \"Telepathy\"",
            "discipline = \"Teleportation\""
        ),
        [
            "techniques.toml: Telepathy has 0 core techniques instead of 1",
            "techniques.toml: Teleportation has 2 core techniques instead of 1",
        ]
    );
}

#[test]
fn weapons_that_do_not_fit() {
    for (from, to, expected) in [
        (
            "range = [20, 60]\n",
            "",
            "Apple Thrower: a ranged or heavy weapon needs a range",
        ),
        (
            "[20, 60]",
            "[60, 20]",
            "Apple Thrower: the normal range is longer than the maximum",
        ),
        (
            "\"1d4\"",
            "\"1d4\"\nrange = [5, 10]",
            "Rolling Pin: a melee weapon has no range",
        ),
        (
            "[\"Lob\"]",
            "[\"Juggling\"]",
            "Apple Thrower: none of its skills is a combat skill",
        ),
        (
            "[\"Dexterity\"]",
            "[]",
            "Apple Thrower: it has a skill but no attribute",
        ),
        (
            "[\"Lob\"]",
            "[]",
            "Apple Thrower: it has an attribute but no skill",
        ),
        (
            "[\"Lob\"]",
            "[\"Lob\", \"Hurl\"]",
            "Apple Thrower: no skill is called Hurl",
        ),
        (
            "skills = [\"Lob\"]\n",
            "",
            "Apple Thrower: missing field `skills`",
        ),
    ] {
        one_problem(
            "weapons.toml",
            from,
            to,
            &format!("weapons.toml, {expected}"),
        );
    }
    for dice in [
        "6", "d6", "1d6+", "1d6+x", "0d6", "1d0", "1d6 + 1", "+1d6", "1d+6", "1d6++1",
    ] {
        let found = problems("weapons.toml", "1d6+1", dice);
        assert!(
            found[0].starts_with("weapons.toml, Apple Thrower: ") && found[0].contains(dice),
            "{dice}: {found:?}"
        );
    }
}

#[test]
fn gear_that_does_not_fit() {
    let found = problems("gear.toml", "\"not listed\"", "\"a lot\"");
    assert!(
        found[0].starts_with("gear.toml, Golden Seed: ") && found[0].contains("a lot"),
        "{found:?}"
    );
    one_problem(
        "gear.toml",
        "bundle = 3",
        "bundle = 0",
        "gear.toml, Apples: a bundle holds at least 1",
    );
    one_problem(
        "packages.toml",
        "\"Apples\"",
        "\"Pears\"",
        "packages.toml, Harvest Hand: no item is called Pears",
    );
    one_problem(
        "packages.toml",
        "count = 6",
        "count = 0",
        "packages.toml, Harvest Hand: 0 of Apples",
    );
}

#[test]
fn ammunition_that_does_not_fit() {
    let takes = "ammunition = { item = \"Apples\" }\n";
    for (from, to, expected) in [
        (takes, "", "it has a magazine, but takes no ammunition"),
        (
            "magazine = 9\n",
            "",
            "it takes ammunition, but has no magazine",
        ),
        (
            "magazine = 9",
            "magazine = 0",
            "a magazine holds at least 1",
        ),
        ("\"Apples\"", "\"Pears\"", "no gear is called Pears"),
        // Nothing says how many shots it's good for.
        (
            "\"Apples\"",
            "\"Whistle\"",
            "Whistle has no rounds and can't be recharged, so it's no ammunition",
        ),
    ] {
        one_problem(
            "weapons.toml",
            from,
            to,
            &format!("weapons.toml, Apple Thrower: {expected}"),
        );
    }
    one_problem(
        "gear.toml",
        "rounds = 4",
        "rounds = 0",
        "gear.toml, Apples: 0 rounds",
    );
    one_problem(
        "gear.toml",
        "rounds = 4",
        "rounds = 4\nrechargeable = true",
        "gear.toml, Apples: it's either loose rounds or recharged, not both",
    );
    assert!(problems("gear.toml", "rounds = 4", "rechargeable = true").is_empty());
}

#[test]
fn shock_is_for_melee_weapons() {
    one_problem(
        "weapons.toml",
        "magazine = 9",
        "magazine = 9\nshock = { points = 1, armor_class = 12 }",
        "weapons.toml, Apple Thrower: only melee weapons have Shock",
    );
}

#[test]
fn levels_are_described() {
    one_problem(
        "foci.toml",
        "\"Once a day, shrug off a falling branch.\"",
        "\"\"",
        "foci.toml, Thick Bark: the text of a level is empty",
    );
    one_problem(
        "techniques.toml",
        "\"A scratch.\"",
        "\"\"",
        "techniques.toml, Mend Bark: the text of a level is empty",
    );
}

#[test]
fn a_choice_needs_an_alternative() {
    for choice in ["[]", "[\"Slap\"]"] {
        let found = problems("foci.toml", "[\"Slap\", \"Poke\"]", choice);
        assert!(
            found[0].starts_with("foci.toml, Two Left Hands: ")
                && found[0].contains("a choice needs at least 2 skills"),
            "{found:?}"
        );
    }
}

#[test]
fn title_and_notice_are_needed() {
    one_problem(
        "about.toml",
        "\"The Tin Orchard\"",
        "\"\"",
        "about.toml: the title is empty",
    );
    one_problem(
        "about.toml",
        "\"Invented for the tests of Dataslab.\"",
        "\" \"",
        "about.toml: the notice is empty",
    );
}

#[test]
fn a_free_choice_is_among_the_quick_skills() {
    one_problem(
        "backgrounds.toml",
        "quick_skills = [\"any combat\", \"Whistling\"",
        "quick_skills = [\"Slap\", \"Whistling\"",
        "backgrounds.toml, Bee Guard: the quick skills leave out the free skill any combat",
    );
    one_problem(
        "backgrounds.toml",
        "free_skill = \"any combat\"",
        "free_skill = [\"Slap\", \"Poke\"]",
        "backgrounds.toml, Bee Guard: the quick skills leave out the free skill Slap or Poke",
    );
}
