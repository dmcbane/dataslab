//! What the rules say to the player, so that it can be said in every language: an English sentence with places for
//! its parts, and the parts. It can be used like the finished English text. The other languages are in
//! `apps/desktop/src/lang/`, see `docs/translations.md`.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Deref;

use serde::{Deserialize, Serialize};

use crate::{Attribute, Discipline};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(from = "Written")]
pub struct Said {
    english: String,
    /// "Needs {what}". Without it, only the English text is there.
    #[serde(skip_serializing_if = "String::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<String>"))]
    template: String,
    /// The template for one, if `n` is counted.
    #[serde(skip_serializing_if = "String::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<String>"))]
    one: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<BTreeMap<String, Arg>>"))]
    args: BTreeMap<String, Arg>,
}

/// As it's stored. Campaigns from before there were languages have the English text alone.
#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    English(String),
    Whole {
        english: String,
        #[serde(default)]
        template: String,
        #[serde(default)]
        one: String,
        #[serde(default)]
        args: BTreeMap<String, Arg>,
    },
}

impl From<Written> for Said {
    fn from(written: Written) -> Self {
        match written {
            Written::English(english) => Self::untranslated(english),
            Written::Whole {
                english,
                template,
                one,
                args,
            } => Self {
                english,
                template,
                one,
                args,
            },
        }
    }
}

/// A part of a sentence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(untagged)]
pub enum Arg {
    Whole(#[cfg_attr(feature = "ts", ts(type = "number"))] i64),
    /// As it is in every language, such as what a player wrote.
    Text(String),
    /// Something of the book, by its English name. Those aren't translated yet.
    Name {
        name: String,
    },
    /// One of our own words, listed with [`k`].
    Word {
        word: String,
    },
    List {
        list: Vec<Arg>,
        with: Joint,
    },
    Said(Said),
}

/// What stands between the parts of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Joint {
    Comma,
    /// Commas, and this before the last one.
    And,
    Or,
    /// Each part is a sentence.
    Sentences,
}

impl Joint {
    /// What's between the parts, and what's before the last one.
    pub fn english(self) -> [&'static str; 2] {
        let comma = k(", ");
        match self {
            Self::Comma => [comma, comma],
            Self::And => [comma, k(" and ")],
            Self::Or => [k(" or "), k(" or ")],
            Self::Sentences => [k(". "), k(". ")],
        }
    }

    /// Puts parts together that are in some language already.
    pub(crate) fn join(self, parts: &[String], translate: impl Fn(&str) -> String) -> String {
        let [between, last] = self.english().map(translate);
        let mut text = String::new();
        for (at, part) in parts.iter().enumerate() {
            if at > 0 {
                text += if at + 1 == parts.len() {
                    &last
                } else {
                    &between
                };
            }
            text += part;
        }
        text
    }
}

/// Puts an English word on the list of those to translate. It's translated where it's shown.
pub const fn k(english: &'static str) -> &'static str {
    english
}

/// A word of our own that was listed with [`k`].
pub fn word(english: &'static str) -> Arg {
    Arg::Word {
        word: english.to_owned(),
    }
}

/// The name of something in the book, such as a skill.
pub fn book(name: impl ToString) -> Arg {
    Arg::Name {
        name: name.to_string(),
    }
}

pub fn list<A: IntoArg>(parts: impl IntoIterator<Item = A>, with: Joint) -> Arg {
    Arg::List {
        list: parts.into_iter().map(IntoArg::into_arg).collect(),
        with,
    }
}

/// What can be a part of a sentence as it is.
pub trait IntoArg {
    fn into_arg(self) -> Arg;
}

macro_rules! whole {
    ($($number:ty),*) => {$(
        impl IntoArg for $number {
            fn into_arg(self) -> Arg {
                Arg::Whole(self as i64)
            }
        }
    )*};
}
whole!(u8, u16, i32, u32, i64, usize);

impl IntoArg for &str {
    fn into_arg(self) -> Arg {
        Arg::Text(self.to_owned())
    }
}

impl IntoArg for String {
    fn into_arg(self) -> Arg {
        Arg::Text(self)
    }
}

impl IntoArg for Said {
    fn into_arg(self) -> Arg {
        Arg::Said(self)
    }
}

impl IntoArg for Arg {
    fn into_arg(self) -> Arg {
        self
    }
}

impl IntoArg for Attribute {
    fn into_arg(self) -> Arg {
        word(self.name())
    }
}

impl IntoArg for Discipline {
    fn into_arg(self) -> Arg {
        book(self.to_string())
    }
}

impl<T: IntoArg + Clone> IntoArg for &T {
    fn into_arg(self) -> Arg {
        self.clone().into_arg()
    }
}

impl From<Said> for Arg {
    fn from(said: Said) -> Self {
        Self::Said(said)
    }
}

impl fmt::Display for Arg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Whole(number) => number.fmt(f),
            Self::Text(text) | Self::Name { name: text } | Self::Word { word: text } => {
                f.write_str(text)
            }
            Self::Said(said) => f.write_str(said),
            Self::List { list, with } => {
                let parts: Vec<String> = list.iter().map(Self::to_string).collect();
                f.write_str(&with.join(&parts, str::to_owned))
            }
        }
    }
}

