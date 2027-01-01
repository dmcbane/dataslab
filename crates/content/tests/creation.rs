//! Makes characters with the content of the free edition. Expected numbers are worked out by hand from the book.

use dataslab_content::built_in;
use dataslab_core::content::Content;
use dataslab_core::creation::{
    AttributeChoice, ClassChoice, Creation, Equipment, FocusChoice, Purchase, Review, Status, Step,
    Table, TableRoll, Training, review,
};
use dataslab_core::{Attribute, Total};

fn content() -> Content {
    built_in().unwrap_or_else(|problems| panic!("{problems}"))
}

fn check(creation: &Creation) -> Review {
    review(creation, &content())
}

fn pick(creation: &mut Creation, key: &str, chosen: &[&str]) {
    let chosen = chosen.iter().map(ToString::to_string).collect();
    creation.picks.insert(key.into(), chosen);
}

fn focus(name: &str) -> Option<FocusChoice> {
    Some(FocusChoice {
        name: name.into(),
        again: false,
    })
}

fn array(scores: [u8; 6]) -> Option<AttributeChoice> {
    Some(AttributeChoice::Array {
        scores: scores.map(Some),
    })
}

#[track_caller]
fn status(review: &Review, step: Step) -> Status {
    review.steps.iter().find(|s| s.step == step).unwrap().status
}

fn notes(review: &Review, step: Step) -> Vec<&str> {
    let report = review.steps.iter().find(|s| s.step == step).unwrap();
    report.notes.iter().map(|note| note.text.as_str()).collect()
}

fn skills(review: &Review) -> Vec<(&str, u8)> {
    let lines = review.sheet.skills.iter();
    lines.map(|line| (line.name.as_str(), line.level)).collect()
}

#[track_caller]
fn options<'a>(review: &'a Review, key: &str) -> Vec<&'a str> {
    let slot = review.slots.iter().find(|slot| slot.key == key);
    let slot = slot.unwrap_or_else(|| panic!("no slot {key}"));
    slot.options.iter().map(String::as_str).collect()
}

fn has_slot(review: &Review, key: &str) -> bool {
    review.slots.iter().any(|slot| slot.key == key)
}

fn value(total: &Option<Total>) -> i32 {
    total.as_ref().expect("a number").value()
}

#[track_caller]
fn all_done(review: &Review) {
    for step in &review.steps {
        assert!(
            matches!(step.status, Status::Done | Status::Optional),
            "{:?} is {:?}: {:?}",
            step.step,
            step.status,
            step.notes
        );
    }
}

/// The numbers of the book's example, which runs through its whole chapter.
fn scholar() -> Creation {
    let mut made = Creation {
        name: "Test Scholar".into(),
        attributes: Some(AttributeChoice::Rolled {
            scores: [10, 4, 13, 16, 8, 7].map(Some),
            raised: Some(Attribute::Dexterity),
        }),
        background: Some("Scholar".into()),
        training: Some(Training::Roll {
            rolls: vec![
                TableRoll {
                    table: Table::Growth,
                    result: 2,
                },
                TableRoll {
                    table: Table::Learning,
                    result: 4,
                },
                TableRoll {
                    table: Table::Learning,
                    result: 8,
                },
            ],
        }),
        class: Some(ClassChoice::Warrior),
        hit_die: Some(4),
        equipment: Some(Equipment::Package {
            name: "Soldier".into(),
        }),
        ..Creation::default()
    };
    made.foci.free = focus("Sniper");
    made.foci.warrior = focus("Gunslinger");
    pick(
        &mut made,
        "Scholar/growth/1/2",
        &["Intelligence", "Intelligence"],
    );
    pick(&mut made, "free skill", &["Sneak"]);
    made
}

