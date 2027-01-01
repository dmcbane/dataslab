//! Advances made-up characters. Expected numbers are worked out by hand from the book, pages 56 and 57.

mod made;

use std::collections::BTreeMap;
use std::sync::LazyLock;

use dataslab_content::built_in;
use dataslab_core::Attribute;
use dataslab_core::advance::{
    AdvanceStep, Career, Character, Event, Gain, Points, Preview, What, career, obstacles, preview,
};
use dataslab_core::content::Content;
use dataslab_core::creation::{ClassChoice, FocusChoice, Sheet, Status};
use made::{of_class, pick};

static CONTENT: LazyLock<Content> =
    LazyLock::new(|| built_in().unwrap_or_else(|problems| panic!("{problems}")));

fn new(class: ClassChoice) -> Character {
    Character::new(of_class(class))
}

fn gain(what: What, picks: &[(&str, &str)]) -> Gain {
    Gain {
        what,
        picks: (picks.iter())
            .map(|(key, chosen)| ((*key).into(), (*chosen).into()))
            .collect(),
    }
}

fn skill(name: &str) -> Gain {
    gain(What::Skill(name.into()), &[])
}

fn power(name: &str, technique: (&str, &str)) -> Gain {
    gain(What::Skill(name.into()), &[technique])
}

fn technique(name: &str) -> Gain {
    gain(What::Technique(name.into()), &[])
}

fn boost(attribute: Attribute) -> Gain {
    gain(What::Attribute(attribute), &[])
}

fn focus(name: &str, picks: &[(&str, &str)]) -> Gain {
    let choice = FocusChoice {
        name: name.into(),
        again: false,
    };
    gain(What::Focus(choice), picks)
}

fn level_up(dice: &[u8], gains: Vec<Gain>) -> Event {
    Event::LevelUp {
        dice: dice.iter().copied().map(Some).collect(),
        gains,
        accepted: BTreeMap::new(),
    }
}

fn training(gains: Vec<Gain>) -> Event {
    Event::Training {
        gains,
        accepted: BTreeMap::new(),
    }
}

fn look(character: &Character, event: &Event) -> Preview {
    preview(character, event, &CONTENT)
}

fn now(character: &Character) -> Career {
    career(character, &CONTENT)
}

/// Records an event the way the app does.
#[track_caller]
fn take(character: &mut Character, event: Event) {
    let against = obstacles(character, &event, &CONTENT);
    assert!(against.is_empty(), "{against:?}");
    let expected = look(character, &event);
    character.events.push(event);
    let after = now(character);
    assert_eq!(after.sheet, expected.sheet);
    assert_eq!(after.points, expected.points);
}

/// Levels up without learning anything.
fn rise(character: &mut Character, to: u8) {
    for level in now(character).level + 1..=to {
        let gains = match level {
            2 => vec![focus("Die Hard", &[])],
            5 => vec![focus("Die Hard", &[])],
            7 => vec![focus("Ironhide", &[])],
            10 => vec![focus("Ironhide", &[])],
            _ => vec![],
        };
        take(character, level_up(&vec![1; level.into()], gains));
    }
}

fn skills(sheet: &Sheet) -> Vec<String> {
    let lines = sheet.skills.iter();
    lines.map(|l| format!("{}-{}", l.name, l.level)).collect()
}

fn points(general: u32, expert: u32, psychic: u32) -> Points {
    Points {
        general,
        expert,
        psychic,
        ..Points::default()
    }
}

fn named(list: &[(&str, u32)]) -> BTreeMap<String, u32> {
    list.iter().map(|(name, n)| ((*name).into(), *n)).collect()
}

fn hit_points(sheet: &Sheet) -> i32 {
    sheet.hit_points.as_ref().unwrap().value()
}

fn notes(preview: &Preview) -> Vec<&str> {
    let steps = preview.steps.iter().flat_map(|step| &step.notes);
    steps.map(|note| note.text.as_str()).collect()
}

fn keys(preview: &Preview) -> Vec<&str> {
    let steps = preview.steps.iter().flat_map(|step| &step.notes);
    steps.filter_map(|note| note.key.as_deref()).collect()
}

#[track_caller]
fn status(preview: &Preview, step: AdvanceStep) -> Status {
    let report = preview.steps.iter().find(|s| s.step == step);
    report.unwrap().status
}

