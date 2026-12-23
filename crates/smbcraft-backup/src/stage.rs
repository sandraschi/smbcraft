//! A consistent copy of all data in one folder, with a list of what is in it.
//! The same check runs on a copy that came back out of a backup.

use crate::{layout, BackupError, Result};
use chrono::{DateTime, Utc};
use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

pub const MANIFEST: &str = "manifest.json";
/// Attempts to copy a database another program is writing to, 100 ms apart.
const COPY_ATTEMPTS: u32 = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Name as in [`layout::live_path`].
    pub logical: String,
    pub sha256: String,
    /// Rows per table, for databases.
    #[serde(default)]
    pub tables: BTreeMap<String, i64>,
    /// Why this database is not usable. It is kept anyway: a damaged file is
    /// worth more than none.
    #[serde(default)]
    pub damaged: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub created: DateTime<Utc>,
    /// Name of the company.
    pub title: String,
    /// This is the demo company, not the user's.
    pub demo: bool,
    pub files: Vec<Entry>,
}

impl Manifest {
    pub fn damaged(&self) -> Vec<&str> {
        self.files
            .iter()
            .filter(|f| f.damaged.is_some())
            .map(|f| f.logical.as_str())
            .collect()
    }
}

/// Copy a database as it is at one moment, also while other programs use it.
fn copy_database(from: &Path, to: &Path) -> rusqlite::Result<()> {
    let source = Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    source.busy_timeout(Duration::from_secs(5))?;
    let mut target = Connection::open(to)?;
    {
        let backup = Backup::new(&source, &mut target)?;
        let mut attempt = 0;
        // All pages in one step: the copy cannot mix two states.
        while backup.step(-1)? != StepResult::Done {
            attempt += 1;
            if attempt >= COPY_ATTEMPTS {
                return Err(rusqlite::Error::SqliteFailure(
                    rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
                    Some("another program keeps the database locked".into()),
                ));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    // One file, without the side files of write-ahead logging.
    target.query_row("PRAGMA journal_mode = DELETE", [], |_| Ok(()))
}

/// Check a database and count the rows of its tables.
fn inspect(path: &Path) -> rusqlite::Result<BTreeMap<String, i64>> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let verdict: String = conn.query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))?;
    if verdict != "ok" {
        return Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CORRUPT),
            Some(verdict),
        ));
    }
    // Virtual tables may need an extension only their craft loads; their
    // contents are in ordinary tables, which are counted.
    let mut names = conn.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table'
         AND name NOT LIKE 'sqlite_%' AND sql NOT LIKE 'CREATE VIRTUAL%'",
    )?;
    let names = names
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut tables = BTreeMap::new();
    for name in names {
        let quoted = name.replace('"', "\"\"");
        let rows = conn.query_row(&format!("SELECT COUNT(*) FROM \"{quoted}\""), [], |r| {
            r.get(0)
        })?;
        tables.insert(name, rows);
    }
    Ok(tables)
}

fn sha256(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn company(smb_copy: &Path) -> (String, bool) {
    let Ok(conn) = Connection::open_with_flags(smb_copy, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return (String::new(), false);
    };
    let title = conn
        .query_row("SELECT title FROM workspace_meta", [], |r| r.get(0))
        .unwrap_or_default();
    // Databases from before the demo mark have no such column.
    let demo = conn
        .query_row("SELECT demo FROM workspace_meta", [], |r| r.get(0))
        .unwrap_or(false);
    (title, demo)
}

/// Copy all data that exists next to `smb_db` into the empty folder `dir`.
pub fn stage(smb_db: &Path, dir: &Path, now: DateTime<Utc>) -> Result<Manifest> {
    if !smb_db.is_file() {
        return Err(BackupError::NothingToBackUp);
    }
    let mut files = Vec::new();
    let (mut title, mut demo) = (String::new(), false);
    for item in layout::present(smb_db)? {
        let copy = dir.join(&item.logical);
        if let Some(parent) = copy.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let (mut tables, mut damaged) = (BTreeMap::new(), None);
        if layout::is_database(&item.logical) {
            let copied = copy_database(&item.live, &copy);
            if let Err(e) = &copied {
                if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy) {
                    return Err(BackupError::Busy(item.logical));
                }
                std::fs::copy(&item.live, &copy)?;
            }
            match copied.and_then(|()| inspect(&copy)) {
                Ok(counted) => tables = counted,
                Err(e) => damaged = Some(e.to_string()),
            }
            if item.live == smb_db {
                (title, demo) = company(&copy);
            }
        } else {
            std::fs::copy(&item.live, &copy)?;
        }
        files.push(Entry {
            sha256: sha256(&copy)?,
            logical: item.logical,
            tables,
            damaged,
        });
    }
    let manifest = Manifest {
        created: now,
        title,
        demo,
        files,
    };
    let text = serde_json::to_string_pretty(&manifest).map_err(std::io::Error::from)?;
    std::fs::write(dir.join(MANIFEST), text)?;
    Ok(manifest)
}

/// Read the list in `dir` without checking the files.
pub fn read_manifest(dir: &Path) -> Result<Manifest> {
    let text = std::fs::read_to_string(dir.join(MANIFEST))
        .map_err(|_| BackupError::BadCopy("the list of files is missing".into()))?;
    serde_json::from_str(&text)
        .map_err(|e| BackupError::BadCopy(format!("the list of files is damaged ({e})")))
}

/// Check a copy: every file is there and unchanged, every database opens and
/// holds as many rows as when it was written.
pub fn verify(dir: &Path) -> Result<Manifest> {
    let manifest = read_manifest(dir)?;
    if manifest.files.is_empty() {
        return Err(BackupError::BadCopy("it contains no files".into()));
    }
    for entry in &manifest.files {
        let bad = |what: &str| BackupError::BadCopy(format!("{}: {what}", entry.logical));
        // The name comes from the backup: it must be one we would write.
        if layout::live_path(Path::new("smbcraft.db"), &entry.logical).is_none() {
            return Err(bad("unexpected file name"));
        }
        let path = dir.join(&entry.logical);
        if !path.is_file() {
            return Err(bad("missing"));
        }
        if sha256(&path)? != entry.sha256 {
            return Err(bad("changed since it was written"));
        }
        if let Some(why) = &entry.damaged {
            return Err(bad(&format!("was already damaged when backed up ({why})")));
        }
        if layout::is_database(&entry.logical) {
            let tables = inspect(&path).map_err(|e| bad(&e.to_string()))?;
            if tables != entry.tables {
                return Err(bad("different number of records"));
            }
        }
    }
    Ok(manifest)
}
