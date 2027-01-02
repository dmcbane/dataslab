//! What a character has, where it is, and what's loaded. Pages 61 and 66 to 75 of the book.

use serde::{Deserialize, Serialize};

use crate::content::{Ammunition, Content, Encumbrance, Gear, Weapon};
use crate::creation::review::Owned;
use crate::said::{Said, book};
use crate::{EncumbranceLevel, Load, Score, carrying, say, say_n};

/// What's tracked once gear has changed during play.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Belongings {
    pub things: Vec<Thing>,
    pub credits: i64,
}

/// What a deed changed about them. It's all of them in the first one that did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Changed {
    /// As they are now, by id.
    pub things: Vec<Thing>,
    /// The ids of what isn't there anymore.
    pub gone: Vec<u32>,
    pub credits: i64,
}

impl Belongings {
    pub(super) fn to(&self, after: &Self) -> Changed {
        let has = |all: &[Thing], id| all.iter().any(|thing| thing.id == id);
        Changed {
            things: (after.things.iter())
                .filter(|thing| !self.things.contains(thing))
                .cloned()
                .collect(),
            gone: (self.things.iter().map(|thing| thing.id))
                .filter(|id| !has(&after.things, *id))
                .collect(),
            credits: after.credits,
        }
    }

    pub(super) fn change(&mut self, by: &Changed) {
        self.things.retain(|thing| !by.gone.contains(&thing.id));
        for thing in &by.things {
            match self.things.iter_mut().find(|own| own.id == thing.id) {
                Some(own) => *own = thing.clone(),
                None => self.things.push(thing.clone()),
            }
        }
        self.credits = by.credits;
    }
}

/// One or more of the same.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thing {
    /// Stays the same while there's any of it.
    pub id: u32,
    /// What the book calls it, if it's in there.
    pub name: String,
    pub called: Option<String>,
    pub count: u32,
    pub place: Place,
    /// Rounds in the magazine of a weapon, in an open box of ammunition, or 0 for spent cells. None is full.
    pub left: Option<u32>,
    /// Of one, for what the rules don't know.
    pub encumbrance: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// At hand or worn.
    Readied,
    Stowed,
    /// Not carried, such as on the ship.
    Elsewhere,
}

/// What can be the same kind of thing in two places.
type Kind<'a> = (&'a str, Option<&'a str>, Option<u32>);

impl Thing {
    fn kind(&self) -> Kind<'_> {
        (&self.name, self.called.as_deref(), self.encumbrance)
    }

    pub fn shown(&self) -> &str {
        self.called.as_deref().unwrap_or(&self.name)
    }

    pub fn weapon<'a>(&self, content: &'a Content) -> Option<&'a Weapon> {
        content.weapons.iter().find(|known| known.name == self.name)
    }

    pub fn gear<'a>(&self, content: &'a Content) -> Option<&'a Gear> {
        content.gear.iter().find(|known| known.name == self.name)
    }

    /// Loose rounds in all of it.
    pub fn rounds(&self, content: &Content) -> Option<u64> {
        let of = self.gear(content)?.rounds?;
        let open = of - self.left.unwrap_or(of).min(of);
        Some((u64::from(self.count) * u64::from(of)).saturating_sub(open.into()))
    }

    /// The items all of it counts as. None if it's too heavy to carry.
    pub fn items(&self, content: &Content) -> Option<u32> {
        if let Some(gear) = self.gear(content) {
            return match gear.encumbrance {
                Encumbrance::Items(each) => {
                    Some(each.saturating_mul(self.count.div_ceil(gear.bundle.max(1))))
                }
                Encumbrance::Mounted => None,
            };
        }
        let armor = content.armor.iter().find(|known| known.name == self.name);
        let known = (armor.map(|armor| armor.encumbrance))
            .or_else(|| Some(self.weapon(content)?.encumbrance));
        match known {
            Some(Encumbrance::Mounted) => None,
            Some(Encumbrance::Items(each)) => Some(each.saturating_mul(self.count)),
            None => Some(self.encumbrance.unwrap_or(1).saturating_mul(self.count)),
        }
    }
}