#[test]
fn a_warrior_from_1_to_10() {
    let mut vela = new(ClassChoice::Warrior);
    let strength = || boost(Attribute::Strength);
    let dexterity = || boost(Attribute::Dexterity);
    // Dice, what's gained, hit points, points left. 2 for each level are from the class and 2 from Die Hard.
    let levels: [(Vec<u8>, Vec<Gain>, i32, u32); 9] = [
        (
            vec![3, 4],
            vec![
                skill("Exert"),
                skill("Stab"),
                skill("Notice"),
                focus("Die Hard", &[]),
            ],
            7 + 8,
            0,
        ),
        // 3 + 12 isn't more than 15.
        (vec![1, 1, 1], vec![skill("Shoot")], 16, 0),
        (vec![6; 4], vec![], 24 + 16, 3),
        (
            vec![2; 5],
            vec![strength(), dexterity(), focus("Gunslinger", &[])],
            41,
            3,
        ),
        (vec![3; 6], vec![skill("Shoot")], 18 + 24, 2),
        // The focus lifts Stab from 0 to 1 for two of its points.
        (
            vec![4; 7],
            vec![dexterity(), focus("Shocking Assault", &[("skill", "Stab")])],
            28 + 28,
            2,
        ),
        // The third one makes level 2 a point cheaper.
        (vec![4; 8], vec![skill("Stab")], 32 + 32, 3),
        (vec![1; 9], vec![skill("Shoot")], 65, 1),
        (
            vec![5; 10],
            vec![dexterity(), focus("Assassin", &[])],
            50 + 40,
            0,
        ),
    ];
    for ((dice, gains, hit_points, left), level) in levels.into_iter().zip(2..) {
        take(&mut vela, level_up(&dice, gains));
        let career = now(&vela);
        assert_eq!(career.level, level);
        assert_eq!(career.sheet.level, level);
        assert_eq!(self::hit_points(&career.sheet), hit_points, "level {level}");
        assert_eq!(career.points.general, left, "level {level}");
    }
    let Career { sheet, points, .. } = now(&vela);
    assert_eq!(
        skills(&sheet),
        [
            "Exert-0", "Know-1", "Notice-0", "Shoot-4", "Sneak-1", "Stab-2", "Talk-0"
        ]
    );
    assert_eq!(points.credit, named(&[("Sneak", 1)]));
    let scores: Vec<i32> = (sheet.attributes.iter())
        .map(|line| line.score.as_ref().unwrap().value())
        .collect();
    assert_eq!(scores, [11, 17, 13, 18, 8, 7]);
    let value = |total: &Option<dataslab_core::Total>| total.as_ref().unwrap().value();
    assert_eq!(value(&sheet.attack_bonus), 10);
    // 15 - 9, and the better modifiers 0, 2 and 0.
    assert_eq!(value(&sheet.physical), 6);
    assert_eq!(value(&sheet.evasion), 4);
    assert_eq!(value(&sheet.mental), 6);
}

#[test]
fn a_psychic_from_1_to_10() {
    let mut vela = new(ClassChoice::Psychic);
    let telepathy =
        |level: &str, free| power("Telepathy", (&format!("technique/Telepathy/{level}"), free));
    // What's gained, general and psychic points left, those of Psychic Training, Effort.
    let levels: [(Vec<Gain>, u32, u32, u32, i32); 9] = [
        (
            vec![
                focus(
                    "Psychic Training",
                    &[
                        ("skill", "Telepathy"),
                        ("technique/Telepathy/1", "Facile Mind"),
                    ],
                ),
                power(
                    "Precognition",
                    ("technique/Precognition/1", "Intuitive Response"),
                ),
            ],
            1,
            0,
            0,
            3,
        ),
        // One point of the focus is left, so level 2 costs 2.
        (vec![telepathy("2", "Far Thought")], 2, 0, 0, 4),
        (vec![technique("Transmit Thought")], 4, 0, 0, 4),
        // One for each level gained, also those before.
        (vec![focus("Psychic Training", &[])], 6, 1, 4, 4),
        (
            vec![
                telepathy("3", "Telepathic Assault"),
                technique("Reflex Response"),
            ],
            8,
            0,
            0,
            5,
        ),
        (vec![focus("Specialist", &[("skill", "Talk")])], 10, 1, 1, 5),
        (vec![], 12, 2, 2, 5),
        (vec![telepathy("4", "Unity of Thought")], 14, 1, 0, 6),
        (
            vec![
                focus("Alert", &[]),
                skill("Metapsionics"),
                power("Metapsionics", ("technique/Metapsionics/1", "Cloak Powers")),
            ],
            15,
            0,
            1,
            7,
        ),
    ];
    for ((gains, general, psychic, trained, effort), level) in levels.into_iter().zip(2_u8..) {
        take(&mut vela, level_up(&vec![4; level.into()], gains));
        let career = now(&vela);
        let left = career.points;
        let training = left.training.get("Telepathy").copied().unwrap_or(0);
        assert_eq!(
            (left.general, left.psychic, training),
            (general, psychic, trained),
            "level {level}"
        );
        let shown = career.sheet.effort.unwrap();
        assert_eq!(shown.value(), effort, "level {level}: {shown}");
    }
    let sheet = now(&vela).sheet;
    assert_eq!(
        skills(&sheet),
        [
            "Know-1",
            "Notice-1",
            "Shoot-0",
            "Sneak-0",
            "Talk-1",
            "Metapsionics-1",
            "Precognition-1",
            "Telepathy-4"
        ]
    );
    assert_eq!(
        sheet.techniques,
        [
            "Cloak Powers",
            "Facile Mind",
            "Far Thought",
            "Intuitive Response",
            "Oracle",
            "Psychic Refinement",
            "Reflex Response",
            "Telepathic Assault",
            "Telepathic Contact",
            "Transmit Thought",
            "Unity of Thought"
        ]
    );
}

