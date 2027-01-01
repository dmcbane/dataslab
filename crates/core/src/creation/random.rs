use std::collections::BTreeSet;

use super::{
    AttributeChoice, ClassChoice, Creation, Equipment, Foci, FocusChoice, Purchase, Status, Step,
    Table, TableRoll, Training, review,
};
use crate::content::{Content, Price};
use crate::{Attribute, creation::review::ARRAY};

/// Plenty: even for foci, where the most has to fit, about one attempt in five is by the book.
const ATTEMPTS: usize = 200;

/// Makes the choices of a step anew, or of all steps. `below` gives a random number from 0 to one less than it's
/// given, as this crate has no randomness of its own.
///
/// The result is by the book whenever the rest of the character allows it.
pub fn at_random(
    creation: &Creation,
    content: &Content,
    step: Option<Step>,
    below: &mut dyn FnMut(usize) -> usize,
) -> Creation {
    let mut random = Random { content, below };
    match step {
        Some(step) => random.step(creation, step),
        // In the book's order, as later steps depend on earlier ones.
        None => {
            (Step::ALL.iter()).fold(Creation::default(), |made, step| random.step(&made, *step))
        }
    }
}

struct Random<'a> {
    content: &'a Content,
    below: &'a mut dyn FnMut(usize) -> usize,
}

impl Random<'_> {
    /// Tries until the rules have nothing against it. So they're written down only once, in [`review`].
    fn step(&mut self, before: &Creation, step: Step) -> Creation {
        let mut made = before.clone();
        for _ in 0..ATTEMPTS {
            made = before.clone();
            self.choose(&mut made, step);
            self.fill_slots(&mut made, step);
            let steps = review(&made, self.content).steps;
            if (steps.iter()).any(|report| {
                report.step == step && matches!(report.status, Status::Done | Status::Optional)
            }) {
                break;
            }
        }
        made
    }

    fn die(&mut self, sides: u8) -> u8 {
        // Below `sides`, so it fits.
        (self.below)(sides.into()) as u8 + 1
    }

    fn one<'b, T>(&mut self, of: &'b [T]) -> Option<&'b T> {
        match of.len() {
            0 => None,
            len => of.get((self.below)(len)),
        }
    }

    fn choose(&mut self, made: &mut Creation, step: Step) {
        let content = self.content;
        match step {
            Step::Attributes => made.attributes = Some(self.attributes()),
            Step::Background => {
                made.background = self.one(&content.backgrounds).map(|b| b.name.clone());
                made.training = Some(match (self.below)(3) {
                    0 => Training::Quick,
                    1 => Training::Pick {
                        learning: [(); 2].map(|()| Some(self.die(8))),
                    },
                    _ => Training::Roll {
                        rolls: (0..3).map(|_| self.table_roll()).collect(),
                    },
                });
            }
            Step::Class => {
                made.class = self
                    .one(&[
                        ClassChoice::Expert,
                        ClassChoice::Psychic,
                        ClassChoice::Warrior,
                        ClassChoice::ExpertPsychic,
                        ClassChoice::ExpertWarrior,
                        ClassChoice::PsychicWarrior,
                    ])
                    .copied();
            }
            Step::Foci => {
                let is = |test: fn(ClassChoice) -> bool| made.class.is_some_and(test);
                made.foci = Foci {
                    free: self.focus(),
                    expert: is(ClassChoice::is_expert).then(|| self.focus()).flatten(),
                    warrior: is(ClassChoice::is_warrior).then(|| self.focus()).flatten(),
                };
            }
            // These are only slots.
            Step::Powers | Step::FreeSkill => {}
            Step::HitPoints => made.hit_die = Some(self.die(6)),
            Step::Equipment => made.equipment = Some(self.equipment()),
            Step::Identity => {
                let (first, last) = (self.one(FIRST_NAMES), self.one(LAST_NAMES));
                made.name = [first, last]
                    .into_iter()
                    .flatten()
                    .copied()
                    .collect::<Vec<_>>()
                    .join(" ");
                made.goal = self.one(GOALS).map(ToString::to_string).unwrap_or_default();
            }
        }
    }

    fn attributes(&mut self) -> AttributeChoice {
        if (self.below)(2) == 0 {
            let mut left = ARRAY.to_vec();
            return AttributeChoice::Array {
                scores: [(); 6].map(|()| Some(left.swap_remove((self.below)(left.len())))),
            };
        }
        let scores = [(); 6].map(|()| (0..3).map(|_| self.die(6)).sum::<u8>());
        let low: Vec<Attribute> = (Attribute::ALL.into_iter().zip(scores))
            .filter(|(_, score)| *score < 14)
            .map(|(attribute, _)| attribute)
            .collect();
        AttributeChoice::Rolled {
            scores: scores.map(Some),
            raised: self.one(&low).copied(),
        }
    }

    fn table_roll(&mut self) -> TableRoll {
        match (self.below)(2) {
            0 => TableRoll {
                table: Table::Growth,
                result: self.die(6),
            },
            _ => TableRoll {
                table: Table::Learning,
                result: self.die(8),
            },
        }
    }

    fn focus(&mut self) -> Option<FocusChoice> {
        let content = self.content;
        self.one(&content.foci).map(|focus| FocusChoice {
            name: focus.name.clone(),
            again: false,
        })
    }

    /// A package, or armor, a weapon and a few other things, as far as the credits go.
    fn equipment(&mut self) -> Equipment {
        let content = self.content;
        if (self.below)(2) == 0
            && let Some(package) = self.one(&content.packages)
        {
            return Equipment::Package {
                name: package.name.clone(),
            };
        }
        let dice = [self.die(6), self.die(6)];
        let mut credits = (u32::from(dice[0]) + u32::from(dice[1])) * 100;
        let armor: Vec<_> = content.armor.iter().map(|a| (&a.name, a.cost)).collect();
        let weapons: Vec<_> = content.weapons.iter().map(|w| (&w.name, w.cost)).collect();
        let gear: Vec<_> = content.gear.iter().map(|g| (&g.name, g.cost)).collect();
        let mut bought: Vec<Purchase> = Vec::new();
        for shelf in [&armor, &weapons, &gear, &gear, &gear, &gear] {
            let affordable: Vec<(&String, u32)> = (shelf.iter())
                .filter_map(|(name, price)| match price {
                    Price::Credits(price) if *price <= credits => Some((*name, *price)),
                    _ => None,
                })
                .collect();
            let Some((item, price)) = self.one(&affordable) else {
                continue;
            };
            credits -= price;
            match bought.iter_mut().find(|purchase| purchase.item == **item) {
                Some(purchase) => purchase.count += 1,
                None => bought.push(Purchase {
                    item: (*item).clone(),
                    count: 1,
                }),
            }
        }
        Equipment::Credits {
            dice: dice.map(Some),
            bought,
        }
    }

    /// A choice can open others, so it looks again after each.
    fn fill_slots(&mut self, made: &mut Creation, step: Step) {
        let mut filled = BTreeSet::new();
        while let Some(slot) = (review(made, self.content).slots.into_iter())
            .find(|slot| slot.step == step && !filled.contains(&slot.key))
        {
            let chosen = (0..slot.count)
                .filter_map(|_| self.one(&slot.options).cloned())
                .collect();
            made.picks.insert(slot.key.clone(), chosen);
            filled.insert(slot.key);
        }
    }
}

