use crate::{Attribute, Bonus, Class, Error, Source, Total};

/// The hit dice rolled on reaching a level, with the Constitution modifier of that moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitPointRoll {
    dice: Vec<u8>,
    constitution: i32,
}

impl HitPointRoll {
    pub fn new(dice: &[u8], constitution: i32) -> Result<Self, Error> {
        if let Some(die) = dice.iter().find(|die| !(1..=6).contains(*die)) {
            return Err(Error::HitDie(*die));
        }
        Ok(Self {
            dice: dice.to_vec(),
            constitution,
        })
    }

    fn total(&self, class: Class, per_level: &[Bonus]) -> Total {
        let sum = |count: fn(i32, i32) -> i32| -> i32 {
            self.dice
                .iter()
                .map(|die| count(i32::from(*die), self.constitution))
                .sum()
        };
        let dice = sum(|die, _| die);
        let constitution = sum(|_, modifier| modifier);
        let counted = sum(|die, modifier| (die + modifier).max(1));
        let from_class = match class {
            Class::Warrior => 2,
            _ if class.is_partial_warrior() => 2,
            _ => 0,
        };
        let levels = sum(|_, _| 1);
        let total = Total::default()
            .with(Source::HitDice, dice)
            .with(Source::Attribute(Attribute::Constitution), constitution)
            .with(Source::DieMinimum, counted - dice - constitution)
            .with(Source::Class, levels * from_class);
        per_level.iter().fold(total, |total, bonus| {
            total.with(Source::Named(bonus.name.clone()), levels * bonus.value)
        })
    }
}

/// Maximum hit points from the rolls of every level so far, the first one first.
///
/// `per_level` are bonuses of foci and the like for each level. They count from level 1, whenever the focus
/// was taken, and like those of the class when a roll is compared with the maximum before.
pub fn maximum_hit_points(
    class: Class,
    rolls: &[HitPointRoll],
    per_level: &[Bonus],
) -> Result<Total, Error> {
    let mut maximum: Option<Total> = None;
    for (roll, level) in rolls.iter().zip(1..) {
        if roll.dice.len() != level {
            return Err(Error::HitDiceCount {
                level,
                dice: roll.dice.len(),
            });
        }
        let rolled = roll.total(class, per_level);
        maximum = Some(match maximum {
            Some(before) if rolled.value() <= before.value() => {
                before.with(Source::LowRoll(level), 1)
            }
            _ => rolled,
        });
    }
    maximum.ok_or(Error::NoHitDice)
}
