//! The app's commands. They're thin: rules are in `dataslab-core`, files in `dataslab-data`.

#[cfg(target_os = "linux")]
mod appimage;
mod lang;
mod pages;

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use dataslab_core::advance::{
    Career, Character, Event, Preview, Start, career, obstacles, preview,
};
use dataslab_core::content::Content;
use dataslab_core::creation::{
    ClassChoice, Creation, Review, Status, Step, StepReport, at_random, review,
};
use dataslab_core::document::{Document, document};
use dataslab_core::language::Language;
use dataslab_core::play::{Action, Outcome, Played, Playing, act, playing};
use dataslab_core::said::{Joint, Said, list};
use dataslab_core::say;
use dataslab_core::snapshot::{Area, Snapshot, inspect};
use dataslab_data::{Campaign, Error, Stored};
use dataslab_import::{Claim, Difference, Import, compare, from_link, from_pdf};
use pages::Paper;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Builder, Manager, Runtime, State};

/// What the app has open.
struct Desk {
    content: Content,
    campaign: Mutex<Option<(PathBuf, Campaign)>>,
}

type Open<'a> = MutexGuard<'a, Option<(PathBuf, Campaign)>>;

impl Desk {
    fn lock(&self) -> Open<'_> {
        // A panic elsewhere can't leave this half changed, as the file has its own transactions.
        self.campaign.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Failure {
    kind: FailureKind,
    message: Said,
}

/// What the screens have to tell apart.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum FailureKind {
    ChangedElsewhere,
    NoCharacter,
    Other,
}

impl Failure {
    fn other(message: Said) -> Self {
        Self {
            kind: FailureKind::Other,
            message,
        }
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self {
            message: error.said(),
            kind: match error {
                Error::ChangedElsewhere => FailureKind::ChangedElsewhere,
                Error::NoCharacter => FailureKind::NoCharacter,
                _ => FailureKind::Other,
            },
        }
    }
}

impl From<dataslab_import::Error> for Failure {
    fn from(error: dataslab_import::Error) -> Self {
        Self::other(error.said())
    }
}

