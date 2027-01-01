//! The share links of swncharactercreator.com. They hold the choices and rolls of its steps, which are much those
//! of the book, so the character is made again from them. What's still missing can be chosen in the editor.

use std::collections::VecDeque;

use dataslab_core::content::{Background, Content, Growth, SkillPick};
use dataslab_core::creation::{
    ARRAY, AttributeChoice, ClassChoice, Creation, Equipment, FocusChoice, Slot, SlotKind, Table,
    TableRoll, Training, review,
};
use dataslab_core::{Attribute, Discipline};

use crate::names::{self, plain};
use crate::{Error, Import, LeftOut};

const LONGEST: usize = 10_000;
/// What a link has to have at least one of.
const KNOWN: [&str; 11] = [
    "name",
    "background",
    "class",
    "hp",
    "equipment",
    "growth",
    "learning",
    "picked",
    "focus1",
    "focus2",
    "focus3",
];
const ROLLS: usize = 3;

/// Something chosen, which has no place yet.
struct Pool {
    /// Skills and disciplines. The link doesn't say what each was chosen for.
    skills: Vec<String>,
    techniques: Vec<String>,
    /// For each roll that raises attributes, in order.
    attributes: VecDeque<Vec<Attribute>>,
}

/// Reads a link without opening it.
pub fn from_link(link: &str, content: &Content) -> Result<Import, Error> {
    let parameters = parameters(link).ok_or(Error::NoLink)?;
    let mut creation = Creation::default();
    let mut left_out = Vec::new();
    let mut pool = Pool {
        skills: Vec::new(),
        techniques: Vec::new(),
        attributes: VecDeque::new(),
    };
    let mut scores = [None; 6];
    let mut growth = Vec::new();
    let mut learning = Vec::new();

    for (name, text) in &parameters {
        // The site writes "null" for a technique that isn't chosen yet.
        if text.is_empty() || (name == "technique" && text == "null") {
            continue;
        }
        let understood = match name.as_str() {
            "name" => {
                creation.name = text.clone();
                Some(())
            }
            "background" => named(content.backgrounds.iter().map(|b| &b.name), text)
                .map(|name| creation.background = Some(name)),
            "class" => class(text).map(|class| creation.class = Some(class)),
            "hp" => text.parse().ok().map(|die| creation.hit_die = Some(die)),
            "equipment" => named(content.packages.iter().map(|p| &p.name), text)
                .map(|name| creation.equipment = Some(Equipment::Package { name })),
            "growth" => {
                growth.push(text);
                Some(())
            }
            "learning" => {
                learning.push(text);
                Some(())
            }
            "picked" => names::skill(content, text).map(|skill| pool.skills.push(skill)),
            "technique" => names::technique(content, text).map(|name| pool.techniques.push(name)),
            "focus1" => focus(text, content, &mut pool).map(|f| creation.foci.free = Some(f)),
            "focus2" => focus(text, content, &mut pool).map(|f| creation.foci.warrior = Some(f)),
            "focus3" => focus(text, content, &mut pool).map(|f| creation.foci.expert = Some(f)),
            _ => match attribute(name) {
                Some(attribute) => {
                    (text.parse().ok()).map(|score| scores[attribute as usize] = Some(score))
                }
                None => None,
            },
        };
        if understood.is_none() {
            left_out.push(LeftOut::new(name.clone(), text.clone()));
        }
    }

    if scores.iter().any(Option::is_some) {
        let mut sorted: Vec<u8> = scores.iter().flatten().copied().collect();
        sorted.sort_by(|one, other| other.cmp(one));
        creation.attributes = Some(match sorted == ARRAY {
            true => AttributeChoice::Array { scores },
            false => AttributeChoice::Rolled {
                scores,
                raised: None,
            },
        });
    }
    let background = (creation.background.as_ref())
        .and_then(|name| content.backgrounds.iter().find(|b| b.name == *name));
    creation.training = background.and_then(|background| {
        training(
            background,
            &growth,
            &learning,
            content,
            &mut pool,
            &mut left_out,
        )
    });
    if background.is_none() {
        let lost = (growth.iter().map(|text| ("growth", text)))
            .chain(learning.iter().map(|text| ("learning", text)));
        // In the place they have in the link.
        let lost: Vec<_> = lost.map(|(name, text)| LeftOut::new(name, *text)).collect();
        left_out.extend(lost);
    }

    fill(&mut creation, &mut pool, content);
    left_out.extend((pool.skills.into_iter()).map(|name| LeftOut::new("picked", name)));
    left_out.extend((pool.techniques.into_iter()).map(|name| LeftOut::new("technique", name)));
    Ok(Import {
        start: creation.into(),
        claims: Vec::new(),
        left_out,
    })
}

