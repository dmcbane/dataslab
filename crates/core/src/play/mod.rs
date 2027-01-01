//! What happens at the table: damage, System Strain, Effort, gear and credits. Pages 31, 32, 59, 61, 66 and 69 of
//! the book.
//!
//! Each [`Action`] becomes a [`Deed`], by [`act`]. A deed holds what came of it and not how, so neither a level
//! gained later nor a changed rule touches what was played before.

mod belongings;

use serde::{Deserialize, Serialize};

use crate::advance::{Character, replay, unfinished};
use crate::content::{Content, WeaponKind};
use crate::creation::Sheet;
use crate::creation::sheet::State;
use crate::{Attribute, Carrying, Score};

use belongings::Hands;
pub use belongings::{Belongings, Changed, Place, Thing};
pub(crate) use belongings::{load, placed};

/// An entry of [`Character::play`]. They're only ever added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Played {
    Deed(Deed),
    /// Cancels the last deed that still counts.
    Undo,
}

/// Something that was done. What it didn't change is missing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deed {
    /// For the log.
    pub text: String,
    /// Broken rules the GM allowed.
    pub broken: Vec<String>,
    /// Why they did.
    pub reason: Option<String>,
    pub body: Option<Body>,
    pub effort: Option<Reserve>,
    pub gear: Option<Changed>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    /// Hit points below the maximum, so a higher maximum raises what's left as well.
    pub lost: u32,
    /// On top, and lost first.
    pub extra: u32,
    pub health: Health,
    /// System Strain that goes away.
    pub strain: u32,
    pub permanent: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Health {
    #[default]
    Well,
    Unconscious,
    /// Mortally wounded.
    Dying,
    /// Stabilized, but any damage kills.
    Frail,
    Dead,
}

/// Effort that isn't free, and points that are there for the scene.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reserve {
    pub committed: Vec<Commitment>,
    pub extra: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Commitment {
    /// For what. It can be empty.
    pub what: String,
    pub until: Until,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Until {
    /// As long as the power is kept up.
    InUse,
    Scene,
    Day,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Single,
    Burst,
    Suppress,
}

/// What can be done. It isn't stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Hurt {
        points: u32,
        lethal: bool,
    },
    Heal {
        points: u32,
        strain: u32,
        /// One of it is used up.
        item: Option<u32>,
    },
    /// Hit points on top, for the scene.
    Extra {
        points: u32,
    },
    Stabilize {
        item: Option<u32>,
    },
    /// Ten minutes after being stabilized or knocked out.
    Recover,
    /// A week or more of care for somebody frail.
    Mend,
    /// Negative points take it away.
    Strain {
        points: i32,
        permanent: bool,
        what: String,
    },
    Commit {
        what: String,
        until: Until,
    },
    /// By its place in the list.
    Release {
        at: usize,
    },
    /// A point of Effort for this scene, beyond the maximum.
    ExtraEffort,
    EndScene,
    /// A night's rest.
    Rest {
        /// Neither hungry nor sick.
        fed: bool,
    },
    Add {
        name: String,
        called: Option<String>,
        count: u32,
        place: Place,
        /// Of one, for what the rules don't know.
        encumbrance: Option<u32>,
        /// For all of them, 0 if they weren't bought.
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        price: u32,
    },
    /// Uses up one.
    Use {
        id: u32,
    },
    Remove {
        id: u32,
        count: u32,
        /// What was paid for all of them, 0 if they weren't sold.
        price: u32,
    },
    Move {
        id: u32,
        count: u32,
        place: Place,
    },
    Fire {
        id: u32,
        mode: Mode,
    },
    Reload {
        id: u32,
    },
    Recharge {
        id: u32,
    },
    Credits {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        change: i64,
        what: String,
    },
    /// Sets everything by hand.
    Correct {
        hit_points: u32,
        extra: u32,
        strain: u32,
        permanent: u32,
        health: Health,
    },
    /// Sets what's in a magazine by hand.
    Left {
        id: u32,
        left: u32,
    },
}

/// What an action comes to. With broken rules, it takes the GM's reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub deed: Deed,
    pub against: Vec<String>,
}

