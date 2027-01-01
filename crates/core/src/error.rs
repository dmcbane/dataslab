use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Error {
    #[error("an attribute is between 3 and 18, not {0}")]
    Score(u8),
    #[error("the first level is 1")]
    Level,
    #[error("a skill level is between 0 and 4, not {0}")]
    SkillLevel(u8),
    #[error("a hit die shows 1 to 6, not {0}")]
    HitDie(u8),
    #[error("there are no hit dice")]
    NoHitDice,
    #[error("level {level} needs {level} hit dice, not {dice}")]
    HitDiceCount { level: usize, dice: usize },
    #[error("a psychic needs a skill in one of their disciplines")]
    NoPsychicSkill,
}
