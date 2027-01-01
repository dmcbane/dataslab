use crate::{
    Attribute, Attributes, Bonus, Class, Discipline, Error, Level, Mix, SkillLevel, Source, Total,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Save {
    Physical,
    Evasion,
    Mental,
}

/// What a d20 has to reach. Lower is better.
pub fn save(save: Save, attributes: &Attributes, level: Level) -> Total {
    let (first, second) = match save {
        Save::Physical => (Attribute::Strength, Attribute::Constitution),
        Save::Evasion => (Attribute::Dexterity, Attribute::Intelligence),
        Save::Mental => (Attribute::Wisdom, Attribute::Charisma),
    };
    let (attribute, modifier) = attributes.better(first, second);
    Total::default()
        .with(Source::Base, 15)
        .with(Source::Attribute(attribute), -modifier)
        .with(Source::Level, 1 - i32::from(level.get()))
}

/// The base attack bonus, before skill and attribute.
pub fn attack_bonus(class: Class, level: Level) -> Total {
    let level = i32::from(level.get());
    let from_level = match class {
        Class::Warrior => level,
        _ => level / 2,
    };
    let from_class = match (class.is_partial_warrior(), level) {
        (false, _) => 0,
        (true, ..5) => 1,
        (true, 5..) => 2,
    };
    Total::default()
        .with(Source::Level, from_level)
        .with(Source::Class, from_class)
}

/// `None` for classes without psychic powers. Foci that give such characters a fixed Effort aren't built yet,
/// see `docs/rulings.md`. `bonuses` are those of foci and the like.
pub fn maximum_effort(
    class: Class,
    attributes: &Attributes,
    skills: &[(Discipline, SkillLevel)],
    bonuses: &[Bonus],
) -> Result<Option<Total>, Error> {
    let only = match class {
        Class::Psychic => None,
        Class::Adventurer(Mix::ExpertPsychic(own) | Mix::PsychicWarrior(own)) => Some(own),
        Class::Expert | Class::Warrior | Class::Adventurer(Mix::ExpertWarrior) => return Ok(None),
    };
    let usable = || {
        skills
            .iter()
            .filter(|(discipline, _)| only.is_none_or(|own| own == *discipline))
    };
    let (discipline, skill) = usable()
        .max_by_key(|(_, skill)| *skill)
        .ok_or(Error::NoPsychicSkill)?;
    let metapsionics = usable()
        .filter(|(discipline, _)| *discipline == Discipline::Metapsionics)
        .map(|(_, skill)| match skill.get() {
            0 => 0,
            1..=2 => 1,
            3.. => 2,
        })
        .max()
        .unwrap_or(0);
    let (attribute, modifier) = attributes.better(Attribute::Constitution, Attribute::Wisdom);
    let mut total = Total::default()
        .with(Source::Base, 1)
        .with(Source::Discipline(*discipline), i32::from(skill.get()))
        .with(Source::Attribute(attribute), modifier)
        .with(
            Source::CoreTechnique(Discipline::Metapsionics),
            metapsionics,
        );
    for bonus in bonuses {
        total = total.with(Source::Named(bonus.name.clone()), bonus.value);
    }
    Ok(Some(total.at_least(1)))
}