/// Everything that changes during play, as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Playing {
    pub hit_points: u32,
    pub maximum: u32,
    pub extra: u32,
    pub health: Health,
    /// With what's permanent.
    pub strain: u32,
    pub permanent: u32,
    pub most_strain: u32,
    /// Missing for those without psychic powers.
    pub effort: Option<Effort>,
    pub things: Vec<ThingLine>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub credits: i64,
    pub carrying: Option<Carrying>,
    /// Movement with one Move action. Missing if the load is too much for anybody.
    pub metres: Option<u32>,
    /// The first deed first. What's undone is marked, and undoing itself isn't listed.
    pub log: Vec<Past>,
    /// The gear of the start can't change anymore.
    pub tracks_gear: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Effort {
    pub maximum: u32,
    pub extra: u32,
    pub committed: Vec<Commitment>,
    pub free: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ThingLine {
    pub id: u32,
    pub name: String,
    /// What the book calls it, if it has another name here.
    pub of: Option<String>,
    pub count: u32,
    pub place: Place,
    /// Encumbrance of all of it. Missing if nobody can carry it.
    pub items: Option<u32>,
    /// Of a weapon with a magazine.
    pub loaded: Option<Loaded>,
    /// Loose rounds in all of it.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub rounds: Option<u64>,
    /// Cells to recharge.
    pub spent: bool,
    /// Whether one of it could be gone after it's used, as far as the rules know.
    pub usable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Loaded {
    pub left: u32,
    pub of: u32,
    pub burst: bool,
    pub suppresses: bool,
}

/// A deed in the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Past {
    pub text: String,
    pub broken: Vec<String>,
    pub reason: Option<String>,
    pub undone: bool,
}

impl Character {
    /// The deeds that count.
    fn deeds(&self) -> Vec<&Deed> {
        let mut counting = Vec::new();
        for played in &self.play {
            match played {
                Played::Deed(deed) => counting.push(deed),
                Played::Undo => {
                    counting.pop();
                }
            }
        }
        counting
    }

    /// Whether any deed counts that isn't undone.
    pub fn has_played(&self) -> bool {
        !self.deeds().is_empty()
    }

    /// Whether the gear isn't that of the start anymore.
    pub fn tracks_gear(&self) -> bool {
        belongings(self).is_some()
    }
}

/// What the character has, if it was ever changed.
pub(crate) fn belongings(character: &Character) -> Option<Belongings> {
    let mut now = None;
    for changed in character
        .deeds()
        .iter()
        .filter_map(|deed| deed.gear.as_ref())
    {
        now.get_or_insert_with(Belongings::default).change(changed);
    }
    now
}

/// The last deed that changed a part of the character says how it is.
fn last<'a, T>(deeds: &[&'a Deed], part: fn(&'a Deed) -> Option<&'a T>) -> Option<&'a T> {
    deeds.iter().rev().find_map(|deed| part(deed))
}

/// A character at the table.
struct Now {
    body: Body,
    reserve: Reserve,
    gear: Belongings,
    level: u32,
    maximum: u32,
    effort: Option<u32>,
    strength: Score,
    constitution: u32,
    sheet: Sheet,
}

impl Now {
    fn new(character: &Character, content: &Content) -> Result<Self, String> {
        let missing = unfinished(&character.start, content);
        if !missing.is_empty() {
            return Err(missing.join(". "));
        }
        let (past, _) = replay(character, content);
        let state: &State<'_> = &past.last().expect("the start is always there").state;
        let sheet = Sheet::new(state, content);
        let score = |attribute: Attribute| {
            let score = state.scores[attribute as usize].as_ref()?.value();
            Score::new(u8::try_from(score).ok()?).ok()
        };
        let not_known = |what: &str| format!("The character's {what} isn't known");
        let maximum = (sheet.hit_points.as_ref()).ok_or_else(|| not_known("hit points"))?;
        let strength = score(Attribute::Strength).ok_or_else(|| not_known("Strength"))?;
        let constitution =
            score(Attribute::Constitution).ok_or_else(|| not_known("Constitution"))?;
        let deeds = character.deeds();
        Ok(Self {
            body: last(&deeds, |deed| deed.body.as_ref())
                .copied()
                .unwrap_or_default(),
            reserve: last(&deeds, |deed| deed.effort.as_ref())
                .cloned()
                .unwrap_or_default(),
            gear: Belongings {
                things: state.items.clone(),
                credits: state.credits.unwrap_or(0),
            },
            level: state.level.into(),
            maximum: u32::try_from(maximum.value()).unwrap_or(0),
            effort: (sheet.effort.as_ref()).map(|most| u32::try_from(most.value()).unwrap_or(0)),
            strength,
            constitution: constitution.get().into(),
            sheet,
        })
    }

