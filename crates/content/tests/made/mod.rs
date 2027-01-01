//! Made-up characters for the tests of several crates.

use dataslab_core::Attribute;
use dataslab_core::creation::{
    AttributeChoice, ClassChoice, Creation, Equipment, FocusChoice, Table, TableRoll, Training,
};

pub fn pick(creation: &mut Creation, key: &str, chosen: &[&str]) {
    let chosen = chosen.iter().map(ToString::to_string).collect();
    creation.picks.insert(key.into(), chosen);
}

pub fn focus(name: &str) -> Option<FocusChoice> {
    Some(FocusChoice {
        name: name.into(),
        again: false,
    })
}

/// The numbers of the book's example, which runs through its whole chapter.
pub fn scholar() -> Creation {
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

/// A finished character of any class.
pub fn of_class(class: ClassChoice) -> Creation {
    let mut made = scholar();
    made.class = Some(class);
    made.foci.expert = focus("Healer");
    pick(&mut made, "class/1", &["Telepathy"]);
    pick(&mut made, "class/2", &["Precognition"]);
    made
}
