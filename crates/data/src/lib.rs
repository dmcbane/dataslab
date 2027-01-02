//! Campaign files: one SQLite file with the characters of a campaign.
//!
//! The files are passed around, so they aren't trusted: the schema has to be exactly ours, as a trigger in the
//! file would run on our own statements. Only the choices and rolls of a character are stored, or what a
//! sheet said, and what happened to it since. Everything else is worked out again each time.

use std::fmt;
use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::mem::discriminant;
use std::path::{Path, PathBuf};

use dataslab_core::advance::{Character, Event, Start};
use dataslab_core::play::Played;
use dataslab_core::said::Said;
use dataslab_core::say;
use rusqlite::config::DbConfig;
use rusqlite::{
    Connection, ErrorCode, OpenFlags, OptionalExtension, Transaction, TransactionBehavior, params,
};

/// What each version of the tables added. SQLite keeps these texts, and they're compared, so they never change.
const SCHEMA: [&str; 3] = [
    include_str!("schema.sql"),
    include_str!("events.sql"),
    include_str!("play.sql"),
];
/// Tells campaigns from other SQLite files: "SLAB".
const APPLICATION: i32 = 0x534C_4142;
/// Of the tables.
const VERSION: i64 = SCHEMA.len() as i64;
/// Of a stored [`Creation`](dataslab_core::creation::Creation).
const CREATION_FORMAT: i64 = 1;
/// Of a stored [`Snapshot`](dataslab_core::snapshot::Snapshot), which is in the same column.
const SNAPSHOT_FORMAT: i64 = 2;
/// Of a stored [`Event`].
const EVENT_FORMAT: i64 = 1;
/// Of a stored [`Played`]. The first one had its texts in English only, and is read as well.
const PLAY_FORMAT: i64 = 2;

#[derive(Debug)]
pub enum Error {
    Missing(PathBuf),
    Exists(PathBuf),
    NotACampaign(PathBuf),
    Newer,
    OtherSchema,
    NoCharacter,
    ChangedElsewhere,
    Locked,
    GearLocked,
    OtherKind,
    Unreadable(Said),
    Unwritable(serde_json::Error),
    File(PathBuf, std::io::Error),
    Database(rusqlite::Error),
}

impl Error {
    pub fn said(&self) -> Said {
        match self {
            Self::Missing(path) => say!("There's no file {path}", path = shown(path)),
            Self::Exists(path) => say!("{path} exists already", path = shown(path)),
            Self::NotACampaign(path) => {
                say!("{path} isn't a Dataslab campaign", path = shown(path))
            }
            Self::Newer => say!("The campaign was made with a newer version of Dataslab"),
            Self::OtherSchema => say!(
                "The campaign file has been changed by another program, so it isn't safe to open"
            ),
            Self::NoCharacter => say!("This character isn't in the campaign anymore"),
            Self::ChangedElsewhere => {
                say!("The character has been changed elsewhere in the meantime")
            }
            Self::Locked => say!(
                "While there are levels after the first, only name and goal can change. Undo them first"
            ),
            Self::GearLocked => say!(
                "The gear has changed during play, so what the character began with can't change anymore"
            ),
            Self::OtherKind => say!(
                "A character that was made here can't be replaced by one from a sheet, or the reverse"
            ),
            Self::Unreadable(why) => say!("The character can't be read: {why}", why),
            Self::Unwritable(why) => {
                say!(
                    "The character can't be stored: {why}",
                    why = why.to_string()
                )
            }
            Self::File(path, why) => {
                say!("{path}: {why}", path = shown(path), why = why.to_string())
            }
            Self::Database(why) => {
                say!(
                    "The campaign file doesn't work: {why}",
                    why = why.to_string()
                )
            }
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.said())
    }
}

impl std::error::Error for Error {}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Unwritable(error)
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

fn shown(path: &Path) -> String {
    path.display().to_string()
}

pub type Result<T> = std::result::Result<T, Error>;

/// An open campaign file.
#[derive(Debug)]
pub struct Campaign {
    connection: Connection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub id: i64,
    /// Goes up with every change. Saving needs the one that was read.
    pub revision: i64,
    /// Or why it can't be read.
    pub character: std::result::Result<Character, Said>,
}