    fn hit_points(&self) -> u32 {
        let left = self.maximum.saturating_sub(self.body.lost);
        match self.body.health {
            Health::Well => left.max(1),
            Health::Frail => left,
            Health::Unconscious | Health::Dying | Health::Dead => 0,
        }
    }

    fn free_effort(&self) -> u32 {
        (self.effort.unwrap_or(0))
            .saturating_add(self.reserve.extra)
            .saturating_sub(self.reserve.committed.len() as u32)
    }
}

/// Nothing while the start isn't finished.
pub fn playing(character: &Character, content: &Content) -> Option<Playing> {
    let now = Now::new(character, content).ok()?;
    let mut log: Vec<Past> = Vec::new();
    let mut counting = Vec::new();
    for played in &character.play {
        match played {
            Played::Deed(deed) => {
                counting.push(log.len());
                log.push(Past {
                    text: deed.text.clone(),
                    broken: deed.broken.clone(),
                    reason: deed.reason.clone(),
                    undone: false,
                });
            }
            Played::Undo => {
                if let Some(last) = counting.pop() {
                    log[last].undone = true;
                }
            }
        }
    }
    let things = (now.gear.things.iter())
        .map(|thing| {
            let weapon = thing.weapon(content);
            ThingLine {
                id: thing.id,
                name: thing.shown().to_owned(),
                of: thing.called.as_ref().map(|_| thing.name.clone()),
                count: thing.count,
                place: thing.place,
                items: thing.items(content),
                loaded: weapon.and_then(|weapon| {
                    let of = weapon.magazine?;
                    Some(Loaded {
                        left: thing.left.unwrap_or(of).min(of),
                        of,
                        burst: weapon.burst,
                        suppresses: weapon.suppresses,
                    })
                }),
                rounds: thing.rounds(content),
                usable: match (weapon, thing.gear(content)) {
                    (Some(weapon), _) => {
                        weapon.kind != WeaponKind::Melee && weapon.magazine.is_none()
                    }
                    (None, Some(gear)) => {
                        !gear.worn && gear.rounds.is_none() && thing.left.is_none()
                    }
                    (None, None) => content.price(&thing.name).is_none(),
                },
                spent: thing.left.is_some()
                    && (thing.gear(content)).is_some_and(|gear| gear.rechargeable),
            }
        })
        .collect();
    Some(Playing {
        hit_points: now.hit_points(),
        maximum: now.maximum,
        extra: now.body.extra,
        health: now.body.health,
        strain: now.body.strain.saturating_add(now.body.permanent),
        permanent: now.body.permanent,
        most_strain: now.constitution,
        effort: now.effort.map(|maximum| Effort {
            maximum,
            extra: now.reserve.extra,
            committed: now.reserve.committed.clone(),
            free: now.free_effort(),
        }),
        things,
        credits: now.gear.credits,
        metres: (now.sheet.carrying).and_then(|carrying| carrying.level.metres_per_round()),
        carrying: now.sheet.carrying,
        log,
        tracks_gear: character.tracks_gear(),
    })
}

/// What an action would do. An error is something that can't be done at all.
pub fn act(character: &Character, action: &Action, content: &Content) -> Result<Outcome, String> {
    let now = Now::new(character, content)?;
    let mut run = Run {
        body: now.body,
        reserve: now.reserve.clone(),
        hands: Hands {
            own: now.gear.clone(),
            content,
            against: Vec::new(),
        },
        now: &now,
    };
    let text = run.act(action)?;
    let Hands { own, against, .. } = run.hands;
    Ok(Outcome {
        deed: Deed {
            text,
            broken: against.clone(),
            reason: None,
            body: (run.body != now.body).then_some(run.body),
            effort: (run.reserve != now.reserve).then_some(run.reserve),
            gear: (own != now.gear).then(|| belongings(character).unwrap_or_default().to(&own)),
        },
        against,
    })
}

struct Run<'a> {
    now: &'a Now,
    body: Body,
    reserve: Reserve,
    hands: Hands<'a>,
}

