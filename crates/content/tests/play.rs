//! Plays made-up characters. Expected numbers are worked out by hand from the book, pages 31, 32, 59, 61, 66
//! and 69.

mod made;

use std::sync::LazyLock;

use dataslab_content::built_in;
use dataslab_core::EncumbranceLevel;
use dataslab_core::advance::{Character, Event, Gain, What, career};
use dataslab_core::content::Content;
use dataslab_core::creation::{ClassChoice, Creation, Equipment, FocusChoice, Purchase};
use dataslab_core::play::{
    Action, Health, Mode, Place, Played, Playing, ThingLine, Until, act, playing,
};
use dataslab_core::snapshot::{Belonging, Snapshot};
use made::{of_class, scholar};

static CONTENT: LazyLock<Content> =
    LazyLock::new(|| built_in().unwrap_or_else(|problems| panic!("{problems}")));

/// Level 1 with 6 hit points, Strength 10 and Constitution 13. Carries a Combat Rifle, Woven Body Armor, a knife,
/// four boxes of ammunition, a backpack and a compad, and has 100 credits.
fn vela() -> Character {
    Character::new(scholar())
}

fn buyer(items: &[(&str, u32)]) -> Character {
    let bought = (items.iter())
        .map(|(item, count)| Purchase {
            item: (*item).into(),
            count: *count,
        })
        .collect();
    Character::new(Creation {
        equipment: Some(Equipment::Credits {
            dice: [Some(6), Some(6)],
            bought,
        }),
        ..scholar()
    })
}

#[track_caller]
fn now(character: &Character) -> Playing {
    playing(character, &CONTENT).expect("the start is finished")
}

/// Does something the rules allow.
#[track_caller]
fn take(character: &mut Character, action: Action) -> Playing {
    let outcome = act(character, &action, &CONTENT).unwrap();
    assert!(outcome.against.is_empty(), "{:?}", outcome.against);
    character.play.push(Played::Deed(outcome.deed));
    now(character)
}

/// Which rules something breaks.
#[track_caller]
fn against(character: &Character, action: Action) -> Vec<String> {
    (act(character, &action, &CONTENT).unwrap().against.iter())
        .map(ToString::to_string)
        .collect()
}

/// Does something although it breaks a rule.
#[track_caller]
fn force(character: &mut Character, action: Action) -> Playing {
    let outcome = act(character, &action, &CONTENT).unwrap();
    assert!(!outcome.against.is_empty());
    character.play.push(Played::Deed(outcome.deed));
    now(character)
}

#[track_caller]
fn fails(character: &Character, action: Action) -> String {
    act(character, &action, &CONTENT).unwrap_err().to_string()
}

fn hurt(points: u32) -> Action {
    Action::Hurt {
        points,
        lethal: true,
    }
}

fn heal(points: u32, strain: u32) -> Action {
    Action::Heal {
        points,
        strain,
        item: None,
    }
}

const NIGHT: Action = Action::Rest { fed: true };

#[track_caller]
fn thing(playing: &Playing, name: &str) -> ThingLine {
    let mut found = playing.things.iter().filter(|thing| thing.name == name);
    let first = found.next().unwrap_or_else(|| panic!("no {name}"));
    assert!(found.next().is_none(), "several {name}");
    first.clone()
}

fn id(character: &Character, name: &str) -> u32 {
    thing(&now(character), name).id
}

fn load(playing: &Playing) -> (u32, u32) {
    let load = playing.carrying.unwrap().load;
    (load.readied, load.stowed)
}

// Hit points

#[test]
fn nothing_has_happened_yet() {
    let playing = now(&vela());
    assert_eq!((playing.hit_points, playing.maximum), (6, 6));
    assert_eq!(playing.health, Health::Well);
    assert_eq!((playing.strain, playing.most_strain), (0, 13));
    assert!(playing.effort.is_none());
    assert_eq!(playing.credits, 100);
    assert!(playing.log.is_empty());
}

