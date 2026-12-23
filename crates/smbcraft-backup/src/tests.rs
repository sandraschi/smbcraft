//! Whole jobs on real databases in temporary folders.

use crate::job::{restore, run_backup, run_test, validate_target, Which};
use crate::repo::Access;
use crate::{key, stage, BackupError, Result};
use chrono::{DateTime, TimeDelta, Utc};
use rusqlite::Connection;
use smbcraft_core::backup_state::{path_for, BackupState, Place, Target};
use smbcraft_core::error::SmbError;
use smbcraft_core::SmbEngine;
use std::path::{Path, PathBuf};

const CUSTOMER: &str = "Zyxwvut Handels GmbH";

impl From<rusqlite::Error> for BackupError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Io(e.to_string())
    }
}

struct Office {
    root: PathBuf,
    key: String,
}

impl Drop for Office {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Office {
    /// A company with some data and one backup folder set up.
    fn new() -> Result<Self> {
        let office = Self::empty()?;
        let mut engine = SmbEngine::open(&office.db())?;
        engine.ws.title = "Before".into();
        engine.save_db(&office.db())?;
        let bill = Connection::open(office.data("billcraft.db"))?;
        bill.execute_batch(
            "PRAGMA journal_mode = WAL; CREATE TABLE invoices (id INTEGER, customer TEXT);",
        )?;
        bill.execute("INSERT INTO invoices VALUES (1, ?1)", [CUSTOMER])?;
        std::fs::write(office.data("seal.key"), b"seal")?;
        std::fs::create_dir_all(office.data("outbox"))?;
        std::fs::write(office.data("outbox/mail.eml"), b"mail")?;
        office.access(&office.device()).open_or_create()?;
        office.set_targets(&[office.device()])?;
        Ok(office)
    }

    fn empty() -> Result<Self> {
        let name = format!("smb_backup_{}", uuid::Uuid::new_v4().simple());
        let root = std::env::temp_dir().join(name);
        std::fs::create_dir_all(root.join("data"))?;
        Ok(Self {
            root,
            key: key::new_key(),
        })
    }

    fn data(&self, name: &str) -> PathBuf {
        self.root.join("data").join(name)
    }

    fn db(&self) -> PathBuf {
        self.data("smbcraft.db")
    }

    fn device(&self) -> String {
        self.root.join("device").display().to_string()
    }

    fn access(&self, location: &str) -> Access {
        Access {
            location: location.to_string(),
            login: None,
            key: self.key.clone(),
        }
    }

    fn set_targets(&self, locations: &[String]) -> Result<()> {
        let state = BackupState {
            targets: locations
                .iter()
                .map(|l| Target::new(Place::SecondDevice, l))
                .collect(),
            key_confirmed: true,
        };
        Ok(state.save(&path_for(&self.db()))?)
    }

    fn state(&self) -> Result<BackupState> {
        Ok(BackupState::load(&path_for(&self.db()))?)
    }

    fn back_up(&self) -> Result<()> {
        run_backup(&self.db(), Which::All, &|l| Ok(self.access(l)), Utc::now()).map(|_| ())
    }

    fn test(&self) -> Result<()> {
        run_test(&self.db(), Which::All, &|l| Ok(self.access(l)), Utc::now())
    }

    fn restore_newest(&self, into: &Path) -> Result<crate::job::Restored> {
        let access = self.access(&self.device());
        let newest = access.open()?.list()?.remove(0);
        restore(into, &access, &newest, Utc::now())
    }

    fn title(&self) -> Result<String> {
        Ok(SmbEngine::open(&self.db())?.ws.title)
    }

    fn invoices(db: &Path) -> Result<i64> {
        Ok(Connection::open(db)?.query_row("SELECT COUNT(*) FROM invoices", [], |r| r.get(0))?)
    }
}

fn files_below(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut open = vec![dir.to_path_buf()];
    while let Some(dir) = open.pop() {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                open.push(path);
            } else {
                out.push(path);
            }
        }
    }
    Ok(out)
}