#[test]
fn an_experts_extra_point_is_not_for_combat_or_attributes() {
    let vela = new(ClassChoice::Expert);
    let left = |gains: Vec<Gain>| {
        let gains = [gains, vec![focus("Die Hard", &[])]].concat();
        let shown = look(&vela, &level_up(&[1, 1], gains));
        (shown.points.clone(), keys(&shown).join(" "))
    };
    assert_eq!(left(vec![]), (points(3, 1, 0), "".into()));
    assert_eq!(left(vec![skill("Heal")]), (points(2, 0, 0), "".into()));
    assert_eq!(left(vec![skill("Shoot")]), (points(1, 1, 0), "".into()));
    let combat = vec![skill("Shoot"), skill("Stab"), skill("Punch")];
    assert_eq!(left(combat), (points(0, 1, 0), "points/1".into()));
    let attributes = vec![boost(Attribute::Strength), boost(Attribute::Strength)];
    assert_eq!(left(attributes), (points(0, 1, 0), "".into()));
}

#[test]
fn a_partial_psychic_has_one_discipline_and_a_point_for_it() {
    let mut vela = new(ClassChoice::ExpertPsychic);
    rise(&mut vela, 4);
    assert_eq!(now(&vela).points, points(6, 3, 3));
    let own = power("Telepathy", ("technique/Telepathy/1", "Facile Mind"));
    let shown = look(&vela, &training(vec![own, skill("Talk")]));
    assert_eq!(keys(&shown), [""; 0]);
    assert_eq!(shown.points, points(6, 1, 1));
    let other = look(&vela, &training(vec![skill("Telekinesis")]));
    assert_eq!(keys(&other), ["discipline/Telekinesis"]);
    let offers = shown.offers.iter().map(|offer| &offer.what);
    let offered: Vec<_> = offers
        .filter(|what| matches!(what, What::Skill(name) if name.starts_with("Tele")))
        .collect();
    assert_eq!(offered, [&What::Skill("Telepathy".into())]);
    // And the focus for psychics is about that one.
    let trained = look(&vela, &training(vec![focus("Psychic Training", &[])]));
    assert!(
        trained
            .sheet
            .skills
            .iter()
            .any(|l| l.name == "Telepathy" && l.level == 1)
    );
    // The point for psychic skills isn't for others.
    let warrior = new(ClassChoice::PsychicWarrior);
    let gains = vec![
        focus("Die Hard", &[]),
        skill("Stab"),
        skill("Punch"),
        skill("Work"),
    ];
    let shown = look(&warrior, &level_up(&[1, 1], gains));
    assert_eq!(keys(&shown), ["points/1"]);
    assert_eq!(shown.points, points(0, 0, 1));
}

#[test]
fn others_learn_no_psychic_skills() {
    let vela = new(ClassChoice::Warrior);
    let gains = vec![focus("Die Hard", &[]), skill("Telepathy")];
    let shown = look(&vela, &level_up(&[1, 1], gains));
    assert_eq!(keys(&shown), ["discipline/Telepathy"]);
}

#[test]
fn skills_have_a_minimum_level() {
    let mut vela = new(ClassChoice::Warrior);
    let two = level_up(&[1, 1], vec![focus("Die Hard", &[]), skill("Shoot")]);
    let shown = look(&vela, &two);
    assert_eq!(keys(&shown), ["skill-level/Shoot/2"]);
    assert_eq!(notes(&shown), ["Shoot-2 needs character level 3"]);
    assert_eq!(status(&shown, AdvanceStep::Points), Status::BreaksRule);
    assert!(!shown.ready);
    rise(&mut vela, 3);
    take(&mut vela, training(vec![skill("Shoot")]));
    rise(&mut vela, 5);
    let three = training(vec![skill("Shoot")]);
    assert_eq!(keys(&look(&vela, &three)), ["skill-level/Shoot/3"]);
    rise(&mut vela, 6);
    take(&mut vela, three);
    assert_eq!(now(&vela).points, points(15 - 3 - 4, 0, 0));
}

