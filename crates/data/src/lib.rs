//! Campaign files: one SQLite file with the characters of a campaign.
//!
//! The files are passed around, so they aren't trusted: the schema has to be exactly ours, as a trigger in the
//! file would run on our own statements. Only the choices and rolls of a character are stored. Everything
//! else is worked out again each time.

use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use dataslab_core::creation::Creation;
use rusqlite::config::DbConfig;
use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension, Row, params};

const SCHEMA: &str = include_str!("schema.sql");
/// Tells campaigns from other SQLite files: "SLAB".
const APPLICATION: i32 = 0x534C_4142;
/// Of the tables.
const VERSION: i32 = 1;
/// Of a stored [`Creation`].
const FORMAT: i64 = 1;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("There's no file {}", .0.display())]
    Missing(PathBuf),
    #[error("{} exists already", .0.display())]
    Exists(PathBuf),
    #[error("{} isn't a Dataslab campaign", .0.display())]
    NotACampaign(PathBuf),
    #[error("The campaign was made with a newer version of Dataslab")]
    Newer,
    #[error("The campaign file has been changed by another program, so it isn't safe to open")]
    OtherSchema,
    #[error("This character isn't in the campaign anymore")]
    NoCharacter,
    #[error("The character has been changed elsewhere in the meantime")]
    ChangedElsewhere,
    #[error("The character can't be read: {0}")]
    Unreadable(String),
    #[error("The character can't be stored: {0}")]
    Unwritable(#[from] serde_json::Error),
    #[error("{}: {}", .0.display(), .1)]
    File(PathBuf, std::io::Error),
    #[error("The campaign file doesn't work: {0}")]
    Database(#[from] rusqlite::Error),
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
    pub creation: std::result::Result<Creation, String>,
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
        transaction.execute_batch(SCHEMA)?;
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
        let number = |pragma| connection.pragma_query_value(None, pragma, |row| row.get(0));
        let application: i32 = match number("application_id") {
            Err(e) if e.sqlite_error_code() == Some(ErrorCode::NotADatabase) => {
                return Err(Error::NotACampaign(path.into()));
            }
            other => other?,
        };
        let version: i32 = number("user_version")?;
        if application != APPLICATION || version < 1 {
            return Err(Error::NotACampaign(path.into()));
        }
        if version > VERSION {
            return Err(Error::Newer);
        }
        let ours = Connection::open_in_memory()?;
        ours.execute_batch(SCHEMA)?;
        if schema(&connection)? != schema(&ours)? {
            return Err(Error::OtherSchema);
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

    /// In the order they were added.
    pub fn characters(&self) -> Result<Vec<Stored>> {
        let sql = "SELECT id, revision, format, creation FROM characters ORDER BY id";
        let mut statement = self.connection.prepare(sql)?;
        let all = statement.query_map([], stored)?;
        Ok(all.collect::<rusqlite::Result<_>>()?)
    }

    pub fn character(&self, id: i64) -> Result<Stored> {
        let sql = "SELECT id, revision, format, creation FROM characters WHERE id = ?1";
        let found = self.connection.query_row(sql, [id], stored).optional()?;
        found.ok_or(Error::NoCharacter)
    }

    pub fn add(&self, creation: &Creation) -> Result<Stored> {
        let sql = "INSERT INTO characters (format, creation) VALUES (?1, ?2)";
        let text = serde_json::to_string(creation)?;
        self.connection.execute(sql, params![FORMAT, text])?;
        self.character(self.connection.last_insert_rowid())
    }

    /// Returns the new revision.
    pub fn save(&self, id: i64, revision: i64, creation: &Creation) -> Result<i64> {
        // What can't be read may be from a newer version, and is worth keeping.
        self.character(id)?.creation.map_err(Error::Unreadable)?;
        let sql = "UPDATE characters SET revision = revision + 1, format = ?3, creation = ?4
                   WHERE id = ?1 AND revision = ?2";
        let text = serde_json::to_string(creation)?;
        let changed = (self.connection).execute(sql, params![id, revision, FORMAT, text])?;
        self.was_there(id, changed)?;
        Ok(revision + 1)
    }

    pub fn delete(&self, id: i64, revision: i64) -> Result<()> {
        let sql = "DELETE FROM characters WHERE id = ?1 AND revision = ?2";
        let changed = self.connection.execute(sql, [id, revision])?;
        self.was_there(id, changed)
    }

    /// Says why a statement changed nothing.
    fn was_there(&self, id: i64, changed: usize) -> Result<()> {
        if changed == 0 {
            self.character(id)?;
            return Err(Error::ChangedElsewhere);
        }
        Ok(())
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

fn stored(row: &Row<'_>) -> rusqlite::Result<Stored> {
    let (format, text): (i64, String) = (row.get("format")?, row.get("creation")?);
    Ok(Stored {
        id: row.get("id")?,
        revision: row.get("revision")?,
        creation: match format {
            FORMAT => serde_json::from_str(&text).map_err(|e| e.to_string()),
            _ => Err("it was made with a newer version of Dataslab".into()),
        },
    })
}
