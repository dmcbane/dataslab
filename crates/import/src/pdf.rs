//! Gets fields or text out of a PDF. The file can be broken, or made to do harm.

use dataslab_core::said::Said;
use dataslab_core::say;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

use lopdf::{Dictionary, Document, LoadOptions, Object, ObjectId, decode_text_string};

use crate::Error;

/// Nothing bigger is read. Sheets are far below it, and below the limits that follow.
pub const MOST_BYTES: usize = 16 << 20;
const MOST_UNPACKED: usize = 16 << 20;
/// Names and values of fields, or the text of all pages.
const MOST_TEXT: usize = 1 << 20;
const MOST_PAGES: usize = 40;
/// Counts each time one is looked at, as a file can use the same ones again and again.
const MOST_FIELDS: usize = 5000;
const DEEPEST: usize = 16;

pub enum Found {
    /// The values of a form by the names of its fields. Empty ones are there as well.
    Fields(BTreeMap<String, String>),
    Lines(Vec<String>),
}

pub fn read(bytes: &[u8]) -> Result<Found, Error> {
    if bytes.len() > MOST_BYTES {
        return Err(Error::TooBig);
    }
    // A broken file can hit a mistake in the library. It only sees these bytes, so nothing is left half done.
    catch_unwind(AssertUnwindSafe(|| unpack(bytes)))
        .unwrap_or_else(|_| Err(Error::NoPdf(say!("it's broken"))))
}

fn unpack(bytes: &[u8]) -> Result<Found, Error> {
    let broken = |error: lopdf::Error| Error::NoPdf(Said::untranslated(error.to_string()));
    let options = LoadOptions {
        max_decompressed_size: Some(MOST_UNPACKED),
        ..LoadOptions::default()
    };
    let document = Document::load_mem_with_options(bytes, options).map_err(broken)?;
    if document.is_encrypted() {
        return Err(Error::Protected);
    }
    let fields = Fields::of(&document)?;
    if !fields.is_empty() {
        return Ok(Found::Fields(fields));
    }
    let pages: Vec<u32> = document.get_pages().into_keys().collect();
    match pages.len() {
        0 => return Err(Error::NoPdf(say!("it has no pages"))),
        1..=MOST_PAGES => {}
        _ => return Err(Error::TooBig),
    }
    let mut left = MOST_TEXT;
    let mut lines = Vec::new();
    for page in pages {
        let text = document
            .extract_text_with_limit(&[page], MOST_UNPACKED)
            .map_err(broken)?;
        left = left.checked_sub(text.len()).ok_or(Error::TooBig)?;
        lines.extend(joined(&text));
    }
    Ok(Found::Lines(lines))
}

/// Every word is on a line of its own here, and those that don't end theirs have a space more. Words are broken
/// after slashes and hyphens as well.
fn joined(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for piece in text.lines() {
        let piece = piece.strip_suffix(' ').unwrap_or(piece);
        line.push_str(piece);
        let mut end = piece.chars().rev();
        let goes_on = match end.next() {
            Some(' ' | '/') | None => true,
            Some('-') => end.next().is_some_and(char::is_alphanumeric),
            Some(_) => false,
        };
        if !goes_on {
            lines.push(one_line(&line));
            line.clear();
        }
    }
    lines.push(one_line(&line));
    lines.retain(|line| !line.is_empty());
    lines
}

pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

struct Fields<'a> {
    document: &'a Document,
    found: BTreeMap<String, String>,
    /// Those on the way here, so that it doesn't go in circles.
    seen: BTreeSet<ObjectId>,
    fields_left: usize,
    text_left: usize,
}

impl<'a> Fields<'a> {
    fn of(document: &'a Document) -> Result<BTreeMap<String, String>, Error> {
        let mut fields = Self {
            document,
            found: BTreeMap::new(),
            seen: BTreeSet::new(),
            fields_left: MOST_FIELDS,
            text_left: MOST_TEXT,
        };
        let form = (document.catalog().ok())
            .and_then(|catalog| fields.get(catalog, b"AcroForm"))
            .and_then(|form| form.as_dict().ok());
        for field in form.map_or(&[][..], |form| fields.list(form, b"Fields")) {
            fields.add(field, "", "", 0)?;
        }
        Ok(fields.found)
    }

    fn get(&self, from: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
        let object = from.get(key).ok()?;
        Some(self.document.dereference(object).ok()?.1)
    }

    fn list(&self, from: &'a Dictionary, key: &[u8]) -> &'a [Object] {
        let list = self.get(from, key).and_then(|list| list.as_array().ok());
        list.map_or(&[], Vec::as_slice)
    }

    fn text(&self, from: &'a Dictionary, key: &[u8]) -> Option<String> {
        decode_text_string(self.get(from, key)?).ok()
    }

    /// Kids continue the name of their field, and have its value unless they have their own.
    fn add(
        &mut self,
        field: &'a Object,
        outer: &str,
        value: &str,
        depth: usize,
    ) -> Result<(), Error> {
        if depth > DEEPEST {
            return Err(Error::TooBig);
        }
        self.fields_left = self.fields_left.checked_sub(1).ok_or(Error::TooBig)?;
        if let Ok(id) = field.as_reference()
            && !self.seen.insert(id)
        {
            return Ok(());
        }
        let Ok((_, Object::Dictionary(field))) = self.document.dereference(field) else {
            return Ok(());
        };
        let own = self.text(field, b"T").map(|name| one_line(&name));
        let name = match (&own, outer) {
            (None, outer) => outer.to_owned(),
            (Some(own), "") => own.clone(),
            (Some(own), outer) => format!("{outer}.{own}"),
        };
        let value = self.text(field, b"V").unwrap_or_else(|| value.to_owned());
        // Each of them is copied for every kid.
        let size = name.len() + value.len();
        self.text_left = self.text_left.checked_sub(size).ok_or(Error::TooBig)?;
        for kid in self.list(field, b"Kids") {
            self.add(kid, &name, &value, depth + 1)?;
        }
        if own.is_some() && !name.is_empty() {
            let value = value.replace("\r\n", "\n").replace('\r', "\n");
            self.found.entry(name).or_insert(value.trim().to_owned());
        }
        Ok(())
    }
}