impl Campaign {
    /// Makes a new file. Never replaces one.
    pub fn create(path: &Path, name: &str) -> Result<Self> {
        match OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                return Err(Error::Exists(path.into()));
            }
            Err(e) => return Err(Error::File(path.into(), e)),
        }
        Self::fill(path, name).inspect_err(|_| {
            // The file is ours and useless. The reason it failed matters more than whether this works.
            let _ = std::fs::remove_file(path);
        })
    }

    fn fill(path: &Path, name: &str) -> Result<Self> {
        let mut connection = connect(path)?;
        let transaction = connection.transaction()?;
        transaction.execute_batch(&SCHEMA.concat())?;
        transaction.pragma_update(None, "application_id", APPLICATION)?;
        transaction.pragma_update(None, "user_version", VERSION)?;
        transaction.execute("INSERT INTO campaign (id, name) VALUES (1, ?1)", [name])?;
        transaction.commit()?;
        Ok(Self { connection })
    }

    /// Opens a file that is there and is a campaign.
    pub fn open(path: &Path) -> Result<Self> {
        match std::fs::metadata(path) {
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => return Err(Error::Missing(path.into())),
            Err(e) => return Err(Error::File(path.into(), e)),
        }
        let connection = connect(path)?;
        let application: i32 =
            match connection.pragma_query_value(None, "application_id", |row| row.get(0)) {
                Err(e) if e.sqlite_error_code() == Some(ErrorCode::NotADatabase) => {
                    return Err(Error::NotACampaign(path.into()));
                }
                other => other?,
            };
        if application != APPLICATION {
            return Err(Error::NotACampaign(path.into()));
        }
        if checked_version(&connection, path)? < VERSION {
            // Again inside, as another window may be doing the same.
            let transaction = writing(&connection)?;
            let version = checked_version(&transaction, path)?;
            transaction.execute_batch(&SCHEMA[version as usize..].concat())?;
            transaction.pragma_update(None, "user_version", VERSION)?;
            transaction.commit()?;
        }
        Ok(Self { connection })
    }

    /// Dropping it closes the file as well, but doesn't say if that fails.
    pub fn close(self) -> Result<()> {
        self.connection.close().map_err(|(_, e)| e.into())
    }

    pub fn name(&self) -> Result<String> {
        let sql = "SELECT name FROM campaign";
        Ok(self.connection.query_row(sql, [], |row| row.get(0))?)
    }

    /// The file keeps its own name.
    pub fn rename(&self, name: &str) -> Result<()> {
        (self.connection).execute("UPDATE campaign SET name = ?1", [name])?;
        Ok(())
    }

    /// In the order they were added.
    pub fn characters(&self) -> Result<Vec<Stored>> {
        // All from the same moment.
        let transaction = self.connection.unchecked_transaction()?;
        let ids: Vec<i64> = (transaction.prepare("SELECT id FROM characters ORDER BY id")?)
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        ids.into_iter().map(|id| read(&transaction, id)).collect()
    }

    pub fn character(&self, id: i64) -> Result<Stored> {
        read(&*self.connection.unchecked_transaction()?, id)
    }

    pub fn add(&self, start: impl Into<Start>) -> Result<Stored> {
        let sql = "INSERT INTO characters (format, creation) VALUES (?1, ?2)";
        let (format, text) = written(&start.into())?;
        self.connection.execute(sql, params![format, text])?;
        self.character(self.connection.last_insert_rowid())
    }

    /// Returns the new revision.
    pub fn save(&self, id: i64, revision: i64, start: impl Into<Start>) -> Result<i64> {
        let start = start.into();
        let transaction = writing(&self.connection)?;
        let before = current(&transaction, id, revision)?;
        if discriminant(&before.start) != discriminant(&start) {
            return Err(Error::OtherKind);
        }
        if before.has_advanced() && !before.start.has_same_choices(&start) {
            return Err(Error::Locked);
        }
        if before.tracks_gear() && !before.start.has_same_gear(&start) {
            return Err(Error::GearLocked);
        }
        let sql = "UPDATE characters SET format = ?2, creation = ?3 WHERE id = ?1";
        let (format, text) = written(&start)?;
        transaction.execute(sql, params![id, format, text])?;
        let revision = raise(&transaction, id)?;
        transaction.commit()?;
        Ok(revision)
    }

    /// Adds to the ledger of a character. Whether the event makes sense is for the caller to check. Returns the
    /// new revision.
    pub fn append(&self, id: i64, revision: i64, event: &Event) -> Result<i64> {
        let sql = "INSERT INTO events (character, number, format, event) VALUES (?1, ?2, ?3, ?4)";
        let text = serde_json::to_string(event)?;
        self.insert(id, revision, sql, |c| c.events.len(), EVENT_FORMAT, &text)
    }

    /// The same for what happens at the table.
    pub fn play(&self, id: i64, revision: i64, played: &Played) -> Result<i64> {
        let sql = "INSERT INTO play (character, number, format, deed) VALUES (?1, ?2, ?3, ?4)";
        let text = serde_json::to_string(played)?;
        self.insert(id, revision, sql, |c| c.play.len(), PLAY_FORMAT, &text)
    }

    fn insert(
        &self,
        id: i64,
        revision: i64,
        sql: &str,
        there: fn(&Character) -> usize,
        format: i64,
        text: &str,
    ) -> Result<i64> {
        let transaction = writing(&self.connection)?;
        let number = there(&current(&transaction, id, revision)?) as i64 + 1;
        transaction.execute(sql, params![id, number, format, text])?;
        let revision = raise(&transaction, id)?;
        transaction.commit()?;
        Ok(revision)
    }

    /// Also works for one that can't be read.
    pub fn delete(&self, id: i64, revision: i64) -> Result<()> {
        let transaction = writing(&self.connection)?;
        if read(&transaction, id)?.revision != revision {
            return Err(Error::ChangedElsewhere);
        }
        transaction.execute("DELETE FROM events WHERE character = ?1", [id])?;
        transaction.execute("DELETE FROM play WHERE character = ?1", [id])?;
        transaction.execute("DELETE FROM characters WHERE id = ?1", [id])?;
        Ok(transaction.commit()?)
    }
}