/// Where things are. If nobody has said so, it's one armor and shield worn, like a backpack, and weapons at hand as
/// long as they don't slow anybody down. The rest is stowed.
pub(crate) fn placed(owned: &[Owned], strength: Option<Score>, content: &Content) -> Vec<Thing> {
    let mut things: Vec<Thing> = (owned.iter().zip(1..))
        .map(|(owned, id)| Thing {
            id,
            name: owned.item.clone(),
            called: owned.called.clone(),
            count: owned.count,
            place: owned.place.unwrap_or(Place::Stowed),
            left: None,
            encumbrance: None,
        })
        .collect();
    let open = |at: usize| owned[at].place.is_none();
    for shield in [false, true] {
        let worn = |thing: &Thing| {
            thing.place == Place::Readied
                && (content.armor.iter()).any(|a| a.name == thing.name && a.shield == shield)
        };
        if things.iter().any(worn) {
            continue;
        }
        let best = (things.iter().enumerate())
            .filter(|(at, _)| open(*at))
            .filter_map(|(at, thing)| {
                let armor = content.armor.iter().find(|a| a.name == thing.name)?;
                (armor.shield == shield).then_some((at, armor.armor_class))
            })
            // The first of several.
            .rev()
            .max_by_key(|(_, armor_class)| *armor_class);
        if let Some((at, _)) = best {
            things[at].place = Place::Readied;
        }
    }
    for (at, thing) in things.iter_mut().enumerate() {
        if thing.items(content).is_none() {
            thing.place = Place::Elsewhere;
        } else if open(at) && thing.gear(content).is_some_and(|gear| gear.worn) {
            thing.place = Place::Readied;
        }
    }
    let limit = strength.map_or(u32::MAX, |strength| {
        carrying(strength, Load::default()).readied.unencumbered
    });
    for at in 0..things.len() {
        let thing = &things[at];
        if open(at) && thing.weapon(content).is_some() {
            let more = thing.items(content).unwrap_or(0);
            if load(&things, content).readied.saturating_add(more) <= limit {
                things[at].place = Place::Readied;
            }
        }
    }
    things
}

pub(crate) fn load(things: &[Thing], content: &Content) -> Load {
    let at = |place| {
        (things.iter())
            .filter(|thing| thing.place == place)
            .map(|thing| thing.items(content).unwrap_or(0))
            .fold(0, u32::saturating_add)
    };
    Load {
        readied: at(Place::Readied),
        stowed: at(Place::Stowed),
    }
}

/// What changes belongings. What can't be done at all is an error, and broken rules are collected.
pub(super) struct Hands<'a> {
    pub own: Belongings,
    pub content: &'a Content,
    pub against: Vec<Said>,
}