/// The template with something for each `{place}`. What's put in is never read again. `None` if a place has nothing.
pub(crate) fn filled(template: &str, value: impl Fn(&str) -> Option<String>) -> Option<String> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        let (place, after) = after.split_once('}')?;
        out.push_str(before);
        out.push_str(&value(place)?);
        rest = after;
    }
    out.push_str(rest);
    Some(out)
}

impl Said {
    /// Use [`say!`], which the list of texts to translate is made from.
    pub fn new<const N: usize>(template: &'static str, args: [(&str, Arg); N]) -> Self {
        Self::counted("", template, args)
    }

    /// Use [`say_n!`]. `n` says how many there are.
    pub fn counted<const N: usize>(
        one: &'static str,
        template: &'static str,
        args: [(&str, Arg); N],
    ) -> Self {
        let args: BTreeMap<_, _> = args.map(|(key, arg)| (key.to_owned(), arg)).into();
        let single = !one.is_empty() && args.get("n") == Some(&Arg::Whole(1));
        let used = if single { one } else { template };
        let english = filled(used, |place| args.get(place).map(Arg::to_string));
        debug_assert!(english.is_some(), "\"{used}\" has a place without a part");
        Self {
            english: english.unwrap_or_else(|| used.to_owned()),
            template: template.to_owned(),
            one: one.to_owned(),
            args,
        }
    }

    /// A text that's only there in English, such as what a library says.
    pub fn untranslated(english: impl Into<String>) -> Self {
        Self {
            english: english.into(),
            ..Self::default()
        }
    }

    /// A part by itself, such as a name or a list.
    pub fn of(part: impl IntoArg) -> Self {
        match part.into_arg() {
            Arg::Said(said) => said,
            part => Self {
                english: part.to_string(),
                template: "{it}".to_owned(),
                one: String::new(),
                args: [("it".to_owned(), part)].into(),
            },
        }
    }

    pub fn template(&self) -> &str {
        &self.template
    }

    pub fn one(&self) -> &str {
        &self.one
    }

    pub fn args(&self) -> &BTreeMap<String, Arg> {
        &self.args
    }
}

/// The finished English sentence.
impl Deref for Said {
    type Target = str;

    fn deref(&self) -> &str {
        &self.english
    }
}

impl fmt::Display for Said {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self)
    }
}

impl PartialEq for Said {
    fn eq(&self, other: &Self) -> bool {
        self.english == other.english
    }
}

impl Eq for Said {}

impl PartialEq<str> for Said {
    fn eq(&self, other: &str) -> bool {
        self.english == other
    }
}

impl PartialEq<&str> for Said {
    fn eq(&self, other: &&str) -> bool {
        self.english == *other
    }
}

impl PartialEq<String> for Said {
    fn eq(&self, other: &String) -> bool {
        self.english == *other
    }
}

/// A sentence and its parts: `say!("{skill} is at level {most} already", skill = book(name), most)`.
#[macro_export]
macro_rules! say {
    ($template:literal $(, $key:ident $(= $value:expr)?)* $(,)?) => {
        $crate::said::Said::new(
            $template,
            [$((stringify!($key), $crate::part!($key $(= $value)?))),*],
        )
    };
}

/// The same with a number `n` that decides between two sentences:
/// `say_n!(left, "{n} point left", "{n} points left")`.
#[macro_export]
macro_rules! say_n {
    ($n:expr, $one:literal, $many:literal $(, $key:ident $(= $value:expr)?)* $(,)?) => {
        $crate::said::Said::counted(
            $one,
            $many,
            [("n", $crate::part!(n = $n)) $(, (stringify!($key), $crate::part!($key $(= $value)?)))*],
        )
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! part {
    ($key:ident = $value:expr) => {
        $crate::said::IntoArg::into_arg($value)
    };
    ($key:ident) => {
        $crate::said::IntoArg::into_arg(&$key)
    };
}
