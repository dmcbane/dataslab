//! Sheets as pages of a PDF. Typst lays them out from our own template, which can read nothing but the character
//! that's given to it here. Printing goes through the PDF, as the windows of Linux, macOS and Windows each print in
//! a way of their own.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use dataslab_core::document::Document;
use dataslab_core::language::Language;
use dataslab_core::said::Said;
use dataslab_core::say;
use serde::Deserialize;
use serde_json::json;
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
    let files: [&'static [u8]; 7] = [
        include_bytes!("../fonts/NotoSans-Regular.ttf"),
        include_bytes!("../fonts/NotoSans-Bold.ttf"),
        include_bytes!("../fonts/NotoSans-Italic.ttf"),
        include_bytes!("../fonts/NotoSansJP-Regular.otf"),
        include_bytes!("../fonts/NotoSansJP-Bold.otf"),
        include_bytes!("../fonts/NotoSansSC-Regular.otf"),
        include_bytes!("../fonts/NotoSansSC-Bold.otf"),
    ];
    let fonts: Vec<Font> = (files.into_iter())
        .flat_map(|file| Font::iter(Bytes::new(file)))
        .collect();
    let book = LazyHash::new(FontBook::from_fonts(&fonts));
    (fonts, book)
});

/// Fonts in the order they're tried. Chinese and Japanese share letters that each write in their own way.
fn families(language: &str) -> [&'static str; 3] {
    match language {
        "zh" => ["Noto Sans", "Noto Sans SC", "Noto Sans JP"],
        _ => ["Noto Sans", "Noto Sans JP", "Noto Sans SC"],
    }
}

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

fn failed(errors: &[SourceDiagnostic]) -> Said {
    let all: Vec<_> = errors.iter().map(|e| e.message.to_string()).collect();
    say!(
        "The sheet couldn't be laid out: {problems}",
        problems = all.join("; ")
    )
}

const TEMPLATE: &str = include_str!("sheet.typ");

/// The template's own texts, which are all in `word("…")`.
fn labels() -> impl Iterator<Item = &'static str> {
    (TEMPLATE.split("word(\"").skip(1)).filter_map(|rest| Some(rest.split_once('"')?.0))
}

/// What the template reads. Our font has no minus sign, but a dash of the same width.
fn data_of(sheet: &Document, paper: Paper, language: &Language) -> Result<String, Said> {
    let labels: BTreeMap<&str, String> = labels()
        .map(|english| (english, language.t(english)))
        .collect();
    let (code, region) = match language.code().split_once('-') {
        // The made-up language for tests is English.
        Some(("x", _)) => ("en", None),
        Some((code, region)) => (code, Some(region)),
        None => (language.code(), None),
    };
    let data = json!({
        "paper": match paper {
            Paper::A4 => "a4",
            Paper::Letter => "us-letter",
        },
        "lang": code,
        "region": region,
        "fonts": families(code),
        "words": labels,
        "comma": language.joint(", "),
        "sheet": sheet,
    });
    Ok(data.to_string().replace('−', "–"))
}

fn lay_out(sheet: &Document, paper: Paper, language: &Language) -> Result<PagedDocument, Said> {
    let desk = Desk {
        template: Source::new(file("sheet.typ"), TEMPLATE.to_owned()),
        data: Bytes::from_string(data_of(sheet, paper, language)?),
    };
    typst::compile::<PagedDocument>(&desk)
        .output
        .map_err(|errors| failed(&errors))
}

pub fn pdf(sheet: &Document, paper: Paper, language: &Language) -> Result<Vec<u8>, Said> {
    let pages = lay_out(sheet, paper, language)?;
    typst_pdf::pdf(&pages, &Default::default()).map_err(|errors| failed(&errors))
}