#[test]
fn the_example_of_the_book() {
    let content = content();
    let scholar_table = &content
        .backgrounds
        .iter()
        .find(|b| b.name == "Scholar")
        .unwrap();
    // The example names results, not numbers.
    assert_eq!(scholar_table.growth[1].to_string(), "+2 mental");

    let review = check(&scholar());
    let scores: Vec<i32> = review
        .sheet
        .attributes
        .iter()
        .map(|a| value(&a.score))
        .collect();
    assert_eq!(scores, [10, 14, 13, 18, 8, 7]);
    let learned = |n: usize| scholar_table.learning[n - 1].to_string();
    assert_eq!((learned(4).as_str(), learned(8).as_str()), ("Know", "Talk"));
    assert_eq!(
        skills(&review),
        [("Know", 1), ("Shoot", 1), ("Sneak", 0), ("Talk", 0)]
    );
    assert_eq!(value(&review.sheet.attack_bonus), 1);
    assert_eq!(value(&review.sheet.physical), 15);
    assert_eq!(value(&review.sheet.evasion), 13);
    assert_eq!(value(&review.sheet.mental), 15);
    assert_eq!(value(&review.sheet.hit_points), 6);
    assert!(review.sheet.effort.is_none());
    all_done(&review);
}

#[test]
fn attacks_and_armor() {
    let sheet = check(&scholar()).sheet;
    // Woven body armor and Dexterity 14.
    assert_eq!(value(&sheet.armor_class), 16);
    let attack = |name: &str| sheet.attacks.iter().find(|a| a.name == name).unwrap();
    // Attack bonus 1, Shoot 1, Dexterity 1. Gunslinger adds Shoot to the damage.
    let rifle = attack("Combat Rifle");
    assert_eq!(value(&rifle.hit), 3);
    assert_eq!(rifle.damage, "1d12+2");
    // Never trained in Stab.
    let knife = attack("Knife");
    assert_eq!(value(&knife.hit), 0);
    assert_eq!(knife.damage, "1d4+1");
    assert_eq!(knife.shock.as_deref(), Some("2 to AC 15 or less"));
    assert_eq!(sheet.credits, Some(100));
}

#[test]
fn energy_weapons_shields_and_ironhide() {
    let mut made = scholar();
    made.equipment = Some(Equipment::Package {
        name: "Thief".into(),
    });
    let sheet = check(&made).sheet;
    let laser = sheet
        .attacks
        .iter()
        .find(|a| a.name == "Laser Pistol")
        .unwrap();
    assert_eq!(value(&laser.hit), 4);

    made.equipment = Some(Equipment::Package {
        name: "Barbarian".into(),
    });
    // Hide 13, the shield is no better so it adds 1, Dexterity 1.
    assert_eq!(value(&check(&made).sheet.armor_class), 15);
    made.foci.warrior = focus("Ironhide");
    // 15 and half the level instead of the hide.
    assert_eq!(value(&check(&made).sheet.armor_class), 18);
}

#[test]
fn nothing_chosen_yet() {
    let review = check(&Creation::default());
    for step in [
        Step::Attributes,
        Step::Background,
        Step::Class,
        Step::Foci,
        Step::FreeSkill,
        Step::HitPoints,
        Step::Equipment,
        Step::Identity,
    ] {
        assert_eq!(status(&review, step), Status::ToDo, "{step:?}");
        assert!(!notes(&review, step).is_empty(), "{step:?} says nothing");
    }
    assert_eq!(status(&review, Step::Powers), Status::Optional);
    assert_eq!(notes(&review, Step::Class), ["Choose a class"]);
    assert!(review.sheet.hit_points.is_none());
}

#[test]
fn a_goal_is_optional() {
    let review = check(&scholar());
    assert_eq!(status(&review, Step::Identity), Status::Done);
    assert_eq!(notes(&review, Step::Identity), ["No goal yet"]);
}

#[test]
fn the_array() {
    let mut made = scholar();
    made.attributes = Some(AttributeChoice::Array {
        scores: [Some(14), Some(12), None, None, None, None],
    });
    let review = check(&made);
    assert_eq!(status(&review, Step::Attributes), Status::Unfinished);
    assert_eq!(
        notes(&review, Step::Attributes),
        ["4 scores left to assign"]
    );

    made.attributes = array([14, 14, 11, 10, 9, 7]);
    let review = check(&made);
    assert_eq!(status(&review, Step::Attributes), Status::BreaksRule);
    assert_eq!(
        notes(&review, Step::Attributes),
        ["The array has 14, 12, 11, 10, 9 and 7, each once"]
    );
}

