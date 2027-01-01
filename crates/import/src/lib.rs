//! Reads characters made elsewhere: the PDFs of swncharactercreator.com and SWN Freebooter, the official form
//! filled in by hand, and the share links of swncharactercreator.com.
//!
//! Bytes or text come in, and an [`Import`] goes out. Nothing is fetched, and no file is opened. Files come from
//! anywhere, so they aren't trusted.
//!
//! What a sheet says isn't believed just like that: numbers that follow from others become [`Claim`]s, and
//! [`compare`] lists those that differ from what the rules give. And nothing is dropped in silence: what has no
//! place in Dataslab is in the notes of the character or in [`Import::left_out`].

mod compare;
mod form;
mod freebooter;
mod link;
mod names;
mod pdf;

use dataslab_core::advance::Start;
use dataslab_core::content::Content;
use dataslab_core::snapshot::Snapshot;
use serde::{Deserialize, Serialize};

pub use compare::{Claim, Difference, Stat, compare};
pub use link::from_link;
pub use pdf::MOST_BYTES;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("The file is too big for a character sheet")]
    TooBig,
    #[error("This PDF is protected with a password")]
    Protected,
    #[error("This isn't a PDF that can be read: {0}")]
    NoPdf(String),
    #[error("This form isn't filled in")]
    Empty,
    #[error(
        "This isn't a character sheet that Dataslab knows. It reads the PDFs of swncharactercreator.com and SWN \
         Freebooter, and the official form. Scans and pictures can't be read"
    )]
    NoSheet,
    #[error("This isn't a share link of swncharactercreator.com")]
    NoLink,
}

/// A character as it was read. Nothing is kept of it yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Import {
    pub start: Start,
    pub claims: Vec<Claim>,
    /// What wasn't understood, or has no place here.
    pub left_out: Vec<LeftOut>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LeftOut {
    /// Where it was.
    pub label: String,
    pub text: String,
}

impl LeftOut {
    fn new(label: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            text: text.into(),
        }
    }
}

/// Reads a sheet. It's recognized by what's in it, as the files don't say where they're from.
pub fn from_pdf(bytes: &[u8], content: &Content) -> Result<Import, Error> {
    let (fields, lines) = match pdf::read(bytes)? {
        pdf::Found::Fields(fields) => (fields, Vec::new()),
        pdf::Found::Lines(lines) => (Default::default(), lines),
    };
    match form::is_one(&fields) {
        true => form::read(fields, content),
        false => freebooter::read(&lines, content).ok_or(Error::NoSheet),
    }
}

/// What's read of a PDF, piece by piece.
#[derive(Default)]
struct Reading {
    snapshot: Snapshot,
    claims: Vec<Claim>,
    left_out: Vec<LeftOut>,
}

impl Reading {
    fn note(&mut self, text: &str) {
        let notes = &mut self.snapshot.notes;
        if !notes.is_empty() {
            notes.push('\n');
        }
        notes.push_str(text);
    }

    fn claim(&mut self, stat: Stat, value: i32) {
        self.claims.push(Claim { stat, value });
    }

    fn done(self) -> Import {
        Import {
            start: self.snapshot.into(),
            claims: self.claims,
            left_out: self.left_out,
        }
    }
}