#[test]
fn an_unfinished_character_does_not_play() {
    let new = Character::new(Creation::default());
    assert!(playing(&new, &CONTENT).is_none());
    assert!(fails(&new, hurt(1)).starts_with("Level 1 isn't finished"));
}

#[test]
fn damage_and_a_nights_rest() {
    let mut vela = vela();
    assert_eq!(take(&mut vela, hurt(4)).hit_points, 2);
    // Their level, which is 1.
    assert_eq!(take(&mut vela, NIGHT).hit_points, 3);
    assert_eq!(take(&mut vela, heal(50, 1)).hit_points, 6);
    let now = take(&mut vela, NIGHT);
    assert_eq!((now.hit_points, now.strain), (6, 0));
    assert!(fails(&vela, hurt(0)).contains("0"));
}

#[test]
fn mortally_wounded_and_stabilized() {
    let mut vela = vela();
    let now = take(&mut vela, hurt(99));
    assert_eq!((now.hit_points, now.health), (0, Health::Dying));
    assert!(fails(&vela, heal(3, 0)).contains("stabilized"));
    assert!(fails(&vela, NIGHT).contains("stabilized"));

    let now = take(&mut vela, Action::Stabilize { item: None });
    assert_eq!((now.hit_points, now.health), (0, Health::Frail));
    let now = take(&mut vela, Action::Recover);
    assert_eq!((now.hit_points, now.health), (1, Health::Frail));
    // It takes a week before they heal by themselves.
    let now = take(&mut vela, NIGHT);
    assert_eq!((now.hit_points, now.health), (1, Health::Frail));
    let mut healed = vela.clone();
    let now = take(&mut healed, heal(2, 1));
    assert_eq!((now.hit_points, now.health), (3, Health::Well));
    let now = take(&mut vela, Action::Mend);
    assert_eq!((now.hit_points, now.health), (1, Health::Well));
    assert_eq!(take(&mut vela, NIGHT).hit_points, 2);
}

#[test]
fn any_damage_kills_the_frail_and_the_dying() {
    for helped in [false, true] {
        let mut vela = vela();
        take(&mut vela, hurt(6));
        if helped {
            take(&mut vela, Action::Stabilize { item: None });
            take(&mut vela, Action::Recover);
        }
        assert_eq!(take(&mut vela, hurt(1)).health, Health::Dead);
        assert!(fails(&vela, heal(1, 0)).contains("dead"));
        assert!(fails(&vela, hurt(1)).contains("dead"));
    }
}

#[test]
fn knocked_out() {
    let mut vela = vela();
    let blow = Action::Hurt {
        points: 7,
        lethal: false,
    };
    assert_eq!(take(&mut vela, blow.clone()).health, Health::Unconscious);
    assert_eq!(take(&mut vela, blow).health, Health::Unconscious);
    assert!(fails(&vela, Action::Stabilize { item: None }).contains("mortally"));
    let now = take(&mut vela, Action::Recover);
    assert_eq!((now.hit_points, now.health), (1, Health::Well));
}

#[test]
fn extra_hit_points_go_first() {
    let mut vela = vela();
    assert_eq!(take(&mut vela, Action::Extra { points: 10 }).extra, 10);
    let now = take(&mut vela, hurt(7));
    assert_eq!((now.extra, now.hit_points), (3, 6));
    let now = take(&mut vela, hurt(5));
    assert_eq!((now.extra, now.hit_points), (0, 4));
    take(&mut vela, Action::Extra { points: 10 });
    assert_eq!(take(&mut vela, Action::EndScene).extra, 0);
}

#[test]
fn a_level_keeps_the_damage() {
    let mut vela = vela();
    take(&mut vela, hurt(4));
    vela.events.push(Event::LevelUp {
        dice: vec![Some(6), Some(6)],
        gains: vec![Gain {
            what: What::Focus(FocusChoice {
                name: "Alert".into(),
                again: false,
            }),
            ..Gain::default()
        }],
        accepted: Default::default(),
    });
    let now_2 = now(&vela);
    // 12 and the Warrior's 2 a level.
    assert_eq!((now_2.hit_points, now_2.maximum), (12, 16));
    // What was rested before stays what it was.
    vela.events.push(Event::Undo);
    assert_eq!((now(&vela).hit_points, now(&vela).maximum), (2, 6));
}