#[test]
fn rolled_scores() {
    let mut made = scholar();
    let mut roll = |scores, raised| {
        made.attributes = Some(AttributeChoice::Rolled { scores, raised });
        check(&made)
    };
    let review = roll([Some(10), Some(11), None, Some(9), Some(9), Some(9)], None);
    assert_eq!(notes(&review, Step::Attributes), ["1 score left to roll"]);
    let review = roll([2, 11, 12, 9, 9, 9].map(Some), None);
    assert_eq!(
        notes(&review, Step::Attributes),
        ["Strength can't be 2, three dice show 3 to 18"]
    );
    assert_eq!(status(&review, Step::Attributes), Status::Unfinished);
    let review = roll([15, 11, 12, 9, 9, 9].map(Some), Some(Attribute::Strength));
    assert_eq!(
        notes(&review, Step::Attributes),
        ["Changing Strength to 14 lowers it"]
    );
}

#[test]
fn growth_stops_at_18() {
    let mut made = scholar();
    made.attributes = Some(AttributeChoice::Rolled {
        scores: [10, 10, 10, 17, 8, 7].map(Some),
        raised: None,
    });
    let review = check(&made);
    assert_eq!(value(&review.sheet.attributes[3].score), 18);
    assert_eq!(status(&review, Step::Background), Status::BreaksRule);
    assert_eq!(
        notes(&review, Step::Background),
        ["Intelligence can't go above 18, so 1 point is lost"]
    );
    // Split between two instead.
    pick(&mut made, "Scholar/growth/1/2", &["Intelligence", "Wisdom"]);
    let review = check(&made);
    assert_eq!(value(&review.sheet.attributes[4].score), 9);
    assert_eq!(status(&review, Step::Background), Status::Done);
}

#[test]
fn hit_points_use_constitution_after_growth() {
    let mut made = scholar();
    made.background = Some("Barbarian".into());
    made.training = Some(Training::Roll {
        rolls: vec![
            TableRoll {
                table: Table::Growth,
                result: 2
            };
            3
        ],
    });
    for roll in 1..=3 {
        pick(
            &mut made,
            &format!("Barbarian/growth/{roll}/2"),
            &["Constitution", "Constitution"],
        );
    }
    // Constitution 13 + 6 is 18 at most: 4 + 2 + 2.
    assert_eq!(value(&check(&made).sheet.hit_points), 8);
}

#[test]
fn quick_skills_include_the_free_skill() {
    let mut made = scholar();
    made.training = Some(Training::Quick);
    made.foci.free = focus("Alert");
    made.foci.warrior = focus("Die Hard");
    assert_eq!(
        skills(&check(&made)),
        [
            ("Administer", 0),
            ("Connect", 0),
            ("Know", 0),
            ("Notice", 0),
            ("Sneak", 0)
        ]
    );

    // A soldier chooses one combat skill, not two.
    made.background = Some("Soldier".into());
    let review = check(&made);
    assert_eq!(options(&review, "Soldier/free"), ["Punch", "Shoot", "Stab"]);
    assert_eq!(
        notes(&review, Step::Background),
        ["Soldier: choose a skill"]
    );
    pick(&mut made, "Soldier/free", &["Stab"]);
    let review = check(&made);
    assert_eq!(status(&review, Step::Background), Status::Done);
    assert_eq!(
        skills(&review),
        [
            ("Exert", 0),
            ("Notice", 0),
            ("Sneak", 0),
            ("Stab", 0),
            ("Survive", 0)
        ]
    );
    // Die Hard.
    assert_eq!(value(&review.sheet.hit_points), 8);
}

#[test]
fn picking_from_the_learning_table() {
    let mut made = scholar();
    made.training = Some(Training::Pick {
        learning: [Some(4), None],
    });
    let review = check(&made);
    assert_eq!(
        notes(&review, Step::Background),
        ["1 skill of the Learning table left to pick"]
    );

    let content = content();
    let (dilettante, any) = content
        .backgrounds
        .iter()
        .find_map(|b| {
            let any = b
                .learning
                .iter()
                .position(|pick| pick.to_string() == "any")?;
            Some((b.name.clone(), any as u8 + 1))
        })
        .unwrap();
    made.background = Some(dilettante);
    made.training = Some(Training::Pick {
        learning: [Some(any), Some(3)],
    });
    let review = check(&made);
    assert!(
        notes(&review, Step::Background).contains(&"\"Any Skill\" can only be rolled, not picked"),
        "{:?}",
        notes(&review, Step::Background)
    );
}