type Answer<T> = Result<T, Failure>;

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct OpenCampaign {
    path: String,
    name: String,
    characters: Vec<CharacterLine>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CharacterLine {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    id: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    revision: i64,
    name: String,
    class: Option<ClassChoice>,
    background: Option<String>,
    level: u8,
    /// How many steps still need something.
    open: usize,
    /// Why it can't be read.
    problem: Option<Said>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Draft {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    id: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    revision: i64,
    start: Start,
    report: Report,
    career: Career,
    /// Missing while the start isn't finished.
    playing: Option<Playing>,
}

/// What came of an action at the table.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PlayAnswer {
    Done(Box<Draft>),
    /// The rules it breaks. It needs a reason of the GM.
    Against(Vec<Said>),
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Saved {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    revision: i64,
    report: Report,
    career: Career,
    playing: Option<Playing>,
}

/// How complete the start is. The screens have the start itself, so it isn't in here.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Report {
    Review(Box<Review>),
    Inspection(Inspection),
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Inspection {
    areas: Vec<StepReport<Area>>,
    /// For each focus, the skills it could be for. None if it doesn't matter.
    choices: Vec<Vec<String>>,
}

/// What an import would be like.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Checked {
    report: Report,
    career: Career,
    differences: Vec<Difference>,
}

impl Report {
    fn of(start: &Start, content: &Content) -> Self {
        match start {
            Start::Creation(creation) => Self::Review(Box::new(review(creation, content))),
            Start::Snapshot(snapshot) => Self::Inspection(Inspection {
                areas: inspect(snapshot, content),
                choices: (snapshot.foci.iter())
                    .map(|focus| snapshot.skills_of(focus, content))
                    .collect(),
            }),
        }
    }

    /// How many steps still need something.
    fn open(&self) -> usize {
        let statuses: Vec<Status> = match self {
            Self::Review(review) => review.steps.iter().map(|step| step.status).collect(),
            Self::Inspection(seen) => seen.areas.iter().map(|area| area.status).collect(),
        };
        (statuses.iter())
            .filter(|s| matches!(s, Status::ToDo | Status::Unfinished | Status::BreaksRule))
            .count()
    }
}

fn there<'a>(open: &'a Open<'_>) -> Answer<&'a (PathBuf, Campaign)> {
    open.as_ref()
        .ok_or_else(|| Failure::other(say!("No campaign is open")))
}

fn nothing_open(open: &Open<'_>) -> Answer<()> {
    match **open {
        Some(_) => Err(Failure::other(say!("Close the open campaign first"))),
        None => Ok(()),
    }
}

fn listed((path, campaign): &(PathBuf, Campaign), content: &Content) -> Answer<OpenCampaign> {
    let line = |stored: Stored| {
        let (character, problem) = match stored.character {
            Ok(character) => (character, None),
            Err(problem) => (Character::default(), Some(problem)),
        };
        let level = career(&character, content).level;
        let open = Report::of(&character.start, content).open();
        let (name, class, background) = match character.start {
            Start::Creation(Creation {
                name,
                class,
                background,
                ..
            })
            | Start::Snapshot(Snapshot {
                name,
                class,
                background,
                ..
            }) => (name, class, background),
        };
        CharacterLine {
            id: stored.id,
            revision: stored.revision,
            level,
            open,
            name,
            class,
            background,
            problem,
        }
    };
    Ok(OpenCampaign {
        path: path.display().to_string(),
        name: campaign.name()?,
        characters: campaign.characters()?.into_iter().map(line).collect(),
    })
}

/// Only keeps a campaign open that can be shown. The screens couldn't close any other.
fn show(
    open: &mut Open<'_>,
    campaign: (PathBuf, Campaign),
    content: &Content,
) -> Answer<OpenCampaign> {
    let shown = listed(&campaign, content)?;
    **open = Some(campaign);
    Ok(shown)
}

fn draft(stored: Stored, content: &Content) -> Answer<Draft> {
    let character = stored.character.map_err(Error::Unreadable)?;
    Ok(Draft {
        id: stored.id,
        revision: stored.revision,
        report: Report::of(&character.start, content),
        career: career(&character, content),
        playing: playing(&character, content),
        start: character.start,
    })
}

/// Adds the ending, such as `slab`, as not every system's dialog does. A name can have other dots.
fn with_extension(path: &Path, ending: &str) -> PathBuf {
    if (path.extension()).is_some_and(|extension| extension.eq_ignore_ascii_case(ending)) {
        return path.into();
    }
    let mut whole = path.as_os_str().to_owned();
    whole.push(".");
    whole.push(ending);
    whole.into()
}

// `async` keeps them off the thread that draws the window, as a busy disk can take its time.

#[tauri::command(async)]
fn content(desk: State<'_, Desk>) -> Content {
    desk.content.clone()
}

/// What's open, also after the window was loaded again.
#[tauri::command(async)]
fn current_campaign(desk: State<'_, Desk>) -> Answer<Option<OpenCampaign>> {
    let open = desk.lock();
    open.as_ref()
        .map(|open| listed(open, &desk.content))
        .transpose()
}

#[tauri::command(async)]
fn create_campaign(desk: State<'_, Desk>, path: PathBuf, name: String) -> Answer<OpenCampaign> {
    let mut open = desk.lock();
    nothing_open(&open)?;
    let path = with_extension(&path, "slab");
    let campaign = Campaign::create(&path, name.trim())?;
    show(&mut open, (path, campaign), &desk.content)
}

#[tauri::command(async)]
fn open_campaign(desk: State<'_, Desk>, path: PathBuf) -> Answer<OpenCampaign> {
    let mut open = desk.lock();
    nothing_open(&open)?;
    let campaign = Campaign::open(&path)?;
    show(&mut open, (path, campaign), &desk.content)
}

#[tauri::command(async)]
fn rename_campaign(desk: State<'_, Desk>, name: String) -> Answer<OpenCampaign> {
    let open = desk.lock();
    let open = there(&open)?;
    let name = name.trim();
    if name.is_empty() {
        return Err(Failure::other(say!("A campaign needs a name")));
    }
    open.1.rename(name)?;
    listed(open, &desk.content)
}

#[tauri::command(async)]
fn close_campaign(desk: State<'_, Desk>) -> Answer<()> {
    match desk.lock().take() {
        Some((_, campaign)) => Ok(campaign.close()?),
        None => Ok(()),
    }
}

/// A new one without `start`, or one that was read from elsewhere.
#[tauri::command(async)]
fn add_character(desk: State<'_, Desk>, start: Option<Start>) -> Answer<Draft> {
    let stored = there(&desk.lock())?.1.add(start.unwrap_or_default())?;
    draft(stored, &desk.content)
}

#[tauri::command(async)]
fn read_character(desk: State<'_, Desk>, id: i64) -> Answer<Draft> {
    let stored = there(&desk.lock())?.1.character(id)?;
    draft(stored, &desk.content)
}

#[tauri::command(async)]
fn save_character(desk: State<'_, Desk>, id: i64, revision: i64, start: Start) -> Answer<Saved> {
    let open = desk.lock();
    let campaign = &there(&open)?.1;
    campaign.save(id, revision, start)?;
    let Draft {
        revision,
        report,
        career,
        playing,
        ..
    } = draft(campaign.character(id)?, &desk.content)?;
    Ok(Saved {
        revision,
        report,
        career,
        playing,
    })
}

/// Reads the PDF of a character sheet. Nothing is kept of it yet.
#[tauri::command(async)]
fn read_sheet(desk: State<'_, Desk>, path: PathBuf) -> Answer<Import> {
    let unreadable = |e: std::io::Error| {
        Failure::other(say!(
            "{path} can't be read: {why}",
            path = shown(&path),
            why = e.to_string()
        ))
    };
    let file = File::open(&path).map_err(unreadable)?;
    let mut bytes = Vec::new();
    // One more than is allowed, so a file that's too big is refused as such.
    (file.take(dataslab_import::MOST_BYTES as u64 + 1))
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    Ok(from_pdf(&bytes, &desk.content)?)
}

/// Reads a share link. Everything is in the link itself, so nothing is fetched.
#[tauri::command(async)]
fn read_link(desk: State<'_, Desk>, link: String) -> Answer<Import> {
    Ok(from_link(&link, &desk.content)?)
}

/// What an import would be like, and where it isn't what the sheet says.
#[tauri::command(async)]
fn check_import(desk: State<'_, Desk>, start: Start, claims: Vec<Claim>) -> Checked {
    let content = &desk.content;
    Checked {
        report: Report::of(&start, content),
        differences: compare(&start, &claims, content),
        career: career(&Character::new(start), content),
    }
}

/// What an event would do. Nothing is saved yet.
#[tauri::command(async)]
fn preview_event(desk: State<'_, Desk>, id: i64, event: Event) -> Answer<Preview> {
    let stored = there(&desk.lock())?.1.character(id)?;
    let character = stored.character.map_err(Error::Unreadable)?;
    Ok(preview(&character, &event, &desk.content))
}

/// Adds a level-up, training or an undo to the history, if it's complete.
#[tauri::command(async)]
fn record_event(desk: State<'_, Desk>, id: i64, revision: i64, event: Event) -> Answer<Draft> {
    let open = desk.lock();
    let campaign = &there(&open)?.1;
    let character = current(campaign, id, revision)?;
    let against = obstacles(&character, &event, &desk.content);
    if !against.is_empty() {
        return Err(Failure::other(Said::of(list(against, Joint::Sentences))));
    }
    campaign.append(id, revision, &event)?;
    draft(campaign.character(id)?, &desk.content)
}

/// The character as it was read before.
fn current(campaign: &Campaign, id: i64, revision: i64) -> Answer<Character> {
    let stored = campaign.character(id)?;
    if stored.revision != revision {
        return Err(Error::ChangedElsewhere.into());
    }
    Ok(stored.character.map_err(Error::Unreadable)?)
}

/// Does something at the table. Without a reason, nothing that breaks a rule is done.
#[tauri::command(async)]
fn play(
    desk: State<'_, Desk>,
    id: i64,
    revision: i64,
    action: Action,
    reason: Option<String>,
) -> Answer<PlayAnswer> {
    let open = desk.lock();
    let campaign = &there(&open)?.1;
    let character = current(campaign, id, revision)?;
    let Outcome { mut deed, against } =
        act(&character, &action, &desk.content).map_err(Failure::other)?;
    if !against.is_empty() {
        let reason = reason.map(|reason| reason.trim().to_owned());
        deed.reason = reason.filter(|reason| !reason.is_empty());
        if deed.reason.is_none() {
            return Ok(PlayAnswer::Against(against));
        }
    }
    campaign.play(id, revision, &Played::Deed(deed))?;
    let now = draft(campaign.character(id)?, &desk.content)?;
    Ok(PlayAnswer::Done(Box::new(now)))
}

/// Takes back the last thing that was done at the table.
#[tauri::command(async)]
fn undo_play(desk: State<'_, Desk>, id: i64, revision: i64) -> Answer<Draft> {
    let open = desk.lock();
    let campaign = &there(&open)?.1;
    if !current(campaign, id, revision)?.has_played() {
        return Err(Failure::other(say!("There's nothing to undo")));
    }
    campaign.play(id, revision, &Played::Undo)?;
    draft(campaign.character(id)?, &desk.content)
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SheetKind {
    Pdf(Paper),
    Markdown,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SavedSheet {
    path: PathBuf,
    /// Letters that the PDF can't show.
    missing: String,
}

/// The language the screens are in, for a sheet.
fn spoken(code: &str) -> Answer<Language> {
    lang::language(code).map_err(|e| Failure::other(Said::untranslated(e)))
}

fn shown(path: &Path) -> String {
    path.display().to_string()
}

fn sheet_of(desk: &Desk, id: i64, texts: bool, language: &Language) -> Answer<Document> {
    let stored = there(&desk.lock())?.1.character(id)?;
    let character = stored.character.map_err(Error::Unreadable)?;
    Ok(document(&character, &desk.content, texts, language))
}

fn pages_of(sheet: &Document, paper: Paper, language: &Language) -> Answer<(Vec<u8>, String)> {
    let missing = pages::missing(sheet, language).map_err(Failure::other)?;
    let bytes = pages::pdf(sheet, paper, language).map_err(Failure::other)?;
    Ok((bytes, missing.into_iter().collect()))
}

/// Writes all of it or nothing, so a full disk doesn't cost anybody the notes they wrote around a sheet.
fn replace(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // What a link leads to is replaced, and not the link.
    let path = path.canonicalize()?;
    let folder = path.parent().unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    std::fs::set_permissions(file.path(), std::fs::metadata(&path)?.permissions())?;
    file.persist(&path)?;
    Ok(())
}

/// Saves the character as a sheet to print, or as a note. An older note is brought up to date.
#[tauri::command(async)]
fn save_sheet(
    desk: State<'_, Desk>,
    id: i64,
    path: PathBuf,
    kind: SheetKind,
    texts: bool,
    language: String,
) -> Answer<SavedSheet> {
    let language = &spoken(&language)?;
    let sheet = sheet_of(&desk, id, texts, language)?;
    let ending = match kind {
        SheetKind::Pdf(_) => "pdf",
        SheetKind::Markdown => "md",
    };
    let asked = path;
    let path = with_extension(&asked, ending);
    let about = |e: std::io::Error| {
        Failure::other(say!(
            "{path}: {why}",
            path = shown(&path),
            why = e.to_string()
        ))
    };
    let old = match std::fs::read(&path) {
        Ok(old) => Some(old),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(about(e)),
    };
    let (bytes, missing) = match kind {
        SheetKind::Pdf(paper) => {
            // The dialog has asked about the name without the ending.
            if old.is_some() && path != asked {
                return Err(Failure::other(say!(
                    "{path} is there already. Choose that one to replace it",
                    path = shown(&path)
                )));
            }
            pages_of(&sheet, paper, language)?
        }
        SheetKind::Markdown => {
            let note = match &old {
                None => sheet.to_markdown(language),
                Some(old) => {
                    let old = std::str::from_utf8(old).map_err(|_| {
                        Failure::other(say!("{path} isn't a text file", path = shown(&path)))
                    })?;
                    sheet.update(old, language).map_err(Failure::other)?
                }
            };
            (note.into_bytes(), String::new())
        }
    };
    match old {
        Some(_) => replace(&path, &bytes),
        None => std::fs::write(&path, &bytes),
    }
    .map_err(about)?;
    Ok(SavedSheet { path, missing })
}

/// Opens the PDF in the computer's own program for them, which can print it. Answers with the letters that it
/// can't show.
#[tauri::command(async)]
fn print_sheet(
    desk: State<'_, Desk>,
    id: i64,
    paper: Paper,
    texts: bool,
    language: String,
) -> Answer<String> {
    let language = &spoken(&language)?;
    let (bytes, missing) = pages_of(&sheet_of(&desk, id, texts, language)?, paper, language)?;
    let about = |e: std::io::Error| {
        Failure::other(say!(
            "The sheet can't be opened: {why}",
            why = e.to_string()
        ))
    };
    let mut file = (tempfile::Builder::new().prefix("dataslab-").suffix(".pdf"))
        .tempfile()
        .map_err(about)?;
    file.write_all(&bytes).map_err(about)?;
    // The other program reads it after this command is done, so it stays.
    let (_, path) = file.keep().map_err(|e| about(e.error))?;
    #[cfg(target_os = "linux")]
    appimage::open(path.as_os_str()).map_err(about)?;
    #[cfg(not(target_os = "linux"))]
    open::that_detached(path).map_err(about)?;
    Ok(missing)
}

/// The names of the fonts on this computer, for the themes.
#[tauri::command(async)]
fn fonts() -> Vec<String> {
    let mut all = fontdb::Database::new();
    all.load_system_fonts();
    // By the English name, which comes first and which style sheets know on every system.
    let names: BTreeSet<&str> = (all.faces())
        .filter_map(|face| Some(face.families.first()?.0.as_str()))
        // macOS hides those with a dot.
        .filter(|name| !name.trim().is_empty() && !name.starts_with('.'))
        .collect();
    let mut names: Vec<String> = names.into_iter().map(str::to_owned).collect();
    names.sort_by_key(|name| name.to_lowercase());
    names
}

/// Where a dialog for a new file starts. On Linux it would be the folder that the program runs in, and that of an
/// AppImage can't be written to. On other systems, the dialogs remember the last folder.
#[tauri::command(async)]
fn suggested<R: Runtime>(app: AppHandle<R>, name: String) -> PathBuf {
    if !cfg!(target_os = "linux") {
        return name.into();
    }
    [app.path().document_dir(), app.path().home_dir()]
        .into_iter()
        .flatten()
        .find(|folder| folder.is_dir())
        .map_or_else(|| name.clone().into(), |folder| folder.join(&name))
}

#[tauri::command(async)]
fn delete_character(desk: State<'_, Desk>, id: i64, revision: i64) -> Answer<OpenCampaign> {
    let open = desk.lock();
    let open = there(&open)?;
    open.1.delete(id, revision)?;
    listed(open, &desk.content)
}

/// Chooses one step at random, or all of them. Nothing is saved yet.
#[tauri::command(async)]
fn random_choices(desk: State<'_, Desk>, creation: Creation, step: Option<Step>) -> Creation {
    at_random(&creation, &desk.content, step, &mut |sides| {
        rand::random_range(0..sides)
    })
}

/// Everything but the window, so tests can use it without one.
pub fn configure<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    let built_in = dataslab_content::built_in()
        .unwrap_or_else(|problems| panic!("the built-in content is broken:\n{problems}"));
    builder
        .manage(Desk {
            content: built_in,
            campaign: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            content,
            current_campaign,
            create_campaign,
            open_campaign,
            rename_campaign,
            close_campaign,
            add_character,
            read_character,
            save_character,
            preview_event,
            record_event,
            play,
            undo_play,
            save_sheet,
            print_sheet,
            suggested,
            fonts,
            delete_character,
            random_choices,
            read_sheet,
            read_link,
            check_import,
        ])
}

pub fn run() {
    configure(Builder::default())
        .plugin(tauri_plugin_dialog::init())
        .run(tauri::generate_context!())
        .expect("the app's window should open");
}
