//! What's needed to say something in the player's language. The app makes one and hands it to what writes sheets.
//! The rules never ask for it.

use std::collections::HashMap;

use serde::Deserialize;

use crate::said::{Arg, Said, filled};

/// The marks that the made-up language for tests puts around every text it's given.
const MARKS: [char; 2] = ['⟦', '⟧'];

/// The translation of a text, or one for each form a number asks for.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Translation {
    Text(String),
    Forms(HashMap<String, String>),
}

pub type Words = HashMap<String, Translation>;

/// The default is English.
#[derive(Debug, Clone, Default)]
pub struct Language {
    /// Such as "pt-BR". Empty for English.
    code: String,
    words: Words,
    marked: bool,
}

impl Language {
    pub fn new(code: &str, words: Words) -> Self {
        Self {
            code: code.to_owned(),
            words,
            marked: false,
        }
    }

    /// The made-up one for tests, which shows what can be translated.
    pub fn marked() -> Self {
        Self {
            marked: true,
            ..Self::default()
        }
    }

    pub fn code(&self) -> &str {
        match self.code.as_str() {
            "" => "en",
            code => code,
        }
    }

    fn shown(&self, text: String) -> String {
        match self.marked && !text.is_empty() {
            true => format!("{}{text}{}", MARKS[0], MARKS[1]),
            false => text,
        }
    }

    fn found<'a>(&'a self, english: &'a str) -> &'a str {
        match self.words.get(english) {
            Some(Translation::Text(text)) => text,
            _ => english,
        }
    }

    /// A text that was listed with [`k`](crate::said::k), or is written right here.
    pub fn t(&self, english: &str) -> String {
        self.shown(self.found(english).to_owned())
    }

    /// The name of something in the book. They're in English only so far.
    pub fn name(&self, english: &str) -> String {
        self.shown(english.to_owned())
    }

    /// What goes between the parts of a list.
    pub fn joint(&self, english: &str) -> String {
        self.found(english).to_owned()
    }

    /// Which form of a word goes with a number.
    fn form(&self, number: i64) -> &'static str {
        match (self.code.split('-').next(), number) {
            (Some("ja" | "zh"), _) => "other",
            (Some("fr" | "pt"), 0 | 1) => "one",
            (_, 1) => "one",
            _ => "other",
        }
    }

    fn arg(&self, arg: &Arg) -> String {
        match arg {
            Arg::Whole(number) => number.to_string(),
            Arg::Text(text) => text.clone(),
            Arg::Name { name } => self.name(name),
            Arg::Word { word } => self.t(word),
            Arg::Said(said) => self.said(said),
            Arg::List { list, with } => {
                let parts: Vec<String> = list.iter().map(|arg| self.arg(arg)).collect();
                with.join(&parts, |joint| self.joint(joint))
            }
        }
    }

    pub fn said(&self, said: &Said) -> String {
        // What's only there in English, and a part by itself, have nothing of their own to translate.
        match said.template() {
            "" => return said.to_string(),
            "{it}" => return self.arg(&said.args()["it"]),
            _ => {}
        }
        let template = match (said.one(), said.args().get("n")) {
            ("", _) => self.found(said.template()),
            (one, number) => {
                let number = match number {
                    Some(Arg::Whole(number)) => *number,
                    _ => 0,
                };
                let found = self.words.get(&format!("{one} | {}", said.template()));
                let forms = match found {
                    Some(Translation::Forms(forms)) => {
                        forms.get(self.form(number)).or_else(|| forms.get("other"))
                    }
                    _ => None,
                };
                let english = if number == 1 { one } else { said.template() };
                forms.map_or(english, String::as_str)
            }
        };
        let value = |place: &str| said.args().get(place).map(|arg| self.arg(arg));
        self.shown(filled(template, value).unwrap_or_else(|| said.to_string()))
    }
}
