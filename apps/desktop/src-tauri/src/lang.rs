//! The languages of the app, for what's made in Rust: character sheets. The texts are those of the screens.

use dataslab_core::language::{Language, Words};

include!(concat!(env!("OUT_DIR"), "/words.rs"));

/// The made-up language that shows which texts can be translated.
const MARKED: &str = "x-marked";

/// The language with this code. It's an error if there's none, as the screens offer only those there are.
pub fn language(code: &str) -> Result<Language, String> {
    match code {
        "en" => return Ok(Language::default()),
        MARKED => return Ok(Language::marked()),
        _ => {}
    }
    let (_, words) = (WORDS.iter().find(|(language, _)| *language == code))
        .ok_or_else(|| format!("There's no language {code}"))?;
    let words: Words = serde_json::from_str(words).map_err(|e| format!("{code}: {e}"))?;
    Ok(Language::new(code, words))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_can_be_used() {
        for (code, _) in WORDS {
            assert_eq!(language(code).unwrap().code(), *code);
        }
        assert_eq!(language("en").unwrap().code(), "en");
        assert!(language("not a language").is_err());
    }
}
