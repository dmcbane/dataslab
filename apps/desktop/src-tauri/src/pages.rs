//! Sheets as pages of a PDF. Typst lays them out from our own template, which can read nothing but the character
//! that's given to it here. Printing goes through the PDF, as the windows of Linux, macOS and Windows each print in
//! a way of their own.

use std::sync::LazyLock;

use dataslab_core::document::Document;
use serde::Deserialize;
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    A4,
    Letter,
}

static LIBRARY: LazyLock<LazyHash<Library>> = LazyLock::new(|| LazyHash::new(Library::default()));

static FONTS: LazyLock<(Vec<Font>, LazyHash<FontBook>)> = LazyLock::new(|| {
    let files: [&'static [u8]; 3] = [
        include_bytes!("../fonts/NotoSans-Regular.ttf"),
        include_bytes!("../fonts/NotoSans-Bold.ttf"),
        include_bytes!("../fonts/NotoSans-Italic.ttf"),
    ];
    let fonts: Vec<Font> = (files.into_iter())
        .flat_map(|file| Font::iter(Bytes::new(file)))
        .collect();
    let book = LazyHash::new(FontBook::from_fonts(&fonts));
    (fonts, book)
});

fn file(name: &str) -> FileId {
    let path = VirtualPath::new(name).expect("our own names are fine");
    RootedPath::new(VirtualRoot::Project, path).intern()
}

struct Desk {
    template: Source,
    data: Bytes,
}

impl World for Desk {
    fn library(&self) -> &LazyHash<Library> {
        &LIBRARY
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &FONTS.1
    }