/// Letters that the sheet has and none of our fonts. They come out as boxes.
pub fn missing(sheet: &Document, language: &Language) -> Result<Vec<char>, Said> {
    let text = data_of(sheet, Paper::A4, language)?;
    // JSON writes control characters as escapes, so what's left is what's shown.
    let mut odd: Vec<char> = (text.chars())
        .filter(|letter| !letter.is_control())
        .filter(|letter| {
            let has = |font: &Font| font.info().coverage.contains(u32::from(*letter));
            !FONTS.0.iter().any(has)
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
    fn read_in(sheet: &Document, paper: Paper, language: &Language) -> (usize, String) {
        let pages = lay_out(sheet, paper, language).unwrap();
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

    fn read(sheet: &Document, paper: Paper) -> (usize, String) {
        read_in(sheet, paper, &Language::default())
    }

    #[track_caller]
    fn has(text: &str, wanted: &str) {
        let plain: String = wanted.replace('−', "–").split_whitespace().collect();
        assert!(text.contains(&plain), "`{wanted}` isn't in {text}");
    }

    /// Why somebody can't play yet.
    fn problems(character: &Character) -> Vec<Said> {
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
        let sheet = document(&in_trouble(), &CONTENT, true, &Language::default());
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

    /// What's left of a text in the made-up language without what it has marks around.
    fn unmarked(text: &str) -> String {
        let mut left = String::new();
        let mut deep = 0;
        for letter in text.chars() {
            match letter {
                '⟦' => deep += 1,
                '⟧' => deep -= 1,
                _ if deep == 0 => left.push(letter),
                _ => {}
            }
        }
        assert_eq!(deep, 0);
        left
    }

    /// Only what somebody typed, and dice.
    #[test]
    fn everything_in_a_sheet_can_be_translated() {
        let language = Language::marked();
        let typed = [
            "Test Veteran",
            "See the other side of the galaxy",
            "Owes money.",
            "#set page(width: 1pt)",
            "Two lines.",
        ];
        let character = in_trouble();
        let sheet = document(&character, &CONTENT, false, &language);
        let (_, pages) = read_in(&sheet, Paper::A4, &language);
        let note = sheet.to_markdown(&language);
        let (_, note) = note.split_once("dataslab:begin").unwrap();
        let (_, note) = note.split_once("-->").unwrap();
        let (note, _) = note.split_once("<!-- dataslab:end").unwrap();
        for text in [pages.as_str(), note] {
            let mut left: String = unmarked(text).split_whitespace().collect();
            for own in typed {
                let own: String = own.split_whitespace().collect();
                left = left
                    .replace(&own, " ")
                    .replace(&own.replace('#', "\\#"), " ");
            }
            let words: Vec<_> = (left.split(|c: char| !c.is_alphabetic()))
                .filter(|word| word.len() > 2)
                .collect();
            assert_eq!(words, Vec::<&str>::new(), "{text}");
        }
    }

    /// Somebody new fits on 2 pages without the rules text, and nobody unfinished fails.
    #[test]
    fn a_small_sheet_is_short() {
        let empty = document(&Character::default(), &CONTENT, true, &Language::default());
        for paper in [Paper::A4, Paper::Letter] {
            let (pages, text) = read(&empty, paper);
            assert_eq!(pages, 1);
            has(&text, "Unnamed character");
        }
        let (pages, text) = read(
            &document(&veteran(), &CONTENT, false, &Language::default()),
            Paper::A4,
        );
        assert!(pages <= 4, "{pages} pages");
        assert!(!text.contains("KevinCrawford"));
    }

    /// For looking at them: `SHEETS=folder SHEETS_IN=de cargo test -p dataslab-desktop --lib -- --ignored`.
    #[test]
    #[ignore = "only writes files to look at"]
    fn sheets_to_look_at() {
        let folder =
            std::path::PathBuf::from(std::env::var_os("SHEETS").expect("SHEETS is a folder"));
        let code = std::env::var("SHEETS_IN").unwrap_or_else(|_| "en".to_owned());
        let language = crate::lang::language(&code).unwrap();
        let new = Character::new(made::scholar());
        let psychic = Character::new(made::of_class(ClassChoice::Psychic));
        for (name, character, texts) in [
            ("new", new, false),
            ("psychic", psychic, true),
            ("veteran", in_trouble(), true),
            ("empty", Character::default(), true),
        ] {
            let sheet = document(&character, &CONTENT, texts, &language);
            for (paper, size) in [(Paper::A4, "a4"), (Paper::Letter, "letter")] {
                let bytes = pdf(&sheet, paper, &language).unwrap();
                std::fs::write(folder.join(format!("{name}-{size}.pdf")), bytes).unwrap();
            }
            std::fs::write(
                folder.join(format!("{name}.md")),
                sheet.to_markdown(&language),
            )
            .unwrap();
        }
    }

    #[test]
    fn it_is_a_pdf() {
        let sheet = document(&veteran(), &CONTENT, false, &Language::default());
        let bytes = pdf(&sheet, Paper::A4, &Language::default()).unwrap();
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
            missing(
                &document(&character, &CONTENT, false, &Language::default()),
                &Language::default(),
            )
            .unwrap()
        };
        assert_eq!(named("Żofia Ωμέγα Юлия"), Vec::<char>::new());
        // Names can be in the letters of any language the app has, whatever the sheet is in.
        assert_eq!(named("名前 カタカナ 简体字"), Vec::<char>::new());
        assert_eq!(named("한 and 한국"), ['국', '한']);
        // All of the book has them.
        let whole = document(&veteran(), &CONTENT, true, &Language::default());
        assert_eq!(
            missing(&whole, &Language::default()).unwrap(),
            Vec::<char>::new()
        );
    }
}
