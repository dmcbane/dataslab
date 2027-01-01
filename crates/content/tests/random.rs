//! Choices made at random, with the content of the free edition.

mod made;

use std::collections::BTreeSet;

use dataslab_content::built_in;
use dataslab_core::creation::{ClassChoice, Creation, Status, Step, at_random, review};
use made::{of_class, pick, scholar};

/// The same numbers for the same seed, so a failure can be repeated.
fn dice(seed: u64) -> impl FnMut(usize) -> usize {
    let mut state = seed;
    move |sides| {
        // SplitMix64
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % sides as u64) as usize
    }
}

#[test]
fn whole_characters_are_finished_and_by_the_book() {
    let content = built_in().unwrap();
    for seed in 0..1000 {
        let made = at_random(&scholar(), &content, None, &mut dice(seed));
        for step in review(&made, &content).steps {
            let fine = match step.step {
                Step::Powers => matches!(step.status, Status::Done | Status::Optional),
                _ => step.status == Status::Done,
            };
            assert!(fine, "seed {seed}: {step:?}\n{made:?}");
        }
        assert!(!made.name.is_empty() && !made.goal.is_empty());
    }
}

/// Everything there is comes up sooner or later.
#[test]
fn nothing_is_left_out() {
    let content = built_in().unwrap();
    let mut seen = BTreeSet::new();
    for seed in 0..3000 {
        let made = at_random(&Creation::default(), &content, None, &mut dice(seed));
        seen.insert(made.background.unwrap());
        seen.insert(format!("{:?}", made.class.unwrap()));
        for focus in [made.foci.free, made.foci.expert, made.foci.warrior] {
            seen.extend(focus.map(|focus| focus.name));
        }
        // Only the name of the variant.
        for way in [
            format!("{:?}", made.attributes.unwrap()),
            format!("{:?}", made.training.unwrap()),
            format!("{:?}", made.equipment.unwrap()),
        ] {
            seen.insert(way.split([' ', '{']).next().unwrap().to_owned());
        }
    }
    let backgrounds = content.backgrounds.iter().map(|b| b.name.as_str());
    let foci = content.foci.iter().map(|f| f.name.as_str());
    let others = [
        "Expert",
        "Psychic",
        "Warrior",
        "ExpertPsychic",
        "ExpertWarrior",
        "PsychicWarrior",
        "Rolled",
        "Array",
        "Quick",
        "Pick",
        "Roll",
        "Package",
        "Credits",
    ];
    for name in backgrounds.chain(foci).chain(others) {
        assert!(seen.contains(name), "{name} never came up");
    }
}

/// What a step is made of.
fn parts(creation: &Creation, step: Step) -> String {
    let content = built_in().unwrap();
    let slots = review(creation, &content).slots;
    let picks: Vec<_> = (slots.iter())
        .filter(|slot| slot.step == step)
        .map(|slot| (&slot.key, creation.picks.get(&slot.key)))
        .collect();
    let c = creation;
    let own = match step {
        Step::Attributes => format!("{:?}", c.attributes),
        Step::Background => format!("{:?} {:?}", c.background, c.training),
        Step::Class => format!("{:?}", c.class),
        Step::Foci => format!("{:?}", c.foci),
        Step::Powers | Step::FreeSkill => String::new(),
        Step::HitPoints => format!("{:?}", c.hit_die),
        Step::Equipment => format!("{:?}", c.equipment),
        Step::Identity => format!("{:?} {:?}", c.name, c.goal),
    };
    format!("{own} {picks:?}")
}

#[test]
fn one_step_leaves_the_others_alone() {
    let content = built_in().unwrap();
    // The same discipline twice is level 1, and so comes with a technique to choose.
    let mut before = of_class(ClassChoice::Psychic);
    pick(&mut before, "class/2", &["Telepathy"]);
    for step in Step::ALL {
        let mut changed = false;
        for seed in 0..30 {
            let after = at_random(&before, &content, Some(step), &mut dice(seed));
            let report = review(&after, &content).steps;
            let status = report.iter().find(|s| s.step == step).unwrap().status;
            assert_eq!(status, Status::Done, "{step:?}, seed {seed}");
            changed |= parts(&after, step) != parts(&before, step);
            let own = |c: &Creation| {
                let mut c = c.clone();
                c.picks.clear();
                match step {
                    Step::Attributes => c.attributes = None,
                    Step::Background => (c.background, c.training) = (None, None),
                    Step::Class => c.class = None,
                    Step::Foci => c.foci = Default::default(),
                    Step::HitPoints => c.hit_die = None,
                    Step::Equipment => c.equipment = None,
                    Step::Identity => (c.name, c.goal) = Default::default(),
                    Step::Powers | Step::FreeSkill => {}
                }
                c
            };
            assert_eq!(own(&after), own(&before), "{step:?}");
            // Choices of other steps stay, also those that aren't asked for at the moment.
            let slots = review(&after, &content).slots;
            for (key, chosen) in &before.picks {
                let mine = slots.iter().any(|s| s.step == step && s.key == *key);
                assert!(
                    mine || after.picks.get(key) == Some(chosen),
                    "{step:?}: {key}"
                );
            }
        }
        assert!(changed, "{step:?} never changes");
    }
}

#[test]
fn a_step_without_choices_stays_as_it_is() {
    let content = built_in().unwrap();
    let before = scholar();
    let after = at_random(&before, &content, Some(Step::Powers), &mut dice(1));
    assert_eq!(after, before);
}

#[test]
fn steps_can_be_random_before_the_others_are_made() {
    let content = built_in().unwrap();
    for step in Step::ALL {
        for seed in 0..100 {
            let made = at_random(&Creation::default(), &content, Some(step), &mut dice(seed));
            let steps = review(&made, &content).steps;
            let status = steps.iter().find(|s| s.step == step).unwrap().status;
            assert!(
                matches!(status, Status::Done | Status::Optional),
                "{step:?}, seed {seed}"
            );
        }
    }
}