    fn main(&self) -> FileId {
        self.template.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        match id == self.template.id() {
            true => Ok(self.template.clone()),
            false => Err(FileError::AccessDenied),
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        match id == file("data.json") {
            true => Ok(self.data.clone()),
            false => Err(FileError::AccessDenied),
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        FONTS.0.get(index).cloned()
    }

    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}

fn failed(errors: &[SourceDiagnostic]) -> String {
    let all: Vec<_> = errors.iter().map(|e| e.message.to_string()).collect();
    format!("The sheet couldn't be laid out: {}", all.join("; "))
}

/// The sheet as the template reads it. Our font has no minus sign, but a dash of the same width.
fn data_of(sheet: &Document) -> Result<String, String> {
    let text = serde_json::to_string(sheet).map_err(|e| e.to_string())?;
    Ok(text.replace('−', "–"))
}

fn lay_out(sheet: &Document, paper: Paper) -> Result<PagedDocument, String> {
    let paper = match paper {
        Paper::A4 => "a4",
        Paper::Letter => "us-letter",
    };
    let data = format!(r#"{{"paper":"{paper}","sheet":{}}}"#, data_of(sheet)?);
    let desk = Desk {
        template: Source::new(file("sheet.typ"), include_str!("sheet.typ").to_owned()),
        data: Bytes::from_string(data),
    };
    typst::compile::<PagedDocument>(&desk)
        .output
        .map_err(|errors| failed(&errors))
}

pub fn pdf(sheet: &Document, paper: Paper) -> Result<Vec<u8>, String> {
    let pages = lay_out(sheet, paper)?;
    typst_pdf::pdf(&pages, &Default::default()).map_err(|errors| failed(&errors))
}

/// Letters that the sheet has and its font doesn't. They come out as boxes.
pub fn missing(sheet: &Document) -> Result<Vec<char>, String> {
    let text = data_of(sheet)?;
    // JSON writes control characters as escapes, so what's left is what's shown.
    let mut odd: Vec<char> = (text.chars())
        .filter(|letter| !letter.is_control())
        .filter(|letter| {
            let has = |font: &Font| font.info().coverage.contains(u32::from(*letter));
            !FONTS.0.first().is_some_and(has)
        })
        .collect();
    odd.sort_unstable();
    odd.dedup();
    Ok(odd)
}

#[cfg(test)]
#[path = "../../../../crates/content/tests/made/mod.rs"]
mod made;

#[cfg(test)]
mod tests {
    use dataslab_content::built_in;
    use dataslab_core::advance::{Character, Points};
    use dataslab_core::content::Content;
    use dataslab_core::creation::ClassChoice;
    use dataslab_core::document::document;
    use dataslab_core::play::{Action, Mode, Place, Played, Until, act, playing};
    use dataslab_core::snapshot::{Belonging, KnownFocus, Snapshot};
    use typst::layout::{Frame, FrameItem};

    use super::*;

    static CONTENT: LazyLock<Content> = LazyLock::new(|| built_in().unwrap());

    fn words(frame: &Frame, out: &mut String) {
        for (_, item) in frame.items() {
            match item {
                FrameItem::Group(group) => words(&group.frame, out),
                FrameItem::Text(text) => {
                    out.push_str(&text.text);
                    out.push(' ');
                }
                _ => {}
            }
        }
    }

    /// How many pages there are, and their text without spaces, as lines can end anywhere.
    fn read(sheet: &Document, paper: Paper) -> (usize, String) {
        let pages = lay_out(sheet, paper).unwrap();
        let count = pages.pages().len();
        let tight = |text: &str| text.split_whitespace().collect::<String>();
        let mut all = String::new();
        for (at, page) in pages.pages().iter().enumerate() {
            let mut out = String::new();
            words(&page.frame, &mut out);
            let out = tight(&out);
            // A paragraph can go on over the next page, and the footer would be in the middle of it.
            let footer = tight(&format!("{}{}/{count}", sheet.name, at + 1));
            all += (out.strip_suffix(&footer)).unwrap_or_else(|| panic!("no footer: {out}"));
        }
        (count, all)
    }

    #[track_caller]
    fn has(text: &str, wanted: &str) {
        let plain: String = wanted.replace('−', "–").split_whitespace().collect();
        assert!(text.contains(&plain), "`{wanted}` isn't in {text}");
    }

    /// Why somebody can't play yet.
    fn problems(character: &Character) -> Vec<String> {
        act(character, &Action::EndScene, &CONTENT)
            .err()
            .into_iter()
            .collect()
    }

    /// What the veteran looks like in the middle of a session.
    fn in_trouble() -> Character {
        let mut made = veteran();
        let rifle = |made: &Character| {
            let things = playing(made, &CONTENT)
                .unwrap_or_else(|| panic!("{:?}", problems(made)))
                .things;
            things
                .iter()
                .find(|thing| thing.name == "Revolver")
                .unwrap()
                .id
        };
        let id = rifle(&made);
        for action in [
            Action::Hurt {
                points: 17,
                lethal: true,
            },
            Action::Extra { points: 5 },
            Action::Strain {
                points: 2,
                permanent: true,
                what: "An implant".into(),
            },
            Action::Strain {
                points: 3,
                permanent: false,
                what: "Healing".into(),
            },
            Action::Commit {
                what: "Telepathic Contact with the harbor master".into(),
                until: Until::InUse,
            },
            Action::Commit {
                what: "Telekinetic Manipulation".into(),
                until: Until::Day,
            },
            Action::Move {
                id,
                count: 1,
                place: Place::Readied,
            },
            Action::Fire {
                id,
                mode: Mode::Single,
            },
        ] {
            let outcome = act(&made, &action, &CONTENT).unwrap();
            made.play.push(Played::Deed(outcome.deed));
        }
        made
    }

    /// Somebody of level 10 with every technique of two disciplines and a lot of gear.
    fn veteran() -> Character {
        let of = |name: &str| {
            (CONTENT.techniques.iter())
                .filter(|t| t.discipline.to_string() == name)
                .map(|t| t.name.clone())
                .collect::<Vec<_>>()
        };
        Character::new(Snapshot {
            name: "Test Veteran".into(),
            goal: "See the other side of the galaxy".into(),
            notes: "Owes money.\n#set page(width: 1pt)\n\nTwo lines.".into(),
            class: Some(ClassChoice::Psychic),
            level: 10,
            scores: [10, 12, 14, 13, 18, 9].map(Some),
            boosts: Some(2),
            unspent: Some(Points::default()),
            background: Some("Criminal".into()),
            skills: (CONTENT.skills.iter().map(|skill| (skill.name.clone(), 1)))
                .chain([("Telepathy".to_owned(), 4), ("Telekinesis".to_owned(), 4)])
                .collect(),
            foci: [
                "Alert",
                "Psychic Training",
                "Healer",
                "Die Hard",
                "Connected",
            ]
            .map(|name| KnownFocus {
                name: name.into(),
                level: 1,
                // Only this one asks.
                skill: (name == "Psychic Training").then(|| "Telepathy".into()),
            })
            .into(),
            techniques: [of("Telepathy"), of("Telekinesis")].concat(),
            hit_points: Some(40),
            items: (CONTENT.gear.iter().map(|gear| &gear.name))
                .chain(CONTENT.armor.iter().map(|armor| &armor.name))
                .chain(CONTENT.weapons.iter().take(8).map(|weapon| &weapon.name))
                .map(|name| Belonging {
                    name: name.clone(),
                    called: None,
                    count: 1,
                    place: None,
                })
                .collect(),
            credits: Some(123_456),
        })
    }

    #[test]
    fn everything_is_on_the_pages() {
        let sheet = document(&in_trouble(), &CONTENT, true);
        for paper in [Paper::A4, Paper::Letter] {
            let (pages, text) = read(&sheet, paper);
            assert!((4..=12).contains(&pages), "{pages} pages");
            has(&text, &sheet.name);
            has(&text, "See the other side");
            has(&text, "#set page(width: 1pt)");
            let attacks = sheet.attacks.iter().map(|attack| &attack.name);
            let gear = (sheet.gear.iter().flat_map(|pile| &pile.things)).map(|thing| &thing.name);
            let entries = (sheet.foci.iter().chain(&sheet.techniques)).map(|entry| &entry.title);
            for name in attacks.chain(gear).chain(entries).chain(&sheet.skills) {
                has(&text, name);
            }
            for entry in sheet.foci.iter().chain(&sheet.techniques) {
                assert!(!entry.text.is_empty(), "{}", entry.title);
                entry
                    .text
                    .iter()
                    .flatten()
                    .for_each(|piece| has(&text, &piece.text));
            }
            has(&text, "Kevin Crawford");
            for ability in &sheet.abilities {
                has(&text, ability);
            }
            assert_eq!(sheet.armor.len(), CONTENT.armor.len());
            for armor in &sheet.armor {
                has(&text, &armor.name);
                has(&text, &armor.protection);
            }
            for note in sheet
                .trackers
                .iter()
                .filter_map(|tracker| tracker.note.as_ref())
            {
                has(&text, note);
            }
            has(&text, "Printed at 23, 5 on top");
            for thing in sheet.gear.iter().flat_map(|pile| &pile.things) {
                let items = thing.items.map_or(String::new(), |items| items.to_string());
                has(
                    &text,
                    &format!("{}{}{items}", thing.name, thing.about.join(", ")),
                );
            }
            has(&text, "5 of 6 loaded");
            assert!(
                sheet
                    .gear
                    .iter()
                    .flat_map(|pile| &pile.things)
                    .any(|thing| thing.items.is_some())
            );
        }
    }

    /// Somebody new fits on 2 pages without the rules text, and nobody unfinished fails.
    #[test]
    fn a_small_sheet_is_short() {
        let empty = document(&Character::default(), &CONTENT, true);
        for paper in [Paper::A4, Paper::Letter] {
            let (pages, text) = read(&empty, paper);
            assert_eq!(pages, 1);
            has(&text, "Unnamed character");
        }
        let (pages, text) = read(&document(&veteran(), &CONTENT, false), Paper::A4);
        assert!(pages <= 4, "{pages} pages");
        assert!(!text.contains("KevinCrawford"));
    }

    /// For looking at them: `SHEETS=folder cargo test -p dataslab-desktop --lib -- --ignored`.
    #[test]
    #[ignore = "only writes files to look at"]
    fn sheets_to_look_at() {
        let folder =
            std::path::PathBuf::from(std::env::var_os("SHEETS").expect("SHEETS is a folder"));
        let new = Character::new(made::scholar());
        let psychic = Character::new(made::of_class(ClassChoice::Psychic));
        for (name, character, texts) in [
            ("new", new, false),
            ("psychic", psychic, true),
            ("veteran", in_trouble(), true),
            ("empty", Character::default(), true),
        ] {
            let sheet = document(&character, &CONTENT, texts);
            for (paper, size) in [(Paper::A4, "a4"), (Paper::Letter, "letter")] {
                let bytes = pdf(&sheet, paper).unwrap();
                std::fs::write(folder.join(format!("{name}-{size}.pdf")), bytes).unwrap();
            }
            std::fs::write(folder.join(format!("{name}.md")), sheet.to_markdown()).unwrap();
        }
    }

    #[test]
    fn it_is_a_pdf() {
        let sheet = document(&veteran(), &CONTENT, false);
        let bytes = pdf(&sheet, Paper::A4).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        let read = lopdf::Document::load_mem(&bytes).unwrap();
        assert!(!read.get_pages().is_empty());
    }

    #[test]
    fn letters_without_a_font_are_told() {
        let named = |name: &str| {
            let character = Character::new(Snapshot {
                name: name.into(),
                ..Snapshot::default()
            });
            missing(&document(&character, &CONTENT, false)).unwrap()
        };
        assert_eq!(named("Żofia Ωμέγα Юлия"), Vec::<char>::new());
        assert_eq!(named("名 and 名前"), ['前', '名']);
        // All of the book has them.
        let whole = document(&veteran(), &CONTENT, true);
        assert_eq!(missing(&whole).unwrap(), Vec::<char>::new());
    }
}