#[test]
fn a_restore_brings_back_every_craft_and_keeps_what_it_replaced() -> Result<()> {
    let office = Office::new()?;
    office.back_up()?;
    office.test()?;
    assert!(office.state()?.targets[0].last_test.is_some());

    let mut engine = SmbEngine::open(&office.db())?;
    engine.ws.title = "After".into();
    engine.save_db(&office.db())?;
    Connection::open(office.data("billcraft.db"))?.execute("DELETE FROM invoices", [])?;
    std::fs::remove_file(office.data("seal.key"))?;
    std::fs::remove_dir_all(office.data("outbox"))?;

    let restored = office.restore_newest(&office.db())?;
    assert_eq!(restored.title, "Before");
    assert_eq!(office.title()?, "Before");
    assert_eq!(Office::invoices(&office.data("billcraft.db"))?, 1);
    assert_eq!(std::fs::read(office.data("seal.key"))?, b"seal");
    assert_eq!(std::fs::read(office.data("outbox/mail.eml"))?, b"mail");

    let safety = restored.safety_copy.ok_or(BackupError::NoBackups)?;
    let kept = SmbEngine::open(&safety.join("smbcraft/smbcraft.db"))?;
    assert_eq!(kept.ws.title, "After");
    assert!(!office.data("backup-work").exists());
    Ok(())
}

#[test]
fn a_program_open_during_a_restore_cannot_save_over_it() -> Result<()> {
    let office = Office::new()?;
    office.back_up()?;
    let mut open = SmbEngine::open(&office.db())?;
    // The counter moves on after the backup, so the restored one is lower.
    for n in 0..3 {
        open.ws.title = format!("Edit {n}");
        open.save_db(&office.db())?;
    }
    office.restore_newest(&office.db())?;
    open.ws.title = "Old window".into();
    let refused = open.save_db(&office.db());
    assert!(matches!(refused, Err(SmbError::Stale(_))), "{refused:?}");
    assert_eq!(office.title()?, "Before");
    Ok(())
}

#[test]
fn a_backup_restores_on_a_new_pc_and_over_a_damaged_database() -> Result<()> {
    let office = Office::new()?;
    office.back_up()?;

    let new_pc = Office::empty()?;
    let restored = office.restore_newest(&new_pc.db())?;
    assert_eq!(restored.safety_copy, None);
    assert_eq!(new_pc.title()?, "Before");
    assert_eq!(Office::invoices(&new_pc.data("billcraft.db"))?, 1);

    std::fs::write(office.db(), b"destroyed by a bad disk".repeat(100))?;
    office.restore_newest(&office.db())?;
    assert_eq!(office.title()?, "Before");
    Ok(())
}

#[test]
fn a_database_in_use_is_copied_with_all_committed_records() -> Result<()> {
    let office = Office::new()?;
    let writer = Connection::open(office.data("billcraft.db"))?;
    writer.execute_batch("PRAGMA wal_autocheckpoint = 0;")?;
    for n in 0..500 {
        writer.execute("INSERT INTO invoices VALUES (?1, 'x')", [n])?;
    }
    writer.execute_batch("BEGIN IMMEDIATE; INSERT INTO invoices VALUES (9, 'not committed');")?;
    let copy = office.root.join("copy");
    std::fs::create_dir_all(&copy)?;
    stage::stage(&office.db(), &copy, Utc::now())?;
    writer.execute_batch("ROLLBACK;")?;
    stage::verify(&copy)?;
    assert_eq!(Office::invoices(&copy.join("billcraft/billcraft.db"))?, 501);
    Ok(())
}

#[test]
fn a_changed_missing_or_foreign_file_makes_a_copy_unusable() -> Result<()> {
    let office = Office::new()?;
    let copy = office.root.join("copy");
    let fresh = || -> Result<()> {
        let _ = std::fs::remove_dir_all(&copy);
        std::fs::create_dir_all(&copy)?;
        stage::stage(&office.db(), &copy, Utc::now())?;
        stage::verify(&copy).map(|_| ())
    };
    fresh()?;
    std::fs::write(copy.join("contractcraft/seal.key"), b"Seal")?;
    assert!(stage::verify(&copy).is_err());

    fresh()?;
    std::fs::remove_file(copy.join("billcraft/billcraft.db"))?;
    assert!(stage::verify(&copy).is_err());

    fresh()?;
    let list = copy.join(stage::MANIFEST);
    let text = std::fs::read_to_string(&list)?;
    std::fs::write(
        &list,
        text.replace("contractcraft/seal.key", "../../evil.key"),
    )?;
    assert!(stage::verify(&copy).is_err());
    Ok(())
}