/// The book's three points of a focus ignore the minimum, so the order makes a difference.
#[test]
fn gains_count_in_their_order() {
    let mut creation = of_class(ClassChoice::Psychic);
    creation.foci.free = made::focus("Alert");
    let vela = Character::new(creation);
    let shoot = |sheet: &Sheet| {
        let line = sheet.skills.iter().find(|line| line.name == "Shoot");
        line.map(|line| line.level)
    };
    assert_eq!(shoot(&now(&vela).sheet), None);
    let gunslinger = || focus("Gunslinger", &[]);
    let first = vec![skill("Shoot"), gunslinger()];
    let last = vec![gunslinger(), skill("Shoot")];
    // Level 0 for 1 point, then level 1 for two of the three.
    let shown = look(&vela, &level_up(&[1, 1], first));
    assert_eq!((shoot(&shown.sheet), keys(&shown)), (Some(1), vec![]));
    assert_eq!(shown.points.credit, named(&[("Shoot", 1)]));
    // Levels 0 and 1 take all three, and level 2 costs 3 more, with 2 there.
    let shown = look(&vela, &level_up(&[1, 1], last));
    assert_eq!(keys(&shown), ["skill-level/Shoot/2", "points/1"]);
    // A skill at level 1 rises to 2, even for a level 2 character.
    let vela = new(ClassChoice::Warrior);
    let shown = look(&vela, &level_up(&[1, 1], vec![gunslinger()]));
    assert_eq!(
        shoot(&shown.sheet),
        Some(1),
        "level 2 of a focus gives no skill"
    );
    let shown = look(
        &vela,
        &level_up(&[1, 1], vec![skill("Sneak"), focus("Assassin", &[])]),
    );
    assert!(skills(&shown.sheet).contains(&"Sneak-2".into()));
    assert_eq!(keys(&shown), [""; 0]);
}

#[test]
fn a_focus_for_a_skill_at_level_4_helps_another() {
    let mut vela = new(ClassChoice::Psychic);
    rise(&mut vela, 9);
    let know = || skill("Know");
    take(&mut vela, training(vec![know(), know(), know()]));
    let specialist = |instead: &[(&str, &str)]| {
        let picks = [&[("skill", "Know")], instead].concat();
        level_up(&[1; 10], vec![focus("Specialist", &picks)])
    };
    let shown = look(&vela, &specialist(&[]));
    assert_eq!(status(&shown, AdvanceStep::Focus), Status::Unfinished);
    let slot = (shown.gains[0].slots.iter())
        .find(|slot| slot.key == "instead")
        .unwrap();
    assert!(!slot.options.contains(&"Know".into()));
    assert!(slot.options.contains(&"Talk".into()));
    take(&mut vela, specialist(&[("instead", "Talk")]));
    assert!(skills(&now(&vela).sheet).contains(&"Talk-1".into()));
}

/// The book moves the points of a focus taken at level 4, but not what's left of earlier ones.
#[test]
fn nothing_is_left_for_a_skill_at_level_4() {
    let mut vela = new(ClassChoice::Warrior);
    let stab = || skill("Stab");
    take(&mut vela, level_up(&[1; 2], vec![focus("Armsman", &[])]));
    take(&mut vela, level_up(&[1; 3], vec![stab()]));
    rise(&mut vela, 6);
    take(&mut vela, training(vec![stab()]));
    take(
        &mut vela,
        level_up(&[1; 7], vec![focus("Savage Fray", &[])]),
    );
    assert_eq!(now(&vela).points.credit, named(&[("Stab", 3)]));
    rise(&mut vela, 9);
    // 3 and 3 pay for level 4, with 1 to spare.
    let assault = focus("Shocking Assault", &[("skill", "Stab")]);
    take(&mut vela, level_up(&[1; 10], vec![assault]));
    assert!(skills(&now(&vela).sheet).contains(&"Stab-4".into()));
    assert_eq!(now(&vela).points.credit, named(&[]));
}

