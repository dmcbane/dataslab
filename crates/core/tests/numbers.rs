//! Made-up characters, with results worked out by hand from the rulebook.

use dataslab_core::{
    Attribute, Attributes, Bonus, Class, Discipline, EncumbranceLevel, Error, HitPointRoll, Level,
    Load, Mix, Save, Score, SkillLevel, attack_bonus, carrying, maximum_effort, maximum_hit_points,
    save,
};

/// Strength, Dexterity, Constitution, Intelligence, Wisdom, Charisma.
fn attributes(scores: [u8; 6]) -> Attributes {
    Attributes::new(scores).unwrap()
}

fn level(n: u8) -> Level {
    Level::new(n).unwrap()
}

fn skill(n: u8) -> SkillLevel {
    SkillLevel::new(n).unwrap()
}

/// Hit dice of each level in turn, all with the same Constitution modifier.
fn rolls(constitution: i32, dice: &[&[u8]]) -> Vec<HitPointRoll> {
    dice.iter()
        .map(|d| HitPointRoll::new(d, constitution).unwrap())
        .collect()
}

const AVERAGE: [u8; 6] = [10; 6];

// Modifiers

#[test]
fn every_score_has_its_modifier() {
    let expected = [
        (3, -2),
        (4, -1),
        (7, -1),
        (8, 0),
        (13, 0),
        (14, 1),
        (17, 1),
        (18, 2),
    ];
    for (score, modifier) in expected {
        assert_eq!(Score::new(score).unwrap().modifier(), modifier, "{score}");
    }
}

#[test]
fn scores_out_of_range_are_errors() {
    for score in [0, 2, 19, 255] {
        assert_eq!(Score::new(score), Err(Error::Score(score)));
    }
}

#[test]
fn levels_out_of_range_are_errors() {
    assert_eq!(Level::new(0), Err(Error::Level));
    assert_eq!(SkillLevel::new(5), Err(Error::SkillLevel(5)));
}

// Saves

#[test]
fn saves_start_at_15_less_the_better_modifier() {
    // Modifiers +1, 0, -1, 0, -2, -1.
    let a = attributes([14, 10, 7, 10, 3, 5]);
    assert_eq!(save(Save::Physical, &a, level(1)).value(), 14);
    assert_eq!(save(Save::Evasion, &a, level(1)).value(), 15);
    assert_eq!(save(Save::Mental, &a, level(1)).value(), 16);
}

#[test]
fn saves_improve_by_one_a_level() {
    let a = attributes([10, 10, 10, 18, 10, 10]);
    assert_eq!(save(Save::Evasion, &a, level(1)).value(), 13);
    assert_eq!(save(Save::Evasion, &a, level(2)).value(), 12);
    assert_eq!(save(Save::Evasion, &a, level(10)).value(), 4);
}

#[test]
fn a_save_explains_itself() {
    let a = attributes([10, 10, 18, 10, 10, 10]);
    assert_eq!(
        save(Save::Physical, &a, level(3)).to_string(),
        "11 = 15 base - 2 Constitution - 2 level"
    );
}

#[test]
fn what_adds_nothing_is_not_mentioned() {
    let a = attributes(AVERAGE);
    assert_eq!(save(Save::Mental, &a, level(1)).to_string(), "15 = 15 base");
}

// Attack bonus

#[test]
fn attack_bonus_of_every_class() {
    let partial_warrior = Class::Adventurer(Mix::ExpertWarrior);
    let no_warrior = Class::Adventurer(Mix::ExpertPsychic(Discipline::Telepathy));
    for (class, at) in [
        (Class::Warrior, [(1, 1), (2, 2), (5, 5), (10, 10)]),
        (Class::Expert, [(1, 0), (2, 1), (5, 2), (10, 5)]),
        (Class::Psychic, [(1, 0), (2, 1), (5, 2), (10, 5)]),
        (no_warrior, [(1, 0), (2, 1), (5, 2), (10, 5)]),
        (partial_warrior, [(1, 1), (4, 3), (5, 4), (10, 7)]),
    ] {
        for (n, bonus) in at {
            assert_eq!(
                attack_bonus(class, level(n)).value(),
                bonus,
                "{class:?} at level {n}"
            );
        }
    }
}

// Effort

#[test]
fn only_psychics_have_effort() {
    let a = attributes([18; 6]);
    for class in [
        Class::Expert,
        Class::Warrior,
        Class::Adventurer(Mix::ExpertWarrior),
    ] {
        assert_eq!(maximum_effort(class, &a, &[], &[]), Ok(None));
    }
}

#[test]
fn effort_takes_the_highest_skill_and_the_better_modifier() {
    // Constitution +2, Wisdom -1.
    let a = attributes([10, 10, 18, 10, 7, 10]);
    let skills = [
        (Discipline::Metapsionics, skill(0)),
        (Discipline::Biopsionics, skill(1)),
    ];
    let effort = maximum_effort(Class::Psychic, &a, &skills, &[])
        .unwrap()
        .unwrap();
    assert_eq!(effort.value(), 4);
    assert_eq!(
        effort.to_string(),
        "4 = 1 base + 1 Biopsionics + 2 Constitution"
    );
}