#[test]
fn a_damaged_database_is_reported_and_the_others_are_still_saved() -> Result<()> {
    let office = Office::new()?;
    std::fs::write(office.data("taskcraft.db"), b"not a database".repeat(400))?;
    let result = office.back_up();
    assert!(
        matches!(&result, Err(BackupError::Damaged(what)) if what.contains("taskcraft")),
        "{result:?}"
    );
    let state = office.state()?;
    assert!(state.targets[0].last_backup.is_some());
    assert!(state.targets[0].backup_error.is_some());
    assert!(!state.ok(Utc::now()));
    assert_eq!(office.access(&office.device()).open()?.list()?.len(), 1);
    Ok(())
}

#[test]
fn an_unplugged_drive_does_not_stop_the_other_copy() -> Result<()> {
    let office = Office::new()?;
    let gone = office.root.join("unplugged").display().to_string();
    office.set_targets(&[gone.clone(), office.device()])?;
    let result = office.back_up();
    assert!(
        matches!(result, Err(BackupError::NotReachable(_))),
        "{result:?}"
    );
    let state = office.state()?;
    assert!(state.targets[0].backup_error.is_some() && state.targets[0].last_backup.is_none());
    assert!(state.targets[1].backup_error.is_none() && state.targets[1].last_backup.is_some());
    // No new repository on whatever is at that path now.
    assert!(!Path::new(&gone).exists());

    // A scheduled run tries the failed copy again and leaves the good one.
    let _ = run_backup(
        &office.db(),
        Which::Due,
        &|l| Ok(office.access(l)),
        Utc::now(),
    );
    assert_eq!(office.access(&office.device()).open()?.list()?.len(), 1);
    Ok(())
}

#[test]
fn the_test_fails_for_a_damaged_and_for_an_outdated_copy() -> Result<()> {
    let office = Office::new()?;
    office.back_up()?;
    // The newest backup is older than the last one that was reported done.
    let later: DateTime<Utc> = Utc::now() + TimeDelta::hours(1);
    let mut state = office.state()?;
    state.targets[0].last_backup = Some(later);
    state.save(&path_for(&office.db()))?;
    assert!(matches!(office.test(), Err(BackupError::BadCopy(_))));

    office.back_up()?;
    office.test()?;
    for pack in files_below(&Path::new(&office.device()).join("data"))? {
        let mut bytes = std::fs::read(&pack)?;
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0xff;
        // Repository files are read-only.
        std::fs::remove_file(&pack)?;
        std::fs::write(&pack, bytes)?;
    }
    assert!(office.test().is_err());
    assert!(office.state()?.targets[0].test_error.is_some());
    Ok(())
}

#[test]
fn a_wrong_key_opens_nothing_and_changes_nothing() -> Result<()> {
    let office = Office::new()?;
    office.back_up()?;
    let before = files_below(Path::new(&office.device()))?.len();
    let mut wrong = office.access(&office.device());
    wrong.key = key::new_key();
    for result in [wrong.open(), wrong.open_or_create()] {
        assert!(matches!(result.err(), Some(BackupError::WrongKey)));
    }
    assert_eq!(files_below(Path::new(&office.device()))?.len(), before);
    assert_eq!(office.access(&office.device()).open()?.list()?.len(), 1);
    Ok(())
}