/// More damage than the maximum that's left: what happens next counts from the 1 hit point that's shown.
#[test]
fn a_lower_maximum_leaves_1_hit_point_to_go_on_from() {
    let mut vela = vela();
    vela.events.push(Event::LevelUp {
        dice: vec![Some(6), Some(6)],
        gains: vec![Gain {
            what: What::Focus(FocusChoice {
                name: "Alert".into(),
                again: false,
            }),
            ..Gain::default()
        }],
        accepted: Default::default(),
    });
    assert_eq!(take(&mut vela, hurt(14)).hit_points, 2);
    vela.events.push(Event::Undo);
    let lower = now(&vela);
    assert_eq!((lower.hit_points, lower.maximum), (1, 6));
    assert_eq!(lower.health, Health::Well);

    let mut healed = vela.clone();
    assert_eq!(take(&mut healed, heal(1, 0)).hit_points, 2);

    let down = take(&mut vela, hurt(1));
    assert_eq!((down.hit_points, down.health), (0, Health::Dying));
}

// System Strain

#[test]
fn strain_has_a_limit() {
    let mut vela = vela();
    let strain = |points, permanent| Action::Strain {
        points,
        permanent,
        what: "Test".into(),
    };
    take(&mut vela, strain(3, true));
    let now = take(&mut vela, strain(9, false));
    assert_eq!((now.strain, now.permanent), (12, 3));
    // Exactly the Constitution is still fine.
    assert!(against(&vela, strain(1, false)).is_empty());
    assert!(against(&vela, strain(2, false))[0].contains("13"));
    take(&mut vela, hurt(3));
    assert!(against(&vela, heal(1, 2))[0].contains("13"));

    // Permanent strain never goes away, and hunger keeps the rest.
    assert_eq!(take(&mut vela, Action::Rest { fed: false }).strain, 12);
    assert_eq!(take(&mut vela, NIGHT).strain, 11);
    assert_eq!(take(&mut vela, strain(-8, false)).strain, 3);
    assert_eq!(take(&mut vela, NIGHT).strain, 3);
    assert!(fails(&vela, strain(-1, false)).contains("isn't that much"));
}

// Effort

#[test]
fn effort_comes_back_when_it_should() {
    // Telepathy and Precognition, each at 0 or 1, and Wisdom or Constitution.
    let mut vela = Character::new(of_class(ClassChoice::Psychic));
    let commit = |until| Action::Commit {
        what: "Telepathy".into(),
        until,
    };
    let most = now(&vela).effort.unwrap().maximum;
    assert!(most >= 1);
    for _ in 1..most {
        take(&mut vela, commit(Until::Day));
    }
    let free = |playing: &Playing| playing.effort.as_ref().unwrap().free;
    assert_eq!(free(&take(&mut vela, commit(Until::Scene))), 0);
    assert!(against(&vela, commit(Until::InUse))[0].contains("Effort"));
    // A point that's there for this scene only.
    assert_eq!(free(&take(&mut vela, Action::ExtraEffort)), 1);
    take(&mut vela, commit(Until::InUse));

    // The scene and the extra point end together.
    let now = take(&mut vela, Action::EndScene);
    assert_eq!(free(&now), 0);
    let at = (now.effort.unwrap().committed.iter())
        .position(|one| one.until == Until::InUse)
        .unwrap();
    assert_eq!(free(&take(&mut vela, Action::Release { at })), 1);
    assert_eq!(free(&take(&mut vela, NIGHT)), most);
    assert!(fails(&vela, Action::Release { at: 9 }).contains("Effort"));
}

#[test]
fn no_effort_without_powers() {
    let commit = Action::Commit {
        what: String::new(),
        until: Until::Day,
    };
    assert!(fails(&vela(), commit).contains("no Effort"));
}

// Gear