#[test]
fn a_technique_comes_with_each_level_of_a_psychic_skill() {
    let mut vela = new(ClassChoice::Psychic);
    rise(&mut vela, 3);
    let gains = vec![
        power("Telepathy", ("technique/Telepathy/1", "Facile Mind")),
        skill("Telepathy"),
    ];
    let shown = look(&vela, &training(gains));
    assert_eq!(status(&shown, AdvanceStep::Points), Status::Unfinished);
    assert_eq!(notes(&shown), ["Telepathy-2: choose a technique"]);
    let slot = &shown.gains[1].slots[0];
    // Of equal or lesser level, and only what's new.
    assert_eq!(
        slot.options,
        ["Transmit Thought", "Far Thought", "Suppress Cognition"]
    );

    // Bought ones cost their level and need that level of the skill.
    let far = look(&vela, &training(vec![technique("Far Thought")]));
    assert_eq!(keys(&far), ["technique-level/Far Thought"]);
    assert_eq!(far.points, points(4 + 2 - 2, 0, 0));
    let known = look(&vela, &training(vec![technique("Telepathic Contact")]));
    assert_eq!(status(&known, AdvanceStep::Points), Status::Unfinished);
}

#[test]
fn attributes_rise_five_times_at_most() {
    let mut vela = new(ClassChoice::Warrior);
    let wisdom = || boost(Attribute::Wisdom);
    let three = vec![focus("Die Hard", &[]), wisdom(), wisdom(), wisdom()];
    let shown = look(&vela, &level_up(&[1, 1], three));
    assert_eq!(keys(&shown), ["boost-level/3", "points/3"]);
    rise(&mut vela, 9);
    take(&mut vela, training(vec![wisdom(); 5]));
    assert_eq!(now(&vela).points.general, 24 - 15);
    let shown = look(&vela, &training(vec![wisdom()]));
    assert_eq!(keys(&shown), ["boosts/6"]);
    // 18 is the end, whoever allows it.
    let shown = look(&vela, &training(vec![boost(Attribute::Intelligence)]));
    assert!(notes(&shown).contains(&"Intelligence is 18 already"));
    assert!(!shown.ready);
}

#[test]
fn constitution_counts_from_the_next_roll() {
    let mut vela = new(ClassChoice::Warrior);
    let gains = vec![focus("Alert", &[]), boost(Attribute::Constitution)];
    take(&mut vela, level_up(&[3, 3], gains));
    assert_eq!(hit_points(&now(&vela).sheet), 6 + 4);
    take(&mut vela, level_up(&[3, 3, 3], vec![]));
    assert_eq!(hit_points(&now(&vela).sheet), 9 + 3 + 6);
}

#[test]
fn a_wild_talent_can_come_later() {
    let mut vela = new(ClassChoice::Warrior);
    let first = focus("Wild Psychic Talent", &[("discipline", "Biopsionics")]);
    let shown = look(&vela, &level_up(&[1, 1], vec![first]));
    // None of its techniques stands alone, so there's nothing more to choose.
    assert_eq!(shown.gains[0].slots.len(), 1);
    assert_eq!(shown.sheet.techniques, ["Psychic Succor"]);
    let first = [
        ("discipline", "Telepathy"),
        ("ability/Telepathy", "Telepathic Contact"),
    ];
    take(
        &mut vela,
        level_up(&[1, 1], vec![focus("Wild Psychic Talent", &first)]),
    );
    assert_eq!(now(&vela).sheet.effort.unwrap().value(), 1);
    rise(&mut vela, 4);
    // The second may build on the first.
    let second = [
        ("discipline", "Telepathy"),
        ("ability/Telepathy", "Facile Mind"),
    ];
    take(
        &mut vela,
        level_up(&[1; 5], vec![focus("Wild Psychic Talent", &second)]),
    );
    let sheet = now(&vela).sheet;
    assert_eq!(sheet.effort.unwrap().value(), 2);
    assert_eq!(sheet.techniques, ["Facile Mind", "Telepathic Contact"]);
}

#[test]
fn foci_come_at_their_levels() {
    let mut vela = new(ClassChoice::Warrior);
    let none = look(&vela, &level_up(&[1, 1], vec![]));
    assert_eq!(status(&none, AdvanceStep::Focus), Status::ToDo);
    let two = vec![focus("Die Hard", &[]), focus("Ironhide", &[])];
    assert_eq!(
        keys(&look(&vela, &level_up(&[1, 1], two))),
        ["extra-focus/Ironhide"]
    );
    rise(&mut vela, 2);
    let extra = look(&vela, &level_up(&[1; 3], vec![focus("Ironhide", &[])]));
    assert_eq!(keys(&extra), ["extra-focus/Ironhide"]);
    let plain = look(&vela, &level_up(&[1; 3], vec![]));
    assert!(plain.steps.iter().all(|s| s.step != AdvanceStep::Focus));
    let third = vec![focus("Die Hard", &[]), focus("Die Hard", &[])];
    rise(&mut vela, 4);
    let shown = look(&vela, &level_up(&[1; 5], third));
    assert!(notes(&shown).contains(&"Die Hard has no level 3"));
    let wrong = look(
        &vela,
        &level_up(&[1; 5], vec![focus("Psychic Training", &[])]),
    );
    assert!(keys(&wrong).contains(&"audience/Psychic Training"));
}