impl Hands<'_> {
    fn at(&self, id: u32) -> Result<usize, Said> {
        let found = self.own.things.iter().position(|thing| thing.id == id);
        found.ok_or_else(|| say!("That isn't there anymore"))
    }

    pub fn shown(&self, id: u32) -> Result<String, Said> {
        Ok(self.own.things[self.at(id)?].shown().to_owned())
    }

    /// Puts something down, on top of the same if that's there.
    fn put(&mut self, mut thing: Thing) -> Result<(), Said> {
        let content = self.content;
        let box_of = thing.gear(content).and_then(|gear| gear.rounds);
        let same = (self.own.things.iter_mut())
            .filter(|other| other.kind() == thing.kind() && other.place == thing.place)
            .find(|other| box_of.is_some() || other.left == thing.left);
        match (same, box_of) {
            (Some(same), Some(of)) => {
                let all = same.rounds(content).unwrap_or(0) + thing.rounds(content).unwrap_or(0);
                same.count = boxes(all, of)?;
                same.left = open(all, of);
            }
            (Some(same), None) => {
                let count = same.count.checked_add(thing.count);
                same.count = count.ok_or_else(|| say!("That's too many"))?;
            }
            (None, _) => {
                let taken = self.own.things.iter().any(|other| other.id == thing.id);
                if thing.id == 0 || taken {
                    let last = self.own.things.iter().map(|other| other.id).max();
                    let next = last.unwrap_or(0).checked_add(1);
                    thing.id = next.ok_or_else(|| say!("There's no room for more things"))?;
                }
                self.own.things.push(thing);
            }
        }
        Ok(())
    }

    /// Takes some away. Of ammunition, the open box goes last.
    pub fn take(&mut self, id: u32, count: u32) -> Result<Thing, Said> {
        let at = self.at(id)?;
        let thing = &mut self.own.things[at];
        if count == 0 {
            return Err(say!("0 of something is nothing"));
        }
        let Some(rest) = thing.count.checked_sub(count) else {
            return Err(say!(
                "There are only {count} {thing}",
                count = thing.count,
                thing = book(thing.shown())
            ));
        };
        if rest == 0 {
            return Ok(self.own.things.remove(at));
        }
        thing.count = rest;
        let is_box = (thing.gear(self.content)).is_some_and(|gear| gear.rounds.is_some());
        Ok(Thing {
            count,
            left: if is_box { None } else { thing.left },
            ..thing.clone()
        })
    }

    pub fn add(&mut self, thing: Thing) -> Result<(), Said> {
        if thing.count == 0 {
            return Err(say!("0 of something is nothing"));
        }
        if thing.name.trim().is_empty() {
            return Err(say!("What is it?"));
        }
        self.carried(&thing)?;
        self.put(thing)
    }

    pub fn move_to(&mut self, id: u32, count: u32, place: Place) -> Result<(), Said> {
        let thing = Thing {
            place,
            ..self.take(id, count)?
        };
        self.carried(&thing)?;
        self.put(thing)
    }

    fn carried(&self, thing: &Thing) -> Result<(), Said> {
        if thing.place != Place::Elsewhere && thing.items(self.content).is_none() {
            return Err(say!("Nobody can carry {name}", name = book(thing.shown())));
        }
        Ok(())
    }

    /// Whether the load became more than the rules allow anybody.
    pub fn compare_load(&mut self, before: Load, strength: Score) {
        let now = load(&self.own.things, self.content);
        let too_much = carrying(strength, now).level == EncumbranceLevel::TooMuch;
        if too_much && (now.readied > before.readied || now.stowed > before.stowed) {
            self.against
                .push(say!("That's more than they can carry at all"));
        }
    }

    pub fn pay(&mut self, change: i64) -> Result<(), Said> {
        let after = self.own.credits.checked_add(change);
        self.own.credits = after.ok_or_else(|| say!("Nobody has that many credits"))?;
        if self.own.credits < 0 && change < 0 {
            self.against.push(say_n!(
                -self.own.credits,
                "There is {n} credit missing",
                "There are {n} credits missing"
            ));
        }
        Ok(())
    }

    /// The place of one weapon with a magazine, off its stack, and the size of that.
    fn gun(&mut self, id: u32) -> Result<(usize, u32), Said> {
        let at = self.at(id)?;
        let thing = &self.own.things[at];
        let magazine = thing.weapon(self.content).and_then(|w| w.magazine);
        let Some(magazine) = magazine else {
            return Err(say!("{name} has no magazine", name = book(thing.shown())));
        };
        if thing.count == 1 {
            return Ok((at, magazine));
        }
        // The rest keeps its magazines, and this one its id.
        let last = self.own.things.iter().map(|other| other.id).max();
        let next = last.unwrap_or(0).checked_add(1);
        let rest = Thing {
            id: next.ok_or_else(|| say!("There's no room for more things"))?,
            count: thing.count - 1,
            ..thing.clone()
        };
        self.own.things[at].count = 1;
        self.own.things.insert(at + 1, rest);
        Ok((at, magazine))
    }

    /// Returns how many are left.
    pub fn fire(&mut self, id: u32, shots: u32) -> Result<u32, Said> {
        let (at, magazine) = self.gun(id)?;
        let thing = &mut self.own.things[at];
        let there = thing.left.unwrap_or(magazine).min(magazine);
        let Some(left) = there.checked_sub(shots) else {
            return Err(match there {
                0 => say!("{name} is empty", name = book(thing.shown())),
                _ => say!(
                    "{name} has only {there} left, not {shots}",
                    name = book(thing.shown()),
                    there,
                    shots
                ),
            });
        };
        thing.left = Some(left);
        let mounted = thing.items(self.content).is_none();
        if thing.place != Place::Readied && !mounted {
            let text = say!("{name} isn't Readied", name = book(thing.shown()));
            self.against.push(text);
        }
        Ok(left)
    }

    pub fn set_left(&mut self, id: u32, left: u32) -> Result<(), Said> {
        let (at, magazine) = self.gun(id)?;
        let thing = &mut self.own.things[at];
        if left > magazine {
            return Err(say!(
                "{name} holds only {magazine}",
                name = book(thing.shown()),
                magazine
            ));
        }
        thing.left = (left < magazine).then_some(left);
        Ok(())
    }

    /// Returns what was done.
    pub fn reload(&mut self, id: u32) -> Result<Said, Said> {
        let content = self.content;
        let (at, magazine) = self.gun(id)?;
        let gun = self.own.things[at].clone();
        let name = gun.shown();
        let left = gun.left.unwrap_or(magazine).min(magazine);
        let missing = magazine - left;
        if missing == 0 {
            return Err(say!("{name} is full", name = book(name)));
        }
        let weapon = gun.weapon(content).expect("only weapons have a magazine");
        match &weapon.ammunition {
            None => Err(say!(
                "The rules don't say what {name} fires",
                name = book(name)
            )),
            Some(Ammunition::Credits(each)) => {
                let cost = i64::from(*each) * i64::from(missing);
                self.pay(-cost)?;
                self.own.things[at].left = None;
                Ok(say_n!(
                    cost,
                    "{name} reloaded for {n} credit",
                    "{name} reloaded for {n} credits",
                    name = book(name)
                ))
            }
            Some(Ammunition::Item(item)) => {
                let cell = (content.gear.iter()).any(|g| g.name == *item && g.rechargeable);
                let found = match cell {
                    true => self.swap(item)?,
                    false => self.load_rounds(item, missing)?,
                };
                if found == 0 {
                    return Err(say!(
                        "There's no {item} at hand or stowed",
                        item = book(item)
                    ));
                }
                let now = if cell { magazine } else { left + found };
                // Swapping may have moved it.
                let at = self.at(id)?;
                self.own.things[at].left = (now < magazine).then_some(now);
                Ok(say!(
                    "{name} reloaded: {now} of {magazine}",
                    name = book(name),
                    now,
                    magazine
                ))
            }
        }
    }

    /// Where there's some of an item that isn't used up, what's Readied first.
    fn supply(&self, item: &str) -> Option<u32> {
        let at = |place| {
            (self.own.things.iter())
                .filter(|thing| thing.name == item && thing.place == place)
                // A cell that's spent, or an empty box.
                .filter(|thing| thing.left != Some(0) || thing.rounds(self.content) > Some(0))
                .min_by_key(|thing| thing.left.is_none())
                .map(|thing| thing.id)
        };
        at(Place::Readied).or_else(|| at(Place::Stowed))
    }

    /// One cell for another. The spent one is kept to be recharged.
    fn swap(&mut self, item: &str) -> Result<u32, Said> {
        let Some(id) = self.supply(item) else {
            return Ok(0);
        };
        let mut cell = self.take(id, 1)?;
        cell.left = Some(0);
        self.put(cell)?;
        Ok(1)
    }

    /// Returns how many there were, up to what's missing.
    fn load_rounds(&mut self, item: &str, missing: u32) -> Result<u32, Said> {
        let mut found = 0;
        while found < missing {
            let Some(id) = self.supply(item) else { break };
            let at = self.at(id)?;
            let of = (self.own.things[at].gear(self.content)).and_then(|gear| gear.rounds);
            let (Some(of), Some(there)) = (of, self.own.things[at].rounds(self.content)) else {
                return Err(say!("{item} has no loose rounds", item = book(item)));
            };
            let taken = there.min(u64::from(missing - found));
            found += taken as u32;
            let rest = there - taken;
            if rest == 0 {
                self.own.things.remove(at);
            } else {
                self.own.things[at].count = boxes(rest, of)?;
                self.own.things[at].left = open(rest, of);
            }
        }
        Ok(found)
    }

    pub fn recharge(&mut self, id: u32) -> Result<(), Said> {
        let at = self.at(id)?;
        let thing = &self.own.things[at];
        if !thing.gear(self.content).is_some_and(|g| g.rechargeable) {
            return Err(say!(
                "{name} can't be recharged",
                name = book(thing.shown())
            ));
        }
        if thing.left.is_none() {
            return Err(say!("{name} is full", name = book(thing.shown())));
        }
        let mut cell = self.own.things.remove(at);
        cell.left = None;
        self.put(cell)
    }
}

fn boxes(rounds: u64, of: u32) -> Result<u32, Said> {
    u32::try_from(rounds.div_ceil(of.into())).map_err(|_| say!("That's too many"))
}

/// What's in the open box, if there's one.
fn open(rounds: u64, of: u32) -> Option<u32> {
    match (rounds % u64::from(of)) as u32 {
        0 => None,
        left => Some(left),
    }
}