impl Run<'_> {
    fn act(&mut self, action: &Action) -> Result<String, String> {
        let before = load(&self.now.gear.things, self.hands.content);
        let strength = self.now.strength;
        match action {
            Action::Hurt { points, lethal } => self.hurt(*points, *lethal),
            Action::Heal {
                points,
                strain,
                item,
            } => self.heal(*points, *strain, *item),
            Action::Extra { points } => {
                some(*points)?;
                self.living()?;
                // The book doesn't say that such effects add up.
                self.body.extra = self.body.extra.max(*points);
                Ok(format!("{} on top for the scene", hit_points(*points)))
            }
            Action::Stabilize { item } => {
                if self.body.health != Health::Dying {
                    return Err("They aren't mortally wounded".into());
                }
                let with = self.use_up(*item)?;
                self.body.health = Health::Frail;
                self.body.lost = self.now.maximum;
                Ok(format!("Stabilized{with}"))
            }
            Action::Recover => self.recover(),
            Action::Mend => {
                if self.body.health != Health::Frail {
                    return Err("Nobody has to be nursed back to health".into());
                }
                self.recover_to_1();
                self.body.health = Health::Well;
                Ok("Nursed back to health".into())
            }
            Action::Strain {
                points,
                permanent,
                what,
            } => self.strain(*points, *permanent, what),
            Action::Commit { what, until } => self.commit(what, *until),
            Action::Release { at } => {
                if *at >= self.reserve.committed.len() {
                    return Err("That Effort is free already".into());
                }
                let freed = self.reserve.committed.remove(*at);
                Ok(format!("Effort back{}", after(": ", &freed.what)))
            }
            Action::ExtraEffort => {
                self.effort()?;
                self.reserve.extra = self.reserve.extra.saturating_add(1);
                Ok("1 more Effort for the scene".into())
            }
            Action::EndScene => {
                self.end_scene();
                Ok("End of the scene".into())
            }
            Action::Rest { fed } => self.rest(*fed),
            Action::Correct {
                hit_points,
                extra,
                strain,
                permanent,
                health,
            } => {
                let most = self.now.maximum;
                if *hit_points > most {
                    return Err(format!("The maximum is {}", self::hit_points(most)));
                }
                let can_be_0 = *health != Health::Well;
                let can_be_more = matches!(health, Health::Well | Health::Frail);
                if (*hit_points == 0 && !can_be_0) || (*hit_points > 0 && !can_be_more) {
                    return Err(format!(
                        "With {}, nobody is {}",
                        self::hit_points(*hit_points),
                        named(*health)
                    ));
                }
                self.body = Body {
                    lost: most - hit_points,
                    extra: *extra,
                    health: *health,
                    strain: *strain,
                    permanent: *permanent,
                };
                Ok(format!(
                    "Corrected: {} of {}, System Strain {}, {}",
                    hit_points,
                    self::hit_points(most),
                    strain.saturating_add(*permanent),
                    named(*health)
                ))
            }
            Action::Add {
                name,
                called,
                count,
                place,
                encumbrance,
                price,
            } => {
                let thing = Thing {
                    id: 0,
                    name: name.trim().into(),
                    called: called.clone(),
                    count: *count,
                    place: *place,
                    left: None,
                    encumbrance: match content_knows(self.hands.content, name.trim()) {
                        true => None,
                        false => *encumbrance,
                    },
                };
                let what = counted(*count, thing.shown());
                self.hands.add(thing)?;
                self.hands.compare_load(before, strength);
                match price {
                    0 => Ok(format!("Got {what}")),
                    _ => {
                        self.hands.pay(-i64::from(*price))?;
                        Ok(format!("Bought {what} for {price} credits"))
                    }
                }
            }
            Action::Use { id } => {
                let used = self.hands.take(*id, 1)?;
                Ok(format!("Used up {}", counted(1, used.shown())))
            }
            Action::Remove { id, count, price } => {
                let gone = self.hands.take(*id, *count)?;
                let what = counted(*count, gone.shown());
                match price {
                    0 => Ok(format!("Gave up {what}")),
                    _ => {
                        self.hands.pay(i64::from(*price))?;
                        Ok(format!("Sold {what} for {price} credits"))
                    }
                }
            }
            Action::Move { id, count, place } => {
                let what = counted(*count, &self.hands.shown(*id)?);
                self.hands.move_to(*id, *count, *place)?;
                self.hands.compare_load(before, strength);
                Ok(match place {
                    Place::Readied => format!("Readied {what}"),
                    Place::Stowed => format!("Stowed {what}"),
                    Place::Elsewhere => format!("Left {what} elsewhere"),
                })
            }
            Action::Fire { id, mode } => self.fire(*id, *mode),
            Action::Reload { id } => self.hands.reload(*id),
            Action::Recharge { id } => {
                let what = self.hands.shown(*id)?;
                self.hands.recharge(*id)?;
                Ok(format!("{what} recharged"))
            }
            Action::Credits { change, what } => {
                if *change == 0 {
                    return Err("0 credits change nothing".into());
                }
                self.hands.pay(*change)?;
                Ok(format!("{change:+} credits{}", after(": ", what)))
            }
            Action::Left { id, left } => {
                let what = self.hands.shown(*id)?;
                self.hands.set_left(*id, *left)?;
                Ok(format!("Corrected: {left} in {what}"))
            }
        }
    }

    fn living(&self) -> Result<(), String> {
        match self.body.health {
            Health::Dead => Err("The character is dead".into()),
            _ => Ok(()),
        }
    }

    fn hurt(&mut self, points: u32, lethal: bool) -> Result<String, String> {
        some(points)?;
        self.living()?;
        let absorbed = points.min(self.body.extra);
        self.body.extra -= absorbed;
        let points_left = points - absorbed;
        let kind = if lethal { "" } else { "non-lethal " };
        let done = format!("{points} {kind}damage");
        if points_left == 0 {
            return Ok(format!("{done}, taken by the extra hit points"));
        }
        let now = self.now.hit_points();
        let health = match self.body.health {
            Health::Dying | Health::Frail => Health::Dead,
            Health::Unconscious if !lethal => Health::Unconscious,
            Health::Well if points_left < now => Health::Well,
            _ if lethal => Health::Dying,
            _ => Health::Unconscious,
        };
        let left = now.saturating_sub(points_left);
        self.body.health = health;
        if health == Health::Well {
            self.body.lost = self.now.maximum.saturating_sub(left);
            return Ok(format!("{done}, {} left", hit_points(left)));
        }
        self.body.lost = self.now.maximum;
        Ok(format!("{done}: {}", named(health)))
    }

    fn heal(&mut self, points: u32, strain: u32, item: Option<u32>) -> Result<String, String> {
        some(points)?;
        self.living()?;
        if self.body.health == Health::Dying {
            return Err("They have to be stabilized first".into());
        }
        let with = self.use_up(item)?;
        self.add_strain(strain, false);
        let most = self.now.maximum;
        let now = self.now.hit_points().saturating_add(points).min(most);
        self.body.lost = most - now;
        // Regaining hit points ends the fragility too.
        self.body.health = Health::Well;
        let strained = match strain {
            0 => String::new(),
            _ => format!(" for {strain} System Strain"),
        };
        Ok(format!(
            "Healed {points}{with}{strained}, {now} of {} left",
            hit_points(most)
        ))
    }

    fn use_up(&mut self, item: Option<u32>) -> Result<String, String> {
        match item {
            Some(id) => Ok(format!(" with {}", self.hands.take(id, 1)?.shown())),
            None => Ok(String::new()),
        }
    }

    fn recover_to_1(&mut self) {
        if self.now.hit_points() == 0 {
            self.body.lost = self.now.maximum.saturating_sub(1);
        }
    }

    fn recover(&mut self) -> Result<String, String> {
        match self.body.health {
            Health::Unconscious => self.body.health = Health::Well,
            Health::Frail if self.now.hit_points() == 0 => {}
            _ => return Err("Nobody has to come round".into()),
        }
        self.recover_to_1();
        Ok("Came round after ten minutes with 1 hit point".into())
    }

    fn add_strain(&mut self, points: u32, permanent: bool) {
        let to = match permanent {
            true => &mut self.body.permanent,
            false => &mut self.body.strain,
        };
        *to = to.saturating_add(points);
        let all = self.body.strain.saturating_add(self.body.permanent);
        let most = self.now.constitution;
        if points > 0 && all > most {
            self.hands.against.push(format!(
                "System Strain can't go above Constitution {most}, so it has no effect"
            ));
        }
    }

    fn strain(&mut self, points: i32, permanent: bool, what: &str) -> Result<String, String> {
        let kind = if permanent { "permanent " } else { "" };
        let by = points.unsigned_abs();
        match points {
            0 => return Err("0 System Strain changes nothing".into()),
            1.. => self.add_strain(by, permanent),
            _ => {
                let from = match permanent {
                    true => &mut self.body.permanent,
                    false => &mut self.body.strain,
                };
                *from = (from.checked_sub(by))
                    .ok_or_else(|| format!("There isn't that much {kind}System Strain"))?;
            }
        }
        Ok(format!(
            "{points:+} {kind}System Strain{}",
            after(": ", what)
        ))
    }

    fn effort(&self) -> Result<(), String> {
        match self.now.effort {
            Some(_) => Ok(()),
            None => Err("The character has no Effort".into()),
        }
    }

    fn commit(&mut self, what: &str, until: Until) -> Result<String, String> {
        self.effort()?;
        if self.now.free_effort() == 0 {
            self.hands.against.push("There's no Effort left".into());
        }
        self.reserve.committed.push(Commitment {
            what: what.trim().into(),
            until,
        });
        let long = match until {
            Until::InUse => "while it's in use",
            Until::Scene => "for the scene",
            Until::Day => "for the day",
        };
        Ok(format!("Committed Effort {long}{}", after(": ", what)))
    }

    fn end_scene(&mut self) {
        self.body.extra = 0;
        self.reserve.extra = 0;
        (self.reserve.committed).retain(|one| one.until != Until::Scene);
    }

    fn rest(&mut self, fed: bool) -> Result<String, String> {
        self.living()?;
        match self.body.health {
            Health::Dying => return Err("They have to be stabilized first".into()),
            Health::Frail => self.recover_to_1(),
            Health::Unconscious | Health::Well => {
                let now = self.now.hit_points().max(1).saturating_add(self.now.level);
                self.body.lost = self.now.maximum.saturating_sub(now);
                self.body.health = Health::Well;
            }
            Health::Dead => {}
        }
        self.body.extra = 0;
        self.reserve = Reserve::default();
        if fed {
            self.body.strain = self.body.strain.saturating_sub(1);
        }
        Ok(match fed {
            true => "A night's rest".into(),
            false => "A night's rest, hungry or sick".into(),
        })
    }

    fn fire(&mut self, id: u32, mode: Mode) -> Result<String, String> {
        let name = self.hands.shown(id)?;
        let content = self.hands.content;
        let weapon = (self.hands.own.things.iter())
            .find(|thing| thing.id == id)
            .and_then(|thing| thing.weapon(content));
        // A burst is three rounds, and suppressing takes double the usual ammunition.
        let (shots, can, how) = match mode {
            Mode::Single => (1, true, ""),
            Mode::Burst => (3, weapon.is_some_and(|w| w.burst), " in a burst"),
            Mode::Suppress => (2, weapon.is_some_and(|w| w.suppresses), " to suppress"),
        };
        let left = self.hands.fire(id, shots)?;
        if !can {
            self.hands.against.push(format!("{name} can't fire{how}"));
        }
        Ok(format!("Fired {name}{how}, {left} left"))
    }
}

fn some(points: u32) -> Result<(), String> {
    match points {
        0 => Err("0 points change nothing".into()),
        _ => Ok(()),
    }
}

fn hit_points(points: u32) -> String {
    match points {
        1 => "1 hit point".into(),
        _ => format!("{points} hit points"),
    }
}

fn named(health: Health) -> &'static str {
    match health {
        Health::Well => "up and about",
        Health::Unconscious => "unconscious",
        Health::Dying => "mortally wounded",
        Health::Frail => "stabilized but frail",
        Health::Dead => "dead",
    }
}

fn counted(count: u32, name: &str) -> String {
    match count {
        1 => name.to_owned(),
        _ => format!("{count} × {name}"),
    }
}

/// Text that may be empty, with what goes before it otherwise.
fn after(before: &str, text: &str) -> String {
    match text.trim() {
        "" => String::new(),
        text => format!("{before}{text}"),
    }
}

fn content_knows(content: &Content, name: &str) -> bool {
    content.price(name).is_some()
}