#[test]
fn a_repeatable_focus_says_which_one_rises() {
    let mut vela = new(ClassChoice::Warrior);
    take(
        &mut vela,
        level_up(&[1; 2], vec![focus("Specialist", &[("skill", "Talk")])]),
    );
    rise(&mut vela, 4);
    let mut again = focus("Specialist", &[("skill", "Sneak")]);
    again.what = What::Focus(FocusChoice {
        name: "Specialist".into(),
        again: true,
    });
    take(&mut vela, level_up(&[1; 5], vec![again.clone()]));
    take(&mut vela, level_up(&[1; 6], vec![]));
    let twice = look(&vela, &level_up(&[1; 7], vec![again]));
    assert_eq!(keys(&twice), ["twice/Specialist/Sneak"]);
    let second = level_up(&[1; 7], vec![focus("Specialist", &[("which", "Sneak")])]);
    take(&mut vela, second);
    let foci = now(&vela).sheet.foci;
    let of = |skill: &str| {
        foci.iter()
            .find(|f| f.detail.as_deref() == Some(skill))
            .unwrap()
    };
    assert_eq!((of("Talk").level, of("Sneak").level), (1, 2));
}

#[test]
fn ironhide_grows_with_the_level() {
    let mut creation = of_class(ClassChoice::Warrior);
    creation.equipment = Some(dataslab_core::creation::Equipment::Credits {
        dice: [Some(1), Some(1)],
        bought: vec![],
    });
    let mut vela = Character::new(creation);
    take(&mut vela, level_up(&[1, 1], vec![focus("Ironhide", &[])]));
    let armor_class = |vela: &Character| now(vela).sheet.armor_class.unwrap().value();
    // 15 and half the level, rounded up, and 1 from Dexterity 14.
    assert_eq!(armor_class(&vela), 15 + 1 + 1);
    take(&mut vela, level_up(&[1; 3], vec![]));
    assert_eq!(armor_class(&vela), 15 + 2 + 1);
}

#[test]
fn the_dice_have_to_be_there() {
    let vela = new(ClassChoice::Warrior);
    let gains = || vec![focus("Die Hard", &[])];
    let status = |dice: &[Option<u8>]| {
        let event = Event::LevelUp {
            dice: dice.to_vec(),
            gains: gains(),
            accepted: BTreeMap::new(),
        };
        let shown = look(&vela, &event);
        assert_eq!(shown.ready, obstacles(&vela, &event, &CONTENT).is_empty());
        status(&shown, AdvanceStep::HitPoints)
    };
    assert_eq!(status(&[]), Status::ToDo);
    assert_eq!(status(&[Some(3)]), Status::Unfinished);
    assert_eq!(status(&[Some(3), None]), Status::Unfinished);
    assert_eq!(status(&[Some(3), Some(7)]), Status::Unfinished);
    assert_eq!(status(&[Some(3), Some(3), Some(3)]), Status::Unfinished);
    assert_eq!(status(&[Some(3), Some(3)]), Status::Done);
}

#[test]
fn what_breaks_a_rule_needs_the_gm() {
    let mut vela = new(ClassChoice::Warrior);
    let gains = vec![focus("Die Hard", &[]), skill("Shoot"), skill("Talk")];
    let mut event = level_up(&[1, 1], gains);
    assert_eq!(obstacles(&vela, &event, &CONTENT).len(), 2);
    let Event::LevelUp { accepted, .. } = &mut event else {
        unreachable!()
    };
    accepted.insert("skill-level/Shoot/2".into(), "Trained by a master".into());
    accepted.insert("points/2".into(), "Reward".into());
    assert_eq!(
        status(&look(&vela, &event), AdvanceStep::Points),
        Status::Allowed
    );
    take(&mut vela, event);
    // What the GM gave isn't owed.
    assert_eq!(now(&vela).points, points(0, 0, 0));
    let history = now(&vela).history;
    assert!(
        history[0]
            .notes
            .iter()
            .any(|n| n.accepted.as_deref() == Some("Reward"))
    );
}