#[test]
fn a_third_pick_becomes_another_skill() {
    let mut made = scholar();
    made.training = Some(Training::Pick {
        learning: [Some(4), Some(4)],
    });
    let review = check(&made);
    let slot = "Scholar/learning/2/4/instead";
    assert!(!options(&review, slot).contains(&"Know"));
    assert!(!options(&review, slot).contains(&"Telepathy"));
    assert_eq!(
        notes(&review, Step::Background),
        ["Know is already at level 1: choose another skill instead"]
    );
    pick(&mut made, slot, &["Heal"]);
    let review = check(&made);
    assert_eq!(status(&review, Step::Background), Status::Done);
    assert!(skills(&review).contains(&("Heal", 0)));
}

#[test]
fn the_free_skill_cannot_go_above_1() {
    let mut made = scholar();
    pick(&mut made, "free skill", &["Shoot"]);
    let review = check(&made);
    assert!(!options(&review, "free skill").contains(&"Shoot"));
    assert_eq!(status(&review, Step::FreeSkill), Status::Unfinished);
    assert_eq!(
        notes(&review, Step::FreeSkill),
        ["Shoot is already at level 1: choose another skill"]
    );
}

#[test]
fn a_psychic() {
    let mut made = scholar();
    made.class = Some(ClassChoice::Psychic);
    made.foci.warrior = None;
    made.foci.free = focus("Psychic Training");
    pick(&mut made, "class/1", &["Telepathy"]);
    let review = check(&made);
    assert_eq!(status(&review, Step::Class), Status::Unfinished);

    pick(&mut made, "class/2", &["Metapsionics"]);
    pick(&mut made, "focus/free/Psychic Training", &["Metapsionics"]);
    let review = check(&made);
    // Metapsionics 1 needs a technique.
    assert_eq!(status(&review, Step::Powers), Status::Unfinished);
    assert!(options(&review, "technique/Metapsionics").contains(&"Mindtracing"));
    assert!(!has_slot(&review, "technique/Telepathy"));
    pick(&mut made, "technique/Metapsionics", &["Mindtracing"]);
    let review = check(&made);
    all_done(&review);
    // 1, skill 1, focus 1, Metapsionics at level 1 another 1, no modifier.
    assert_eq!(value(&review.sheet.effort), 4);
    assert_eq!(
        review.sheet.techniques,
        ["Mindtracing", "Psychic Refinement", "Telepathic Contact"]
    );
}

#[test]
fn the_same_discipline_twice_and_a_third_time() {
    let mut made = scholar();
    made.class = Some(ClassChoice::Psychic);
    made.foci.warrior = None;
    made.foci.free = focus("Psychic Training");
    for key in ["class/1", "class/2", "focus/free/Psychic Training"] {
        pick(&mut made, key, &["Telekinesis"]);
    }
    let review = check(&made);
    let instead = options(&review, "focus/free/Psychic Training/instead");
    assert!(instead.contains(&"Heal") && !instead.contains(&"Telepathy"));
}

#[test]
fn a_partial_psychic_has_one_discipline() {
    let mut made = scholar();
    made.class = Some(ClassChoice::ExpertPsychic);
    made.foci.warrior = None;
    made.foci.expert = focus("Healer");
    made.foci.free = focus("Psychic Training");
    pick(&mut made, "class/1", &["Biopsionics"]);
    let review = check(&made);
    assert!(!has_slot(&review, "class/2"));
    // Only one is possible, so it isn't asked for.
    assert!(!has_slot(&review, "focus/free/Psychic Training"));
    assert!(skills(&review).contains(&("Biopsionics", 1)));
    assert_eq!(
        notes(&review, Step::Powers),
        ["Biopsionics: choose a technique"]
    );
}