#[test]
fn where_things_are_at_first() {
    let playing = now(&vela());
    let place = |name| thing(&playing, name).place;
    assert_eq!(place("Combat Rifle"), Place::Readied);
    assert_eq!(place("Woven Body Armor"), Place::Readied);
    // A worn backpack counts as Readied. With armor and rifle, that's all 5 that don't slow somebody with Strength 10.
    assert_eq!(place("Backpack (TL0)"), Place::Readied);
    assert_eq!(place("Knife"), Place::Stowed);
    assert_eq!(place("Ammo, 20 rounds"), Place::Stowed);
    // Four boxes in bundles of three count 2, the knife 1 and the compad nothing.
    assert_eq!(load(&playing), (5, 3));
    assert_eq!(
        playing.carrying.unwrap().level,
        EncumbranceLevel::Unencumbered
    );
    assert_eq!(playing.metres, Some(10));
}

#[test]
fn weapons_are_readied_while_it_does_not_slow() {
    let vela = buyer(&[
        ("Woven Body Armor", 1),
        ("Secure Clothing", 1),
        ("Combat Rifle", 1),
        ("Rifle", 1),
        ("Small primitive weapon", 1),
    ]);
    let playing = now(&vela);
    let place = |name| thing(&playing, name).place;
    assert_eq!(place("Woven Body Armor"), Place::Readied);
    // Nobody wears two.
    assert_eq!(place("Secure Clothing"), Place::Stowed);
    assert_eq!(place("Combat Rifle"), Place::Readied);
    assert_eq!(place("Rifle"), Place::Stowed);
    assert_eq!(place("Small primitive weapon"), Place::Readied);
}

#[test]
fn moving_things() {
    let mut vela = vela();
    let armor = id(&vela, "Woven Body Armor");
    let move_to = |id, count, place| Action::Move { id, count, place };
    let now = take(&mut vela, move_to(armor, 1, Place::Stowed));
    assert_eq!(load(&now), (3, 5));
    // Armor in the backpack protects nobody.
    let sheet = career(&vela, &CONTENT).sheet;
    assert_eq!(sheet.armor_class.unwrap().value(), 11);

    let ammo = id(&vela, "Ammo, 20 rounds");
    let now = take(&mut vela, move_to(ammo, 1, Place::Readied));
    assert_eq!(load(&now), (4, 4));
    let boxes: Vec<_> = (now.things.iter())
        .filter(|thing| thing.name == "Ammo, 20 rounds")
        .map(|thing| (thing.count, thing.place))
        .collect();
    assert_eq!(boxes, [(3, Place::Stowed), (1, Place::Readied)]);
    // They become one again.
    let readied = now
        .things
        .iter()
        .find(|t| t.count == 1 && t.name == "Ammo, 20 rounds");
    let now = take(&mut vela, move_to(readied.unwrap().id, 1, Place::Stowed));
    assert_eq!(thing(&now, "Ammo, 20 rounds").count, 4);

    let now = take(&mut vela, move_to(ammo, 4, Place::Elsewhere));
    assert_eq!(load(&now), (3, 3));
    assert!(fails(&vela, move_to(ammo, 5, Place::Stowed)).contains("4"));
    assert!(fails(&vela, move_to(99, 1, Place::Stowed)).contains("isn't there"));
}

#[test]
fn too_much_to_carry() {
    let mut vela = vela();
    let add = |count| Action::Add {
        name: "Gold bar".into(),
        called: None,
        count,
        place: Place::Stowed,
        encumbrance: Some(2),
        price: 0,
    };
    // Stowed 3 of 10 so far, and up to 18 with heavy encumbrance.
    let now = take(&mut vela, add(4));
    assert_eq!(now.metres, Some(7));
    assert_eq!(take(&mut vela, add(3)).metres, Some(5));
    assert!(against(&vela, add(1))[0].contains("carry"));
    let now = force(&mut vela, add(1));
    assert_eq!(now.metres, None);
    assert_eq!(thing(&now, "Gold bar").count, 8);
    // Putting some down is no problem.
    let bar = id(&vela, "Gold bar");
    take(
        &mut vela,
        Action::Remove {
            id: bar,
            count: 1,
            price: 0,
        },
    );
}