#[test]
fn only_finished_characters_advance() {
    let mut creation = of_class(ClassChoice::Warrior);
    pick(&mut creation, "free skill", &[]);
    let event = level_up(&[1, 1], vec![focus("Die Hard", &[])]);
    let character = Character::new(creation);
    assert_eq!(obstacles(&character, &event, &CONTENT).len(), 1);
    assert!(obstacles(&Character::default(), &event, &CONTENT).len() > 1);
    // It never fails, whatever is in a file.
    let nonsense = vec![
        skill("Cooking"),
        technique("Nothing"),
        focus("Nobody", &[]),
        Gain::default(),
    ];
    for dice in [vec![], vec![0, 99], vec![6; 300]] {
        let mut character = Character::default();
        for _ in 0..300 {
            character.events.push(level_up(&dice, nonsense.clone()));
        }
        character.events.extend(vec![Event::Undo; 301]);
        assert_eq!(now(&character).level, 1);
        character.events.push(training(nonsense.clone()));
        now(&character);
    }
}

#[test]
fn training_needs_something_to_learn() {
    let mut vela = new(ClassChoice::Warrior);
    rise(&mut vela, 2);
    let empty = training(vec![]);
    assert!(!look(&vela, &empty).ready);
    assert!(!obstacles(&vela, &empty, &CONTENT).is_empty());
    // Saving the points of a new level is fine.
    let saving = look(&vela, &level_up(&[1; 3], vec![]));
    assert_eq!(status(&saving, AdvanceStep::Points), Status::Optional);
    assert!(saving.ready);
}

#[test]
fn beyond_level_10_the_gm_decides() {
    let mut vela = new(ClassChoice::Warrior);
    rise(&mut vela, 10);
    let shown = look(&vela, &level_up(&[1; 11], vec![]));
    assert_eq!(keys(&shown), ["level/11"]);
}

#[test]
fn undo_brings_back_the_state_before() {
    let mut vela = new(ClassChoice::Warrior);
    assert!(!obstacles(&vela, &Event::Undo, &CONTENT).is_empty());
    assert!(!vela.has_advanced());
    let start = now(&vela);
    take(&mut vela, level_up(&[6, 6], vec![focus("Die Hard", &[])]));
    let second = now(&vela);
    take(&mut vela, training(vec![skill("Stab")]));
    assert!(vela.has_advanced());

    let same = |a: &Career, b: &Career| {
        assert_eq!(
            (&a.sheet, &a.points, a.level),
            (&b.sheet, &b.points, b.level)
        );
    };
    vela.events.push(Event::Undo);
    same(&now(&vela), &second);
    vela.events.push(Event::Undo);
    same(&now(&vela), &start);
    assert!(!vela.has_advanced());
    assert!(!obstacles(&vela, &Event::Undo, &CONTENT).is_empty());

    // Another way from there. Both are still in the history.
    take(&mut vela, level_up(&[1, 1], vec![focus("Alert", &[])]));
    assert_eq!(hit_points(&now(&vela).sheet), 7);
    let history = now(&vela).history;
    let undone: Vec<bool> = history.iter().map(|line| line.undone).collect();
    assert_eq!(undone, [true, true, false]);
    assert_eq!(history[0].title, "Level 2");
    assert_eq!(history[1].title, "Training");
    assert_eq!(history[1].lines, ["Stab-0 for 1 point"]);
    assert_eq!(
        history[2].lines,
        ["Rolled 1 and 1: 7 hit points", "Alert 1: Notice-1"]
    );
}