#[test]
fn free_foci_of_the_classes() {
    let mut made = scholar();
    made.foci.warrior = None;
    assert_eq!(
        notes(&check(&made), Step::Foci),
        ["Choose the free combat focus of the Warrior"]
    );
    made.foci.warrior = focus("Hacker");
    let review = check(&made);
    assert_eq!(status(&review, Step::Foci), Status::BreaksRule);
    assert_eq!(notes(&review, Step::Foci), ["Hacker isn't a combat focus"]);

    made.class = Some(ClassChoice::ExpertWarrior);
    made.foci.warrior = focus("Gunslinger");
    made.foci.expert = focus("Psychic Training");
    let found = check(&made);
    let found = notes(&found, Step::Foci);
    assert!(
        found.contains(&"Psychic Training isn't a non-combat focus"),
        "{found:?}"
    );
    assert!(
        found.contains(&"Psychic Training is only for psychics"),
        "{found:?}"
    );

    // An Expert's choices for a Warrior don't count, but aren't forgotten either.
    made.class = Some(ClassChoice::Psychic);
    let review = check(&made);
    assert_eq!(review.sheet.foci.len(), 1);
}

#[test]
fn both_levels_in_one_focus() {
    let mut made = scholar();
    made.class = Some(ClassChoice::Expert);
    made.foci.warrior = None;
    made.foci.free = focus("Healer");
    made.foci.expert = focus("Healer");
    let review = check(&made);
    assert_eq!(status(&review, Step::Foci), Status::Done);
    assert_eq!(review.sheet.foci.len(), 1);
    assert_eq!(review.sheet.foci[0].level, 2);
    // The bonus skill comes with level 1 only.
    assert!(skills(&review).contains(&("Heal", 0)));

    // A specialist can do that, or specialise in two skills.
    made.foci.free = focus("Specialist");
    made.foci.expert = focus("Specialist");
    pick(&mut made, "focus/free/Specialist", &["Fix"]);
    let review = check(&made);
    assert_eq!(review.sheet.foci[0].level, 2);
    assert_eq!(review.sheet.foci[0].detail.as_deref(), Some("Fix"));
    made.foci.expert = Some(FocusChoice {
        name: "Specialist".into(),
        again: true,
    });
    pick(&mut made, "focus/expert/Specialist", &["Pilot"]);
    let review = check(&made);
    assert_eq!(review.sheet.foci.len(), 2);
    pick(&mut made, "focus/expert/Specialist", &["Fix"]);
    assert_eq!(
        notes(&check(&made), Step::Foci),
        ["Specialist in Fix is taken twice"]
    );
}

#[test]
fn a_wild_talent() {
    let mut made = scholar();
    made.foci.free = focus("Wild Psychic Talent");
    let review = check(&made);
    assert_eq!(value(&review.sheet.effort), 1);
    assert_eq!(status(&review, Step::Powers), Status::Unfinished);
    pick(&mut made, "wild/1", &["Telekinesis"]);
    let review = check(&made);
    let powers = options(&review, "wild/1/Telekinesis");
    assert!(powers.contains(&"Telekinetic Manipulation") && powers.contains(&"Telekinetic Armory"));
    pick(&mut made, "wild/1", &["Biopsionics"]);
    // All level 1 techniques of Biopsionics build on others, such as the book's example Mastered Succor.
    let review = check(&made);
    assert!(!has_slot(&review, "wild/1/Biopsionics"));
    assert_eq!(status(&review, Step::Powers), Status::Done);
    assert_eq!(review.sheet.techniques, ["Psychic Succor"]);

    made.class = Some(ClassChoice::PsychicWarrior);
    let review = check(&made);
    assert!(notes(&review, Step::Foci).contains(&"Wild Psychic Talent isn't for psychics"));
}