// Made up for Dataslab, not from the book.

const FIRST_NAMES: &[&str] = &[
    "Abena", "Aino", "Amaru", "Anjali", "Bao", "Benedikt", "Camila", "Chidi", "Dilnoza", "Dmitri",
    "Eirlys", "Emeka", "Farah", "Goran", "Hana", "Ibrahim", "Ilse", "Ines", "Jomo", "Kaia",
    "Keoni", "Leilani", "Luca", "Mateo", "Mei", "Nadia", "Nikhil", "Oona", "Pavel", "Quill",
    "Rashid", "Rosa", "Sefa", "Soren", "Tala", "Tomas", "Ulla", "Vela", "Wren", "Yuki", "Zahra",
    "Zoltan",
];

const LAST_NAMES: &[&str] = &[
    "Achterberg",
    "Adeyemi",
    "Bjornsdottir",
    "Castellanos",
    "Dang",
    "Delacroix",
    "Eriksen",
    "Farouk",
    "Gallagher",
    "Haddad",
    "Ivanova",
    "Jimenez",
    "Kamau",
    "Kowalski",
    "Lindqvist",
    "Mahlangu",
    "Marchetti",
    "Nakamura",
    "Okafor",
    "Papadakis",
    "Qureshi",
    "Rautio",
    "Sandoval",
    "Sharma",
    "Tamm",
    "Tuilagi",
    "Umarov",
    "Varga",
    "Whitlock",
    "Xu",
    "Yilmaz",
    "Zielinski",
];

const GOALS: &[&str] = &[
    "Buy a ship of my own",
    "Clear my name",
    "Find out who sent the last message",
    "Find the person who vanished with my savings",
    "Get my family off a dying station",
    "Learn what the old ruins were built for",
    "Make a discovery that carries my name",
    "Never take orders again",
    "Open a bar where nobody asks questions",
    "Pay back a debt to dangerous people",
    "Prove my old mentor wrong",
    "Repay the crew that saved my life",
    "Retire rich, and soon",
    "See a world nobody has mapped",
    "Settle a feud without another funeral",
    "Win back the trust of my sibling",
];