/// Follows the offers wherever chance leads. What's offered without a problem has to be by the book.
#[test]
fn offers_and_checks_agree() {
    let mut seed = 7_u64;
    let mut below = |n: usize| {
        // Numerical Recipes' generator, good enough here.
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for class in [
        ClassChoice::Expert,
        ClassChoice::Psychic,
        ClassChoice::Warrior,
        ClassChoice::ExpertPsychic,
        ClassChoice::ExpertWarrior,
        ClassChoice::PsychicWarrior,
    ] {
        for _ in 0..6 {
            let mut vela = new(class);
            for level in 2..=10_u8 {
                let dice: Vec<u8> = (0..level).map(|_| below(6) as u8 + 1).collect();
                let mut gains: Vec<Gain> = Vec::new();
                for turn in 0..5 {
                    let shown = look(&vela, &level_up(&dice, gains.clone()));
                    let focus = turn == 0 && [2, 5, 7, 10].contains(&level);
                    let offers: Vec<_> = (if focus { &shown.foci } else { &shown.offers }.iter())
                        .filter(|offer| offer.problem.is_none())
                        .collect();
                    if offers.is_empty() {
                        break;
                    }
                    gains.push(gain(offers[below(offers.len())].what.clone(), &[]));
                    // Choosing one thing can open another choice.
                    loop {
                        let shown = look(&vela, &level_up(&dice, gains.clone()));
                        let open = (shown.gains.last().unwrap().slots.iter())
                            .find(|slot| slot.chosen.is_none());
                        let Some(slot) = open else { break };
                        let chosen = slot.options[below(slot.options.len())].clone();
                        let last = gains.last_mut().unwrap();
                        last.picks.insert(slot.key.clone(), chosen);
                    }
                }
                let event = level_up(&dice, gains);
                let shown = look(&vela, &event);
                let taken_twice = keys(&shown).iter().all(|key| key.starts_with("twice/"));
                if !shown.ready && taken_twice {
                    // Only known once the skill is chosen.
                    assert!(!keys(&shown).is_empty());
                    break;
                }
                let before = now(&vela);
                take(&mut vela, event);
                let mut undone = vela.clone();
                undone.events.push(Event::Undo);
                let undone = now(&undone);
                assert_eq!((undone.sheet, undone.points), (before.sheet, before.points));
            }
        }
    }
}

// Lost attribute points

fn harm(attribute: Attribute, points: i32) -> Event {
    Event::Harm {
        attribute,
        points,
        what: "Radiation".into(),
    }
}

/// Page 58: "they lose any excess maximum hit points their former modifier granted".
#[test]
fn losing_constitution_takes_hit_points() {
    let mut creation = of_class(ClassChoice::Warrior);
    creation.attributes = Some(dataslab_core::creation::AttributeChoice::Rolled {
        scores: [10, 14, 14, 10, 10, 10].map(Some),
        raised: None,
    });
    let mut vela = Character::new(creation);
    let points = |vela: &Character| now(vela).sheet.hit_points.unwrap().value();
    // Rolled 4, and 2 from the class.
    assert_eq!(points(&vela), 4 + 1 + 2);
    take(&mut vela, level_up(&[3, 4], vec![focus("Alert", &[])]));
    assert_eq!(points(&vela), 7 + 2 + 4);

    take(&mut vela, harm(Attribute::Constitution, 1));
    let sheet = now(&vela).sheet;
    let constitution = &sheet.attributes[2];
    assert_eq!(constitution.score.as_ref().unwrap().value(), 13);
    assert_eq!(constitution.modifier, Some(0));
    assert_eq!(points(&vela), 7 + 4);
    // Below 8, the modifier is a penalty, but a die still counts at least 1.
    take(&mut vela, harm(Attribute::Constitution, 6));
    assert_eq!(points(&vela), 5 + 4);

    // Hit dice rolled meanwhile count with the modifier of then.
    take(&mut vela, level_up(&[3, 3, 3], vec![]));
    assert_eq!(points(&vela), 6 + 6);
    take(&mut vela, harm(Attribute::Constitution, -7));
    // 13 from level 2 are more than 12 now, so the low roll gives 1.
    assert_eq!(points(&vela), 14);
    let last = now(&vela).history.pop().unwrap();
    assert_eq!(last.title, "Regained 7 Constitution");
    assert_eq!(last.lines, ["Constitution 14: Radiation"]);

    take_back(&mut vela);
    assert_eq!(points(&vela), 12);
}

#[track_caller]
fn take_back(vela: &mut Character) {
    assert!(obstacles(vela, &Event::Undo, &CONTENT).is_empty());
    vela.events.push(Event::Undo);
}

#[test]
fn attributes_have_their_limits() {
    let vela = new(ClassChoice::Warrior);
    let why = |attribute, points| obstacles(&vela, &harm(attribute, points), &CONTENT);
    // Strength 10.
    assert!(why(Attribute::Strength, 7).is_empty());
    assert!(why(Attribute::Strength, 8)[0].contains("below 3"));
    assert!(why(Attribute::Strength, 0)[0].contains("0 points"));
    assert!(why(Attribute::Strength, -1)[0].contains("lost"));
    assert!(why(Attribute::Strength, i32::MAX)[0].contains("below 3"));
    assert!(!why(Attribute::Strength, i32::MIN).is_empty());
}

/// Nothing is known about single dice there.
#[test]
fn losing_constitution_after_an_import() {
    use dataslab_core::snapshot::Snapshot;
    let mut vela = Character::new(Snapshot {
        name: "Test".into(),
        background: Some("Soldier".into()),
        class: Some(ClassChoice::Warrior),
        level: 3,
        scores: [10, 10, 14, 10, 10, 10].map(Some),
        boosts: Some(0),
        unspent: Some(Points::default()),
        hit_points: Some(20),
        credits: Some(0),
        ..Snapshot::default()
    });
    take(&mut vela, harm(Attribute::Constitution, 1));
    // The former modifier gave 1 for each of the 3 dice.
    assert_eq!(now(&vela).sheet.hit_points.unwrap().value(), 17);
    take(&mut vela, harm(Attribute::Constitution, -1));
    assert_eq!(now(&vela).sheet.hit_points.unwrap().value(), 20);
}