#[test]
fn the_game_master_can_allow_it() {
    let mut made = scholar();
    made.foci.warrior = focus("Hacker");
    let review = check(&made);
    let foci = review.steps.iter().find(|s| s.step == Step::Foci).unwrap();
    let key = foci.notes[0].key.clone().expect("can be allowed");
    made.accepted.insert(key, "Fights with drones".into());
    let review = check(&made);
    assert_eq!(status(&review, Step::Foci), Status::Allowed);
    let foci = review.steps.iter().find(|s| s.step == Step::Foci).unwrap();
    assert_eq!(
        foci.notes[0].accepted.as_deref(),
        Some("Fights with drones")
    );

    // That was about Hacker, not about everything.
    made.foci.warrior = focus("Healer");
    assert_eq!(status(&check(&made), Step::Foci), Status::BreaksRule);
}

#[test]
fn what_is_missing_cannot_be_allowed() {
    for step in check(&Creation::default()).steps {
        for note in step.notes {
            assert_eq!(note.key, None, "{}", note.text);
        }
    }
}

#[test]
fn buying_gear() {
    let mut made = scholar();
    made.equipment = Some(Equipment::Credits {
        dice: [Some(3), None],
        bought: vec![],
    });
    assert_eq!(
        notes(&check(&made), Step::Equipment),
        ["Roll 2d6 for the credits"]
    );
    let buy = |item: &str, count| Purchase {
        item: item.into(),
        count,
    };
    made.equipment = Some(Equipment::Credits {
        dice: [Some(1), Some(2)],
        bought: vec![buy("Revolver", 1), buy("Ammo, 20 rounds", 2)],
    });
    let review = check(&made);
    assert_eq!(status(&review, Step::Equipment), Status::Done);
    assert_eq!(review.sheet.credits, Some(230));
    assert_eq!(review.sheet.attacks.len(), 1);

    made.equipment = Some(Equipment::Credits {
        dice: [Some(1), Some(2)],
        bought: vec![buy("Storm Armor", 1), buy("Stiletto charge", 1)],
    });
    let review = check(&made);
    assert_eq!(
        notes(&review, Step::Equipment),
        [
            "Stiletto charge has no price",
            "19700 credits too many are spent"
        ]
    );
}

#[test]
fn names_that_are_gone_are_reported() {
    let mut made = scholar();
    made.background = Some("Beekeeper".into());
    made.foci.free = focus("Honey");
    made.equipment = Some(Equipment::Package {
        name: "Hive".into(),
    });
    let review = check(&made);
    assert_eq!(
        notes(&review, Step::Background),
        ["There's no background called Beekeeper"]
    );
    assert_eq!(
        notes(&review, Step::Foci),
        ["There's no focus called Honey"]
    );
    assert_eq!(
        notes(&review, Step::Equipment),
        ["There's no package called Hive"]
    );
    for step in [Step::Background, Step::Foci, Step::Equipment] {
        assert_eq!(status(&review, step), Status::Unfinished);
    }
}

#[test]
fn a_hit_die_has_six_sides() {
    let mut made = scholar();
    made.hit_die = Some(7);
    let review = check(&made);
    assert_eq!(status(&review, Step::HitPoints), Status::Unfinished);
    assert_eq!(
        notes(&review, Step::HitPoints),
        ["A hit die shows 1 to 6, not 7"]
    );
    assert!(review.sheet.hit_points.is_none());
}

/// Every class can be finished, and says what its numbers are made of.
#[test]
fn every_class() {
    for (class, hit_points, attack, effort) in [
        (ClassChoice::Expert, 4, 0, None),
        (ClassChoice::Psychic, 4, 0, Some(1)),
        (ClassChoice::Warrior, 6, 1, None),
        (ClassChoice::ExpertPsychic, 4, 0, Some(1)),
        (ClassChoice::ExpertWarrior, 6, 1, None),
        (ClassChoice::PsychicWarrior, 6, 1, Some(1)),
    ] {
        let mut made = scholar();
        made.class = Some(class);
        made.foci.expert = focus("Healer");
        pick(&mut made, "class/1", &["Telepathy"]);
        pick(&mut made, "class/2", &["Precognition"]);
        let review = check(&made);
        all_done(&review);
        assert_eq!(value(&review.sheet.hit_points), hit_points, "{class:?}");
        assert_eq!(value(&review.sheet.attack_bonus), attack, "{class:?}");
        assert_eq!(
            review.sheet.effort.as_ref().map(Total::value),
            effort,
            "{class:?}"
        );
    }
}