#[test]
fn buying_selling_and_credits() {
    let mut vela = vela();
    let buy = |name: &str, count, price| Action::Add {
        name: name.into(),
        called: None,
        count,
        place: Place::Stowed,
        encumbrance: None,
        price,
    };
    let now = take(&mut vela, buy("Lift", 1, 50));
    assert_eq!(now.credits, 50);
    assert!(against(&vela, buy("Lift", 2, 100))[0].contains("credits"));
    assert_eq!(force(&mut vela, buy("Lift", 2, 100)).credits, -50);
    let lift = id(&vela, "Lift");
    let sell = Action::Remove {
        id: lift,
        count: 2,
        price: 70,
    };
    let now = take(&mut vela, sell);
    assert_eq!((now.credits, thing(&now, "Lift").count), (20, 1));

    let pay = |change| Action::Credits {
        change,
        what: "Docking".into(),
    };
    assert_eq!(take(&mut vela, pay(1_000)).credits, 1_020);
    assert_eq!(take(&mut vela, pay(-20)).credits, 1_000);
    assert!(against(&vela, pay(-1_001))[0].contains("1 credit missing"));
    assert!(fails(&vela, pay(i64::MAX)).contains("credits"));
    assert!(!fails(&vela, buy("Lift", 0, 0)).is_empty());
    assert!(!fails(&vela, buy(" ", 1, 0)).is_empty());
}

#[test]
fn a_stim_is_used_up() {
    let mut vela = buyer(&[("Lift", 2), ("Lazarus patch", 1)]);
    take(&mut vela, hurt(6));
    let patch = id(&vela, "Lazarus patch");
    let now = take(&mut vela, Action::Stabilize { item: Some(patch) });
    assert!(now.things.iter().all(|thing| thing.name != "Lazarus patch"));
    let lift = id(&vela, "Lift");
    let now = take(
        &mut vela,
        Action::Heal {
            points: 5,
            strain: 1,
            item: Some(lift),
        },
    );
    assert_eq!((now.hit_points, now.strain), (5, 1));
    assert_eq!(thing(&now, "Lift").count, 1);
    // A failed try uses it up as well.
    let now = take(&mut vela, Action::Use { id: lift });
    assert!(now.things.iter().all(|thing| thing.name != "Lift"));
}

#[test]
fn what_can_be_used_up() {
    let vela = buyer(&[
        ("Lift", 1),
        ("Grenade", 2),
        ("Secure Clothing", 1),
        ("Backpack (TL0)", 1),
        ("Small primitive weapon", 1),
        ("Revolver", 1),
        ("Ammo, 20 rounds", 1),
        ("Power cell, type A", 1),
    ]);
    let usable: Vec<_> = (now(&vela).things.into_iter())
        .filter(|thing| thing.usable)
        .map(|thing| thing.name)
        .collect();
    // A cell also runs other things than weapons.
    assert_eq!(usable, ["Lift", "Grenade", "Power cell, type A"]);
}

// Ammunition

fn fire(id: u32, mode: Mode) -> Action {
    Action::Fire { id, mode }
}

