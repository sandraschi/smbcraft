//! Who changed what. An entry is written in the same transaction as the data
//! it describes (see `db::save_as`), so there is no change without its entry
//! and no entry for a change that was refused.

use crate::error::SmbError;
use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The numbers are never used twice (`AUTOINCREMENT`), so a reader that asks
/// for everything after the last one it saw misses nothing.
pub(crate) const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS activity (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        at TEXT NOT NULL,
        actor TEXT NOT NULL,
        role TEXT NOT NULL,
        command TEXT NOT NULL,
        target TEXT NOT NULL
    );";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: i64,
    /// UTC, RFC 3339.
    pub at: String,
    pub actor: String,
    pub role: String,
    pub command: String,
    pub target: String,
}

/// An entry before it is saved; the database gives it its number and time.
/// People read these: no passwords, keys or amounts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEntry {
    pub actor: String,
    pub role: String,
    /// The command's id, such as `add_client`.
    pub command: String,
    /// The record it changed, or empty.
    pub target: String,
}

pub(crate) fn append(conn: &Connection, entry: &NewEntry) -> Result<(), SmbError> {
    conn.execute(
        "INSERT INTO activity (at, actor, role, command, target) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            chrono::Utc::now().to_rfc3339(),
            entry.actor,
            entry.role,
            entry.command,
            entry.target
        ],
    )?;
    Ok(())
}

/// Up to `limit` entries after number `id`, oldest first. A database that is
/// not there or that nobody has opened since the table was added has none.
pub fn since(path: &Path, id: i64, limit: usize) -> Result<Vec<Entry>, SmbError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let known: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'activity')",
        [],
        |r| r.get(0),
    )?;
    if !known {
        return Ok(Vec::new());
    }
    let mut stmt = conn.prepare(
        "SELECT id, at, actor, role, command, target FROM activity WHERE id > ?1 ORDER BY id LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![id, i64::try_from(limit).unwrap_or(i64::MAX)], |r| {
        Ok(Entry {
            id: r.get(0)?,
            at: r.get(1)?,
            actor: r.get(2)?,
            role: r.get(3)?,
            command: r.get(4)?,
            target: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db, SmbEngine};
    use std::path::PathBuf;

    struct TempDb(PathBuf);

    impl Drop for TempDb {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn temp_db() -> TempDb {
        let name = format!("smb_activity_{}.db", uuid::Uuid::new_v4().simple());
        TempDb(std::env::temp_dir().join(name))
    }

    fn by(actor: &str, target: &str) -> NewEntry {
        NewEntry {
            actor: actor.into(),
            role: "bookkeeper".into(),
            command: "add_expense".into(),
            target: target.into(),
        }
    }

    fn targets(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|e| e.target.as_str()).collect()
    }

    #[test]
    fn a_save_records_who_did_what_and_readers_continue_where_they_stopped() -> Result<(), SmbError>
    {
        let db = temp_db();
        let mut engine = SmbEngine::open(&db.0)?;
        for target in ["exp_1", "exp_2", "exp_3"] {
            engine.save_db_as(&db.0, &by("Anna", target))?;
        }
        let all = since(&db.0, 0, 10)?;
        assert_eq!(targets(&all), ["exp_1", "exp_2", "exp_3"]);
        assert_eq!(
            (all[0].actor.as_str(), all[0].role.as_str()),
            ("Anna", "bookkeeper")
        );
        assert_eq!(all[0].command, "add_expense");
        assert!(chrono::DateTime::parse_from_rfc3339(&all[0].at).is_ok());
        assert_eq!(targets(&since(&db.0, all[0].id, 1)?), ["exp_2"]);
        assert!(since(&db.0, all[2].id, 10)?.is_empty());
        Ok(())
    }

    #[test]
    fn a_refused_save_leaves_no_activity_entry() -> Result<(), SmbError> {
        let db = temp_db();
        let mut first = SmbEngine::open(&db.0)?;
        let mut second = SmbEngine::open(&db.0)?;
        first.save_db_as(&db.0, &by("Anna", "exp_1"))?;
        let refused = second.save_db_as(&db.0, &by("Ben", "exp_2"));
        assert!(matches!(refused, Err(SmbError::Stale(_))), "{refused:?}");
        assert_eq!(targets(&since(&db.0, 0, 10)?), ["exp_1"]);
        Ok(())
    }

    #[test]
    fn a_failed_entry_takes_its_change_back_with_it() -> Result<(), SmbError> {
        let db = temp_db();
        let mut engine = SmbEngine::open(&db.0)?;
        let revision = db::db_revision(&db.0)?;
        Connection::open(&db.0)?.execute_batch(
            "CREATE TRIGGER full BEFORE INSERT ON activity
             BEGIN SELECT RAISE(ABORT, 'disk full'); END;",
        )?;
        engine.ws.title = "Changed without a trace".into();
        assert!(engine.save_db_as(&db.0, &by("Anna", "exp_1")).is_err());
        assert_eq!(db::db_revision(&db.0)?, revision);
        let on_disk = db::load_from_db(&db.0)?.map(|ws| ws.title);
        assert_ne!(on_disk.as_deref(), Some("Changed without a trace"));
        Ok(())
    }

    #[test]
    fn an_old_database_opens_and_gets_an_empty_activity_table() -> Result<(), SmbError> {
        let db = temp_db();
        let mut engine = SmbEngine::open(&db.0)?;
        engine.ws.title = "From an older version".into();
        engine.save_db(&db.0)?;
        Connection::open(&db.0)?.execute_batch("DROP TABLE activity;")?;
        assert!(
            since(&db.0, 0, 10)?.is_empty(),
            "readable before the update"
        );

        let mut engine = SmbEngine::open(&db.0)?;
        assert_eq!(engine.ws.title, "From an older version");
        let rows: i64 =
            Connection::open(&db.0)?
                .query_row("SELECT COUNT(*) FROM activity", [], |r| r.get(0))?;
        assert_eq!(rows, 0);
        engine.save_db_as(&db.0, &by("Anna", "exp_1"))?;
        assert_eq!(since(&db.0, 0, 10)?.len(), 1);
        Ok(())
    }

    #[test]
    fn a_read_only_database_from_before_still_opens() -> Result<(), SmbError> {
        let db = temp_db();
        SmbEngine::open(&db.0)?;
        Connection::open(&db.0)?.execute_batch("DROP TABLE activity;")?;
        let io = |e: std::io::Error| SmbError::Io(e.to_string());
        let writable = std::fs::metadata(&db.0).map_err(io)?.permissions();
        let mut locked = writable.clone();
        locked.set_readonly(true);
        std::fs::set_permissions(&db.0, locked).map_err(io)?;
        let opened = SmbEngine::open(&db.0).map(|_| ());
        std::fs::set_permissions(&db.0, writable).map_err(io)?;
        assert_eq!(opened, Ok(()));
        Ok(())
    }

    #[test]
    fn activity_survives_a_normal_save() -> Result<(), SmbError> {
        let db = temp_db();
        let mut engine = SmbEngine::open(&db.0)?;
        engine.save_db_as(&db.0, &by("Anna", "exp_1"))?;
        engine.ws.title = "Saved again".into();
        engine.save_db(&db.0)?;
        assert_eq!(targets(&since(&db.0, 0, 10)?), ["exp_1"]);
        Ok(())
    }
}