/// `None` if it's no link of that site, or has nothing in it.
fn parameters(link: &str) -> Option<Vec<(String, String)>> {
    let link = link.trim();
    if link.len() > LONGEST {
        return None;
    }
    let (place, query) = link.split_once('?')?;
    let place = place.to_lowercase();
    let host = place.split_once("://").map_or(&*place, |(_, rest)| rest);
    let host = host.split('/').next().unwrap_or(host);
    if host.strip_prefix("www.").unwrap_or(host) != "swncharactercreator.com" {
        return None;
    }
    let parameters: Vec<(String, String)> = (query.split('&'))
        .filter(|part| !part.is_empty())
        .map(|part| match part.split_once('=') {
            Some((name, value)) => (decoded(name), decoded(value)),
            // The site doesn't escape a "&" in what people type.
            None => ("part of the link".into(), decoded(part)),
        })
        .collect();
    let known =
        |(name, _): &(String, String)| KNOWN.contains(&name.as_str()) || attribute(name).is_some();
    parameters.iter().any(known).then_some(parameters)
}

/// Only what's behind a "%". A "+" stays one, as the site means it that way.
fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut all = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'%')
            .then(|| bytes.get(at + 1..at + 3))
            .flatten()
            .and_then(|code| std::str::from_utf8(code).ok())
            .and_then(|code| u8::from_str_radix(code, 16).ok());
        all.push(code.unwrap_or(bytes[at]));
        at += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&all).trim().to_owned()
}

fn named<'a>(names: impl Iterator<Item = &'a String>, text: &str) -> Option<String> {
    names::find(names, text).cloned()
}

fn attribute(text: &str) -> Option<Attribute> {
    let wanted = plain(text);
    (Attribute::ALL.into_iter()).find(|attribute| plain(&attribute.to_string()) == wanted)
}

fn class(text: &str) -> Option<ClassChoice> {
    Some(match text {
        "expert" => ClassChoice::Expert,
        "psychic" => ClassChoice::Psychic,
        "warrior" => ClassChoice::Warrior,
        "exp_psy" => ClassChoice::ExpertPsychic,
        "war_exp" => ClassChoice::ExpertWarrior,
        "war_psy" => ClassChoice::PsychicWarrior,
        _ => return None,
    })
}

/// One focus says for which skill it was taken.
fn focus(text: &str, content: &Content, pool: &mut Pool) -> Option<FocusChoice> {
    let (text, skill) = match text.rsplit_once('_') {
        Some((text, "pu")) => (text, Some("Punch")),
        Some((text, "st")) => (text, Some("Stab")),
        _ => (text, None),
    };
    let name = named(content.foci.iter().map(|focus| &focus.name), text)?;
    pool.skills.extend(skill.map(str::to_owned));
    Some(FocusChoice { name, again: false })
}

/// Two skills alone were picked, as rolls are always three. Nothing means the quick skills, which the site gives
/// from the start. It has the results, but not the numbers that were rolled.
fn training(
    background: &Background,
    growth: &[&String],
    learning: &[&String],
    content: &Content,
    pool: &mut Pool,
    left_out: &mut Vec<LeftOut>,
) -> Option<Training> {
    if growth.is_empty() && learning.is_empty() {
        return Some(Training::Quick);
    }
    let mut rolls = Vec::new();
    for text in growth {
        match grown(background, text, content, pool) {
            Some(result) => rolls.push(TableRoll {
                table: Table::Growth,
                result,
            }),
            None => left_out.push(LeftOut::new("growth", *text)),
        }
    }
    let mut learned = Vec::new();
    for text in learning {
        let picks = background.learning.iter().map(Some);
        match taught(picks, text, content, pool) {
            Some(result) => learned.push(result),
            None => left_out.push(LeftOut::new("learning", *text)),
        }
    }
    if growth.is_empty() && learning.len() < ROLLS {
        let mut learned = learned.into_iter();
        return Some(Training::Pick {
            learning: [learned.next(), learned.next()],
        });
    }
    rolls.extend(learned.into_iter().map(|result| TableRoll {
        table: Table::Learning,
        result,
    }));
    Some(Training::Roll { rolls })
}