#[test]
fn firing_and_reloading() {
    let mut vela = vela();
    let rifle = id(&vela, "Combat Rifle");
    let ammo = id(&vela, "Ammo, 20 rounds");
    let left = |playing: &Playing| {
        let rifle = thing(playing, "Combat Rifle").loaded.unwrap();
        assert_eq!(rifle.of, 30);
        rifle.left
    };
    let rounds = |playing: &Playing| thing(playing, "Ammo, 20 rounds").rounds;
    assert_eq!(left(&now(&vela)), 30);
    assert_eq!(rounds(&now(&vela)), Some(80));
    assert!(fails(&vela, Action::Reload { id: rifle }).contains("full"));
    take(&mut vela, fire(rifle, Mode::Single));
    for _ in 0..9 {
        take(&mut vela, fire(rifle, Mode::Burst));
    }
    assert_eq!(left(&now(&vela)), 2);
    assert!(fails(&vela, fire(rifle, Mode::Burst)).contains("2"));

    // What was left stays in the magazine, so 28 are missing: one box and 8 of the next.
    let now = take(&mut vela, Action::Reload { id: rifle });
    assert_eq!((left(&now), rounds(&now)), (30, Some(52)));
    assert_eq!(thing(&now, "Ammo, 20 rounds").count, 3);

    // Some have to do if there aren't enough.
    for _ in 0..10 {
        take(&mut vela, fire(rifle, Mode::Burst));
    }
    take(
        &mut vela,
        Action::Remove {
            id: ammo,
            count: 2,
            price: 0,
        },
    );
    // The open box is the one that stays.
    let now = take(&mut vela, Action::Reload { id: rifle });
    assert_eq!(left(&now), 12);
    assert!(
        now.things
            .iter()
            .all(|thing| thing.name != "Ammo, 20 rounds")
    );
    assert!(fails(&vela, Action::Reload { id: rifle }).contains("Ammo, 20 rounds"));
}

#[test]
fn rounds_come_from_what_is_at_hand_first() {
    let mut vela = vela();
    let (rifle, ammo) = (id(&vela, "Combat Rifle"), id(&vela, "Ammo, 20 rounds"));
    let move_to = |id, count, place| Action::Move { id, count, place };
    take(&mut vela, move_to(ammo, 1, Place::Readied));
    take(&mut vela, move_to(ammo, 2, Place::Elsewhere));
    for _ in 0..10 {
        take(&mut vela, fire(rifle, Mode::Burst));
    }
    let now = take(&mut vela, Action::Reload { id: rifle });
    let boxes: Vec<_> = (now.things.iter())
        .filter(|thing| thing.name == "Ammo, 20 rounds")
        .map(|thing| (thing.place, thing.rounds))
        .collect();
    assert_eq!(
        boxes,
        [(Place::Stowed, Some(10)), (Place::Elsewhere, Some(40))]
    );
}

#[test]
fn cells_are_swapped_and_recharged() {
    let mut vela = buyer(&[("Laser Pistol", 1), ("Power cell, type A", 2)]);
    let (pistol, cells) = (id(&vela, "Laser Pistol"), id(&vela, "Power cell, type A"));
    assert!(against(&vela, fire(pistol, Mode::Burst))[0].contains("burst"));
    take(&mut vela, fire(pistol, Mode::Single));
    let now_1 = take(&mut vela, Action::Reload { id: pistol });
    assert_eq!(thing(&now_1, "Laser Pistol").loaded.unwrap().left, 10);
    let all = |playing: &Playing| -> Vec<_> {
        (playing.things.iter())
            .filter(|thing| thing.name == "Power cell, type A")
            .map(|thing| (thing.count, thing.spent))
            .collect()
    };
    assert_eq!(all(&now_1), [(1, false), (1, true)]);
    take(&mut vela, fire(pistol, Mode::Single));
    let now_2 = take(&mut vela, Action::Reload { id: pistol });
    assert_eq!(all(&now_2), [(2, true)]);
    take(&mut vela, fire(pistol, Mode::Single));
    assert!(fails(&vela, Action::Reload { id: pistol }).contains("Power cell, type A"));

    let spent = now_2.things.iter().find(|thing| thing.spent).unwrap().id;
    let now = take(&mut vela, Action::Recharge { id: spent });
    assert_eq!(all(&now), [(2, false)]);
    assert!(fails(&vela, Action::Recharge { id: pistol }).contains("recharge"));
    let _ = cells;
}

#[test]
fn a_stack_of_guns_has_a_magazine_each() {
    let mut vela = buyer(&[("Revolver", 3)]);
    let first = id(&vela, "Revolver");
    let now = take(&mut vela, fire(first, Mode::Single));
    let mut all: Vec<_> = (now.things.iter())
        .map(|thing| (thing.count, thing.loaded.unwrap().left))
        .collect();
    all.sort_unstable();
    assert_eq!(all, [(1, 5), (2, 6)]);
}