/// Keeps others from writing until it's done. Without a commit, nothing changes.
fn writing(connection: &Connection) -> Result<Transaction<'_>> {
    let behavior = TransactionBehavior::Immediate;
    Ok(Transaction::new_unchecked(connection, behavior)?)
}

/// The version of a file whose tables are exactly those of that version.
fn checked_version(connection: &Connection, path: &Path) -> Result<i64> {
    let version = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    match version {
        ..1 => return Err(Error::NotACampaign(path.into())),
        1..=VERSION => {}
        _ => return Err(Error::Newer),
    }
    let ours = Connection::open_in_memory()?;
    ours.execute_batch(&SCHEMA[..version as usize].concat())?;
    if schema(connection)? != schema(&ours)? {
        return Err(Error::OtherSchema);
    }
    Ok(version)
}

/// A character that's about to change, if it's still the one that was read before.
fn current(connection: &Connection, id: i64, revision: i64) -> Result<Character> {
    let stored = read(connection, id)?;
    // What can't be read may be from a newer version, and is worth keeping.
    let character = stored.character.map_err(Error::Unreadable)?;
    if stored.revision != revision {
        return Err(Error::ChangedElsewhere);
    }
    Ok(character)
}

/// With its format.
fn written(start: &Start) -> Result<(i64, String)> {
    Ok(match start {
        Start::Creation(creation) => (CREATION_FORMAT, serde_json::to_string(creation)?),
        Start::Snapshot(snapshot) => (SNAPSHOT_FORMAT, serde_json::to_string(snapshot)?),
    })
}

fn raise(connection: &Connection, id: i64) -> Result<i64> {
    let sql = "UPDATE characters SET revision = revision + 1 WHERE id = ?1 RETURNING revision";
    Ok(connection.query_row(sql, [id], |row| row.get(0))?)
}

fn read(connection: &Connection, id: i64) -> Result<Stored> {
    let sql = "SELECT revision, format, creation FROM characters WHERE id = ?1";
    let found = (connection.query_row(sql, [id], |row| {
        Ok((row.get(0)?, row.get::<_, i64>(1)?, row.get::<_, String>(2)?))
    }))
    .optional()?;
    let (revision, format, creation) = found.ok_or(Error::NoCharacter)?;
    let list = |sql: &str| -> Result<Vec<Row>> {
        Ok((connection.prepare(sql)?)
            .query_map([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?)
    };
    let events =
        list("SELECT number, format, event FROM events WHERE character = ?1 ORDER BY number")?;
    let play = list("SELECT number, format, deed FROM play WHERE character = ?1 ORDER BY number")?;
    let character = || {
        let start = match format {
            SNAPSHOT_FORMAT => Start::Snapshot(parsed(true, &creation)?),
            _ => Start::Creation(parsed(format == CREATION_FORMAT, &creation)?),
        };
        Ok(Character {
            start,
            events: complete(&events, EVENT_FORMAT, |number| {
                say!("event {number} of its history is missing", number)
            })?,
            play: complete(&play, PLAY_FORMAT, |number| {
                say!("deed {number} of its history is missing", number)
            })?,
        })
    };
    Ok(Stored {
        id,
        revision,
        character: character(),
    })
}

/// Number, format and text.
type Row = (i64, i64, String);

/// All of a history, if nothing in it is missing.
fn complete<T: serde::de::DeserializeOwned>(
    rows: &[Row],
    known: i64,
    missing: fn(i64) -> Said,
) -> std::result::Result<Vec<T>, Said> {
    (rows.iter().zip(1..))
        .map(|((number, format, text), expected)| {
            if *number != expected {
                return Err(missing(expected));
            }
            parsed((1..=known).contains(format), text)
        })
        .collect()
}

fn parsed<T: serde::de::DeserializeOwned>(known: bool, text: &str) -> std::result::Result<T, Said> {
    match known {
        true => serde_json::from_str(text).map_err(|e| Said::untranslated(e.to_string())),
        false => Err(say!("it was made with a newer version of Dataslab")),
    }
}

fn connect(path: &Path) -> Result<Connection> {
    // Without SQLITE_OPEN_CREATE, so a mistyped path makes no file.
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(path, flags)?;
    connection.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    connection.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    Ok(connection)
}

/// Everything the file defines. It's only compared, never run.
fn schema(connection: &Connection) -> Result<Vec<(String, String, Option<String>)>> {
    let sql = "SELECT type, name, sql FROM sqlite_schema ORDER BY type, name";
    let mut statement = connection.prepare(sql)?;
    let all = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
    Ok(all.collect::<rusqlite::Result<_>>()?)
}