/// The first result of a table that gives this, counted from 1. A skill chosen from several goes to the pool.
fn taught<'a>(
    table: impl Iterator<Item = Option<&'a SkillPick>>,
    text: &str,
    content: &Content,
    pool: &mut Pool,
) -> Option<u8> {
    let table: Vec<_> = table.collect();
    let at = |test: &dyn Fn(&SkillPick) -> bool| {
        let found = table.iter().position(|pick| pick.is_some_and(test))?;
        u8::try_from(found + 1).ok()
    };
    // Such as "any skill", which isn't chosen yet.
    let open = plain(text);
    let open = open.strip_suffix("skill").unwrap_or(&open);
    if let Some(result) = at(&|pick| plain(&pick.to_string()) == open) {
        return Some(result);
    }
    let skill = names::skill(content, text)?;
    let result = at(&|pick| matches!(pick, SkillPick::OneOf(names) if names.contains(&skill)))?;
    pool.skills.push(skill);
    Some(result)
}

/// Like `taught`, or "strength +1", "strength +1 dexterity +1", and "+2 physical" while it isn't chosen yet.
fn grown(background: &Background, text: &str, content: &Content, pool: &mut Pool) -> Option<u8> {
    let raised: Vec<Attribute> = text.split_whitespace().filter_map(attribute).collect();
    let raises = |growth: &Growth| match (growth, plain(text).as_str()) {
        (Growth::AnyAttribute(1), "1anystat") => true,
        (Growth::Physical(2), "2physical") => true,
        (Growth::Mental(2), "2mental") => true,
        (Growth::AnyAttribute(points), _) => raised.len() == usize::from(*points),
        (Growth::Physical(points), _) => {
            raised.len() == usize::from(*points) && raised.iter().all(|a| (*a as usize) < 3)
        }
        (Growth::Mental(points), _) => {
            raised.len() == usize::from(*points) && raised.iter().all(|a| (*a as usize) >= 3)
        }
        (Growth::Skill(_), _) => false,
    };
    if let Some(at) = background.growth.iter().position(raises) {
        pool.attributes.push_back(raised);
        return u8::try_from(at + 1).ok();
    }
    let skills = background.growth.iter().map(|growth| match growth {
        Growth::Skill(pick) => Some(pick),
        _ => None,
    });
    taught(skills, text, content, pool)
}

/// Puts what was chosen where it fits. Each choice can open another, so one after the other, and first where
/// there's the least to choose from: a combat skill can be the free skill as well, but not the reverse.
fn fill(creation: &mut Creation, pool: &mut Pool, content: &Content) {
    let choices = pool.skills.len() + pool.techniques.len() + pool.attributes.len();
    for _ in 0..choices {
        let mut open: Vec<Slot> = (review(creation, content).slots.into_iter())
            .filter(|slot| slot.chosen.len() < slot.count)
            .collect();
        open.sort_by_key(|slot| slot.options.len());
        let found = open.into_iter().find_map(|slot| {
            let from = match slot.kind {
                SlotKind::Attribute => {
                    let raised = pool.attributes.pop_front()?;
                    return Some((slot.key, raised.iter().map(ToString::to_string).collect()));
                }
                SlotKind::Skill | SlotKind::Discipline => &mut pool.skills,
                SlotKind::Technique => &mut pool.techniques,
            };
            let at = from.iter().position(|name| slot.options.contains(name))?;
            Some((slot.key, vec![from.remove(at)]))
        });
        let Some((key, chosen)) = found else { break };
        creation.picks.insert(key, chosen);
    }

    // The site lets partial psychics choose what can only be their own discipline.
    let is_partial = creation
        .class
        .is_some_and(|class| class.is_psychic() && class != ClassChoice::Psychic);
    let own = (Discipline::ALL.iter().map(ToString::to_string)).find(|own| {
        let skills = review(creation, content).sheet.skills;
        skills.iter().any(|skill| skill.name == *own)
    });
    if is_partial && let Some(own) = own {
        pool.skills.retain(|skill| *skill != own);
    }
}