#[test]
fn a_backup_shows_no_customer_name_and_setup_spares_other_folders() -> Result<()> {
    let office = Office::new()?;
    office.back_up()?;
    let names = |path: &Path| -> Result<bool> {
        let bytes = std::fs::read(path)?;
        Ok(bytes
            .windows(CUSTOMER.len())
            .any(|w| w == CUSTOMER.as_bytes()))
    };
    let live = files_below(&office.root.join("data"))?;
    assert!(live.iter().any(|p| names(p).unwrap_or(false)));
    for file in files_below(Path::new(&office.device()))? {
        assert!(!names(&file)?, "{}", file.display());
    }

    let photos = office.root.join("photos");
    std::fs::create_dir_all(&photos)?;
    std::fs::write(photos.join("cat.jpg"), b"cat")?;
    let result = office
        .access(&photos.display().to_string())
        .open_or_create();
    assert!(matches!(result.err(), Some(BackupError::FolderNotEmpty(_))));
    assert_eq!(files_below(&photos)?.len(), 1);
    Ok(())
}

#[cfg(windows)]
#[test]
fn a_restore_is_refused_while_a_craft_is_open_elsewhere() -> Result<()> {
    let office = Office::new()?;
    office.back_up()?;
    let other = Connection::open(office.data("billcraft.db"))?;
    other.execute("INSERT INTO invoices VALUES (2, 'new')", [])?;
    let result = office.restore_newest(&office.db());
    assert!(
        matches!(&result, Err(BackupError::InUse(what)) if what.contains("billcraft")),
        "{result:?}"
    );
    drop(other);
    assert_eq!(Office::invoices(&office.data("billcraft.db"))?, 2);
    Ok(())
}

#[test]
fn a_restore_that_fails_half_way_puts_everything_back() -> Result<()> {
    let office = Office::new()?;
    office.back_up()?;
    let mut engine = SmbEngine::open(&office.db())?;
    engine.ws.title = "After".into();
    engine.save_db(&office.db())?;
    // The seal key comes after BillCraft; a folder in its place stops it there.
    std::fs::remove_file(office.data("seal.key"))?;
    std::fs::create_dir_all(office.data("seal.key/in-the-way"))?;

    let result = office.restore_newest(&office.db());
    assert!(
        matches!(result, Err(BackupError::RolledBack(_))),
        "{result:?}"
    );
    assert_eq!(office.title()?, "After");
    assert_eq!(Office::invoices(&office.data("billcraft.db"))?, 1);
    Ok(())
}

#[test]
fn a_second_job_waits_its_turn() -> Result<()> {
    let office = Office::new()?;
    let lock = std::fs::File::create(office.data("backup.lock"))?;
    lock.try_lock()
        .map_err(|e| BackupError::Io(e.to_string()))?;
    assert!(matches!(office.back_up(), Err(BackupError::AlreadyRunning)));
    drop(lock);
    office.back_up()
}

#[test]
fn a_copy_must_be_somewhere_else() {
    let db = std::env::temp_dir().join("smbcraft.db");
    let same = std::env::temp_dir().join("copy").display().to_string();
    if cfg!(windows) {
        assert!(validate_target(&db, Place::SecondDevice, &same).is_err());
        assert!(validate_target(&db, Place::SecondDevice, r"\\nas\backup").is_ok());
    }
    assert!(validate_target(&db, Place::SecondDevice, "backup").is_err());
    assert!(validate_target(&db, Place::OffSite, "https://backup.example/smb").is_ok());
    assert!(validate_target(&db, Place::OffSite, "http://backup.example/smb").is_err());
    assert!(validate_target(&db, Place::OffSite, "https://me:pw@backup.example/").is_err());
}

#[test]
fn a_damaged_file_in_the_copy_fails_the_test_and_is_recorded() -> Result<()> {
    let office = Office::new()?;
    office.back_up()?;
    office.test()?;
    let packs = files_below(&office.root.join("device").join("data"))?;
    assert!(!packs.is_empty());
    for pack in packs {
        let good = std::fs::read(&pack)?;
        let mut bad = good.clone();
        bad[40] ^= 1;
        // The copies are write-protected.
        std::fs::remove_file(&pack)?;
        std::fs::write(&pack, &bad)?;
        let result = office.test();
        assert!(matches!(result, Err(BackupError::BadCopy(_))), "{result:?}");
        let state = office.state()?;
        assert!(state.targets[0].test_error.is_some() && !state.ok(Utc::now()));
        std::fs::remove_file(&pack)?;
        std::fs::write(&pack, &good)?;
    }
    office.test()
}