#[test]
fn other_sources_add_to_effort() {
    let a = attributes(AVERAGE);
    let effort = maximum_effort(
        Class::Psychic,
        &a,
        &[(Discipline::Telekinesis, skill(0))],
        &[Bonus::new("Calm Mind", 1)],
    );
    assert_eq!(
        effort.unwrap().unwrap().to_string(),
        "2 = 1 base + 1 Calm Mind"
    );
}

#[test]
fn metapsionics_itself_raises_effort_at_levels_1_and_3() {
    let a = attributes(AVERAGE);
    for (n, expected) in [(0, 1), (1, 3), (2, 4), (3, 6), (4, 7)] {
        let skills = [(Discipline::Metapsionics, skill(n))];
        let effort = maximum_effort(Class::Psychic, &a, &skills, &[]);
        assert_eq!(effort.unwrap().unwrap().value(), expected, "level {n}");
    }
}

#[test]
fn metapsionics_counts_without_being_the_highest_skill() {
    let skills = [
        (Discipline::Biopsionics, skill(2)),
        (Discipline::Metapsionics, skill(1)),
    ];
    let effort = maximum_effort(Class::Psychic, &attributes(AVERAGE), &skills, &[]);
    assert_eq!(
        effort.unwrap().unwrap().to_string(),
        "4 = 1 base + 2 Biopsionics + 1 Metapsionics core technique"
    );
}

#[test]
fn a_partial_psychic_of_another_discipline_gets_nothing_from_metapsionics() {
    let skills = [
        (Discipline::Telepathy, skill(0)),
        (Discipline::Metapsionics, skill(3)),
    ];
    let a = attributes(AVERAGE);
    let effort = |own| {
        maximum_effort(Class::Adventurer(Mix::ExpertPsychic(own)), &a, &skills, &[])
            .unwrap()
            .unwrap()
            .value()
    };
    assert_eq!(effort(Discipline::Telepathy), 1);
    assert_eq!(effort(Discipline::Metapsionics), 6);
}

#[test]
fn effort_is_never_below_1() {
    // Constitution -1, Wisdom -2.
    let a = attributes([10, 10, 5, 10, 3, 10]);
    let effort = maximum_effort(
        Class::Psychic,
        &a,
        &[(Discipline::Telepathy, skill(0))],
        &[],
    );
    assert_eq!(
        effort.unwrap().unwrap().to_string(),
        "1 = 1 base - 1 Constitution + 1 minimum"
    );
}

#[test]
fn a_partial_psychic_uses_only_their_own_discipline() {
    let class = Class::Adventurer(Mix::PsychicWarrior(Discipline::Telepathy));
    let skills = [
        (Discipline::Precognition, skill(3)),
        (Discipline::Telepathy, skill(1)),
    ];
    let effort = maximum_effort(class, &attributes(AVERAGE), &skills, &[]);
    assert_eq!(effort.unwrap().unwrap().value(), 2);
}

#[test]
fn a_psychic_without_a_psychic_skill_is_an_error() {
    let a = attributes(AVERAGE);
    assert_eq!(
        maximum_effort(Class::Psychic, &a, &[], &[]),
        Err(Error::NoPsychicSkill)
    );
    let partial = Class::Adventurer(Mix::ExpertPsychic(Discipline::Telepathy));
    let other = [(Discipline::Biopsionics, skill(1))];
    assert_eq!(
        maximum_effort(partial, &a, &other, &[]),
        Err(Error::NoPsychicSkill)
    );
}

// Hit points

#[test]
fn first_level_hit_points() {
    let hp = |class, con, die| {
        maximum_hit_points(class, &rolls(con, &[&[die]]), &[])
            .unwrap()
            .value()
    };
    assert_eq!(hp(Class::Expert, 0, 4), 4);
    assert_eq!(hp(Class::Warrior, 1, 4), 7);
    assert_eq!(hp(Class::Adventurer(Mix::ExpertWarrior), 1, 4), 7);
    // A penalty can't bring the die below 1.
    assert_eq!(hp(Class::Expert, -2, 1), 1);
    assert_eq!(hp(Class::Warrior, -2, 1), 3);
}

#[test]
fn a_better_roll_replaces_the_maximum() {
    // Level 1: 4. Level 2: 3+1 and 5+1 make 10.
    let hp = maximum_hit_points(Class::Expert, &rolls(1, &[&[3], &[3, 5]]), &[]).unwrap();
    assert_eq!(hp.value(), 10);
    assert_eq!(hp.to_string(), "10 = 8 hit dice + 2 Constitution");
}