#[test]
fn guns_on_vehicles() {
    let mut vela = vela();
    let gun = Action::Add {
        name: "Railgun".into(),
        called: None,
        count: 1,
        place: Place::Elsewhere,
        encumbrance: None,
        price: 0,
    };
    take(&mut vela, gun);
    let gun = id(&vela, "Railgun");
    // Twice the usual ammunition. It's ready where it is.
    let now = take(&mut vela, fire(gun, Mode::Suppress));
    assert_eq!(thing(&now, "Railgun").loaded.unwrap().left, 18);
    assert_eq!(take(&mut vela, Action::Reload { id: gun }).credits, 0);
    take(&mut vela, fire(gun, Mode::Single));
    assert!(against(&vela, Action::Reload { id: gun })[0].contains("credits"));
    let carry = Action::Move {
        id: gun,
        count: 1,
        place: Place::Stowed,
    };
    assert!(fails(&vela, carry).contains("carry"));
}

#[test]
fn a_weapon_has_to_be_readied() {
    let mut vela = vela();
    let rifle = id(&vela, "Combat Rifle");
    let stow = Action::Move {
        id: rifle,
        count: 1,
        place: Place::Stowed,
    };
    take(&mut vela, stow);
    assert!(against(&vela, fire(rifle, Mode::Single))[0].contains("Readied"));
    assert!(against(&vela, fire(rifle, Mode::Suppress)).len() == 2);
    assert!(fails(&vela, fire(id(&vela, "Knife"), Mode::Single)).contains("magazine"));
}

// The log

/// A session has hundreds of them, and each is kept.
#[test]
fn a_deed_holds_only_what_it_changed() {
    let mut vela = vela();
    let rifle = id(&vela, "Combat Rifle");
    let gear = |vela: &Character, action: Action| act(vela, &action, &CONTENT).unwrap().deed.gear;
    assert_eq!(gear(&vela, hurt(1)), None);
    // The start's gear could be forgotten from here on.
    assert_eq!(
        gear(&vela, fire(rifle, Mode::Burst)).unwrap().things.len(),
        6
    );
    take(&mut vela, fire(rifle, Mode::Burst));
    let next = gear(&vela, fire(rifle, Mode::Burst)).unwrap();
    assert_eq!((next.things.len(), next.things[0].left), (1, Some(24)));
}

#[test]
fn undoing_brings_back_the_exact_state() {
    let mut vela = vela();
    let rifle = id(&vela, "Combat Rifle");
    let mut states = vec![now(&vela)];
    for action in [
        hurt(2),
        fire(rifle, Mode::Burst),
        Action::Reload { id: rifle },
        heal(1, 1),
        NIGHT,
    ] {
        states.push(take(&mut vela, action));
    }
    let bare = |playing: &Playing| Playing {
        log: Vec::new(),
        ..playing.clone()
    };
    while let Some(expected) = states.pop() {
        assert_eq!(bare(&now(&vela)), bare(&expected));
        vela.play.push(Played::Undo);
    }
    let log = now(&vela).log;
    assert_eq!(log.len(), 5);
    assert!(log.iter().all(|past| past.undone));
    assert!(!vela.has_played());
}

#[test]
fn play_does_not_lock_the_levels() {
    let mut vela = vela();
    take(&mut vela, hurt(1));
    assert!(vela.has_played() && !vela.tracks_gear());
    assert!(!vela.has_advanced());
    assert!(!career(&vela, &CONTENT).locked);
    let lift = Action::Add {
        name: "Lift".into(),
        called: None,
        count: 1,
        place: Place::Stowed,
        encumbrance: None,
        price: 0,
    };
    take(&mut vela, lift);
    assert!(vela.tracks_gear());
    vela.play.push(Played::Undo);
    assert!(vela.has_played() && !vela.tracks_gear());
}

