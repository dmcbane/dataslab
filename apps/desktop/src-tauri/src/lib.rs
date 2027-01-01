//! The app's commands. They're thin: rules are in `dataslab-core`, files in `dataslab-data`.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use dataslab_core::advance::{Career, Character, Event, Preview, career, obstacles, preview};
use dataslab_core::content::Content;
use dataslab_core::creation::{ClassChoice, Creation, Review, Status, Step, at_random, review};
use dataslab_data::{Campaign, Error, Stored};
use serde::Serialize;
use tauri::{Builder, Runtime, State};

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
    message: String,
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
    fn other(message: impl Into<String>) -> Self {
        Self {
            kind: FailureKind::Other,
            message: message.into(),
        }
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self {
            message: error.to_string(),
            kind: match error {
                Error::ChangedElsewhere => FailureKind::ChangedElsewhere,
                Error::NoCharacter => FailureKind::NoCharacter,
                _ => FailureKind::Other,
            },
        }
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
    problem: Option<String>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Draft {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    id: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    revision: i64,
    creation: Creation,
    review: Review,
    career: Career,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Saved {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    revision: i64,
    review: Review,
    career: Career,
}

fn there<'a>(open: &'a Open<'_>) -> Answer<&'a (PathBuf, Campaign)> {
    open.as_ref()
        .ok_or_else(|| Failure::other("No campaign is open"))
}

fn nothing_open(open: &Open<'_>) -> Answer<()> {
    match **open {
        Some(_) => Err(Failure::other("Close the open campaign first")),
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
        let creation = character.creation;
        let steps = review(&creation, content).steps;
        let open = (steps.iter()).filter(|step| {
            matches!(
                step.status,
                Status::ToDo | Status::Unfinished | Status::BreaksRule
            )
        });
        CharacterLine {
            id: stored.id,
            revision: stored.revision,
            level,
            open: open.count(),
            name: creation.name,
            class: creation.class,
            background: creation.background,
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
        review: review(&character.creation, content),
        career: career(&character, content),
        creation: character.creation,
    })
}

/// Adds `.slab`, as not every system's dialog does. A name can have other dots.
fn with_extension(path: &Path) -> PathBuf {
    if (path.extension()).is_some_and(|extension| extension.eq_ignore_ascii_case("slab")) {
        return path.into();
    }
    let mut whole = path.as_os_str().to_owned();
    whole.push(".slab");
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
    let path = with_extension(&path);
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
fn close_campaign(desk: State<'_, Desk>) -> Answer<()> {
    match desk.lock().take() {
        Some((_, campaign)) => Ok(campaign.close()?),
        None => Ok(()),
    }
}

#[tauri::command(async)]
fn add_character(desk: State<'_, Desk>) -> Answer<Draft> {
    let stored = there(&desk.lock())?.1.add(&Creation::default())?;
    draft(stored, &desk.content)
}

#[tauri::command(async)]
fn read_character(desk: State<'_, Desk>, id: i64) -> Answer<Draft> {
    let stored = there(&desk.lock())?.1.character(id)?;
    draft(stored, &desk.content)
}

#[tauri::command(async)]
fn save_character(
    desk: State<'_, Desk>,
    id: i64,
    revision: i64,
    creation: Creation,
) -> Answer<Saved> {
    let open = desk.lock();
    let campaign = &there(&open)?.1;
    campaign.save(id, revision, &creation)?;
    let Draft {
        revision,
        review,
        career,
        ..
    } = draft(campaign.character(id)?, &desk.content)?;
    Ok(Saved {
        revision,
        review,
        career,
    })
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
    let stored = campaign.character(id)?;
    if stored.revision != revision {
        return Err(Error::ChangedElsewhere.into());
    }
    let character = stored.character.map_err(Error::Unreadable)?;
    let against = obstacles(&character, &event, &desk.content);
    if !against.is_empty() {
        return Err(Failure::other(against.join(". ")));
    }
    campaign.append(id, revision, &event)?;
    draft(campaign.character(id)?, &desk.content)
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
            close_campaign,
            add_character,
            read_character,
            save_character,
            preview_event,
            record_event,
            delete_character,
            random_choices,
        ])
}

pub fn run() {
    configure(Builder::default())
        .plugin(tauri_plugin_dialog::init())
        .run(tauri::generate_context!())
        .expect("the app's window should open");
}