#[test]
fn a_roll_that_is_not_better_adds_1() {
    // Level 1: 4. Level 2: 2, then exactly 4, which isn't more than 4 either.
    for dice in [[1, 1], [2, 2]] {
        let hp = maximum_hit_points(Class::Expert, &rolls(0, &[&[4], &dice]), &[]).unwrap();
        assert_eq!(hp.value(), 5);
        assert_eq!(hp.to_string(), "5 = 4 hit dice + 1 low roll at level 2");
    }
}

#[test]
fn a_penalty_counts_for_each_die_but_not_below_1() {
    // 1, 1 and 6 with -2 each: 1 + 1 + 4, so the minimum gives back 2 for each 1.
    let all = rolls(-2, &[&[3], &[1, 1], &[1, 1, 6]]);
    let hp = maximum_hit_points(Class::Expert, &all, &[]).unwrap();
    assert_eq!(hp.value(), 6);
    assert_eq!(
        hp.to_string(),
        "6 = 8 hit dice - 6 Constitution + 4 minimum of 1 a die"
    );
}

#[test]
fn a_third_level_warrior_adds_6() {
    let all = rolls(1, &[&[1], &[1, 1], &[4, 4, 4]]);
    let hp = maximum_hit_points(Class::Warrior, &all, &[]).unwrap();
    assert_eq!(
        hp.to_string(),
        "21 = 12 hit dice + 3 Constitution + 6 class"
    );
}

#[test]
fn bonuses_per_level_count_like_those_of_the_class() {
    // Level 1: 6 + 2. Level 2 rolls 3 + 4, which isn't more than 8, so 9.
    let all = rolls(0, &[&[6], &[1, 2]]);
    let tough = [Bonus::new("Tough", 2)];
    let hp = maximum_hit_points(Class::Expert, &all, &tough).unwrap();
    assert_eq!(
        hp.to_string(),
        "9 = 6 hit dice + 2 Tough + 1 low roll at level 2"
    );

    let all = rolls(0, &[&[6], &[3, 2]]);
    let hp = maximum_hit_points(Class::Expert, &all, &tough).unwrap();
    assert_eq!(hp.to_string(), "9 = 5 hit dice + 4 Tough");
}

#[test]
fn a_new_constitution_counts_from_the_next_roll() {
    let all = [
        HitPointRoll::new(&[3], 0).unwrap(),
        HitPointRoll::new(&[3, 3], 1).unwrap(),
    ];
    let hp = maximum_hit_points(Class::Expert, &all, &[]).unwrap();
    assert_eq!(hp.value(), 8);
}

#[test]
fn impossible_hit_dice_are_errors() {
    assert_eq!(HitPointRoll::new(&[7], 0), Err(Error::HitDie(7)));
    assert_eq!(HitPointRoll::new(&[0], 0), Err(Error::HitDie(0)));
    assert_eq!(
        maximum_hit_points(Class::Expert, &[], &[]),
        Err(Error::NoHitDice)
    );
    assert_eq!(
        maximum_hit_points(Class::Expert, &rolls(0, &[&[3], &[3]]), &[]),
        Err(Error::HitDiceCount { level: 2, dice: 1 })
    );
}

// Encumbrance

#[test]
fn limits_come_from_strength() {
    // Half of 11, rounded down, is 5.
    let c = carrying(Score::new(11).unwrap(), Load::default());
    assert_eq!((c.readied.unencumbered, c.stowed.unencumbered), (5, 11));
    assert_eq!((c.readied.light, c.stowed.light), (7, 15));
    assert_eq!((c.readied.heavy, c.stowed.heavy), (9, 19));
}

#[test]
fn the_worse_of_readied_and_stowed_counts() {
    use EncumbranceLevel::*;
    for (readied, stowed, level, metres) in [
        (0, 0, Unencumbered, Some(10)),
        (5, 11, Unencumbered, Some(10)),
        (6, 0, Light, Some(7)),
        (0, 12, Light, Some(7)),
        (7, 15, Light, Some(7)),
        (8, 0, Heavy, Some(5)),
        (0, 19, Heavy, Some(5)),
        (9, 12, Heavy, Some(5)),
        (10, 0, TooMuch, None),
        (0, 20, TooMuch, None),
        (10, 12, TooMuch, None),
    ] {
        let c = carrying(Score::new(11).unwrap(), Load { readied, stowed });
        assert_eq!(c.level, level, "{readied} readied, {stowed} stowed");
        assert_eq!(c.level.metres_per_round(), metres);
    }
}

#[test]
fn attributes_are_found_by_name() {
    let a = attributes([3, 4, 8, 14, 18, 10]);
    assert_eq!(a.modifier(Attribute::Strength), -2);
    assert_eq!(a.modifier(Attribute::Dexterity), -1);
    assert_eq!(a.modifier(Attribute::Intelligence), 1);
    assert_eq!(a.modifier(Attribute::Wisdom), 2);
}