#[test]
fn correcting_by_hand() {
    let mut vela = vela();
    let correct = |hit_points, health| Action::Correct {
        hit_points,
        extra: 2,
        strain: 4,
        permanent: 1,
        health,
    };
    let now = take(&mut vela, correct(3, Health::Well));
    assert_eq!((now.hit_points, now.extra), (3, 2));
    assert_eq!((now.strain, now.permanent), (5, 1));
    assert!(fails(&vela, correct(7, Health::Well)).contains("6"));
    assert!(!fails(&vela, correct(0, Health::Well)).is_empty());
    assert!(!fails(&vela, correct(2, Health::Dying)).is_empty());
    take(&mut vela, correct(0, Health::Dead));
    take(&mut vela, correct(6, Health::Well));

    let rifle = id(&vela, "Combat Rifle");
    let left = |left| Action::Left { id: rifle, left };
    let now = take(&mut vela, left(7));
    assert_eq!(thing(&now, "Combat Rifle").loaded.unwrap().left, 7);
    assert!(fails(&vela, left(31)).contains("30"));
}

#[test]
fn what_a_sheet_from_elsewhere_brings() {
    let sheet = Snapshot {
        name: "Test".into(),
        class: Some(ClassChoice::Warrior),
        level: 1,
        scores: [10; 6].map(Some),
        boosts: Some(0),
        background: Some("Soldier".into()),
        hit_points: Some(5),
        items: vec![
            Belonging {
                name: "Lucky coin".into(),
                called: None,
                count: u32::MAX,
                place: None,
            },
            Belonging {
                name: "Revolver".into(),
                called: Some("Old Faithful".into()),
                count: u32::MAX,
                place: None,
            },
        ],
        credits: None,
        ..Snapshot::default()
    };
    let mut vela = Character::new(sheet);
    // What the rules don't know counts 1 each, and nothing overflows.
    let playing = now(&vela);
    assert_eq!(playing.metres, None);
    assert_eq!(playing.credits, 0);
    let gun = id(&vela, "Old Faithful");
    let outcome = act(&vela, &fire(gun, Mode::Single), &CONTENT).unwrap();
    vela.play.push(Played::Deed(outcome.deed));
    assert_eq!(now(&vela).things.len(), 3);
}

#[test]
fn a_sheet_can_say_where_things_are() {
    let item = |name: &str, place| Belonging {
        name: name.into(),
        called: None,
        count: 1,
        place,
    };
    let vela = Character::new(Snapshot {
        name: "Test".into(),
        class: Some(ClassChoice::Warrior),
        level: 1,
        scores: [10; 6].map(Some),
        boosts: Some(0),
        background: Some("Soldier".into()),
        hit_points: Some(5),
        items: vec![
            item("Woven Body Armor", Some(Place::Elsewhere)),
            item("Secure Clothing", None),
            item("Revolver", Some(Place::Stowed)),
            item("Compad", Some(Place::Readied)),
            item("Rifle", None),
        ],
        credits: Some(5),
        ..Snapshot::default()
    });
    let places: Vec<_> = now(&vela).things.iter().map(|thing| thing.place).collect();
    let (readied, stowed) = (Place::Readied, Place::Stowed);
    assert_eq!(
        places,
        [Place::Elsewhere, readied, stowed, readied, readied]
    );
}

#[test]
fn the_sheet_shows_what_is_carried() {
    let mut vela = vela();
    let sheet = career(&vela, &CONTENT).sheet;
    let fists = sheet.attacks.last().unwrap();
    assert_eq!(fists.name, "Unarmed attack");
    // 1d2 with Dexterity 14, and never trained in Punch.
    assert_eq!(fists.damage, "1d2+1");
    assert_eq!(fists.hit.as_ref().unwrap().value(), 0);
    assert_eq!(sheet.carrying.unwrap().load.readied, 5);
    let rifle = id(&vela, "Combat Rifle");
    for (place, shown) in [(Place::Stowed, true), (Place::Elsewhere, false)] {
        take(
            &mut vela,
            Action::Move {
                id: rifle,
                count: 1,
                place,
            },
        );
        let attacks = career(&vela, &CONTENT).sheet.attacks;
        let rifle = attacks.iter().find(|attack| attack.name == "Combat Rifle");
        assert_eq!(rifle.map(|rifle| rifle.stowed), shown.then_some(true));
    }
}
