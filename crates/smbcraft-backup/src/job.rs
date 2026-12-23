//! The three jobs: back up, test, restore. One at a time per company.

use crate::repo::{is_server, Access, Snapshot};
use crate::stage::{self, Manifest};
use crate::{key, layout, BackupError, Result};
use chrono::{DateTime, TimeDelta, Utc};
use smbcraft_core::backup_state::{path_for, BackupState, Place, Target};
use smbcraft_core::db;
use std::fs::File;
use std::path::{Component, Path, PathBuf};

/// A folder for plain copies during a job, next to the data and so under the
/// same protection. It is emptied when the job ends, and at the start of the
/// next one if this one was killed.
struct Work {
    dir: PathBuf,
    _lock: File,
}

impl Work {
    fn begin(smb_db: &Path) -> Result<Self> {
        let parent = smb_db.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(parent)?;
        let lock = File::create(smb_db.with_file_name("backup.lock"))?;
        lock.try_lock().map_err(|_| BackupError::AlreadyRunning)?;
        let dir = smb_db.with_file_name("backup-work");
        if dir.exists() {
            std::fs::remove_dir_all(&dir)?;
        }
        std::fs::create_dir_all(&dir)?;
        Ok(Self { dir, _lock: lock })
    }

    fn folder(&self, name: &str) -> Result<PathBuf> {
        let dir = self.dir.join(name);
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Drive or network share of a path.
fn volume(path: &Path) -> Option<String> {
    let full = std::path::absolute(path).ok()?;
    match full.components().next()? {
        Component::Prefix(p) => Some(p.as_os_str().to_string_lossy().to_ascii_lowercase()),
        _ => None,
    }
}

/// Whether a copy in this place would really be a second or off-site copy.
pub fn validate_target(smb_db: &Path, place: Place, location: &str) -> Result<()> {
    let refuse = |why: &'static str| Err(BackupError::BadTarget(why));
    match place {
        _ if location.contains('@') && is_server(location) => {
            refuse("Enter the user name and password in their own fields.")
        }
        Place::OffSite if !location.starts_with("https://") => {
            refuse("The off-site server needs an address that starts with https://.")
        }
        Place::OffSite => Ok(()),
        Place::SecondDevice if is_server(location) => Ok(()),
        Place::SecondDevice if !Path::new(location).is_absolute() => {
            refuse("Enter a full folder path, such as E:\\SMBCraft-Backup.")
        }
        Place::SecondDevice
            if volume(smb_db).is_some() && volume(smb_db) == volume(Path::new(location)) =>
        {
            refuse("This is the drive your data is on. Choose a USB drive or a network storage.")
        }
        Place::SecondDevice => Ok(()),
    }
}

/// Key and sign-in for a copy, as stored on this PC.
pub fn stored_access(smb_db: &Path, location: &str) -> Result<Access> {
    Ok(Access {
        location: location.to_string(),
        login: if is_server(location) {
            key::load_login(location)?
        } else {
            None
        },
        key: key::load_key(smb_db)?.ok_or(BackupError::NoKey)?,
    })
}

/// Update one copy in `backup.json`. Read again each time: the user may have
/// changed the setup while the job ran.
fn record(smb_db: &Path, location: &str, change: impl FnOnce(&mut Target)) -> Result<()> {
    let path = path_for(smb_db);
    let mut state = BackupState::load(&path)?;
    if let Some(target) = state.targets.iter_mut().find(|t| t.location == location) {
        change(target);
        state.save(&path)?;
    }
    Ok(())
}

/// How opening a copy is looked up: from the credential store, or in tests
/// from memory.
pub type AccessFor<'a> = &'a dyn Fn(&str) -> Result<Access>;

/// Which copies a job works on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    All,
    /// Those whose last backup or test is too old. For scheduled runs: while
    /// one drive is unplugged, the other copy is not written again and again.
    Due,
}

/// Back up to every copy that is set up. One that fails does not stop the
/// others; each result is recorded in `backup.json`.
pub fn run_backup(
    smb_db: &Path,
    which: Which,
    access: AccessFor<'_>,
    now: DateTime<Utc>,
) -> Result<Manifest> {
    let work = Work::begin(smb_db)?;
    let state = BackupState::load(&path_for(smb_db))?;
    if state.targets.is_empty() {
        return Err(BackupError::NotSetUp);
    }
    let dir = work.folder("copy")?;
    let staged = stage::stage(smb_db, &dir, now);
    let mut first_error = None;
    let due = |t: &&Target| which == Which::All || t.backup_due(now);
    for target in state.targets.iter().filter(due) {
        let result = match &staged {
            Ok(_) => access(&target.location).and_then(|a| a.open()?.backup(&dir)),
            Err(e) => Err(e.clone()),
        };
        let damaged = staged.as_ref().map(Manifest::damaged).unwrap_or_default();
        let error = match &result {
            Err(e) => Some(e.to_string()),
            Ok(_) if !damaged.is_empty() => {
                Some(BackupError::Damaged(damaged.join(", ")).to_string())
            }
            Ok(_) => None,
        };
        record(smb_db, &target.location, |t| {
            if result.is_ok() {
                t.last_backup = Some(now);
            }
            t.backup_error = error;
        })?;
        if let Err(e) = result {
            first_error.get_or_insert(e);
        }
    }
    let manifest = staged?;
    if let Some(e) = first_error {
        return Err(e);
    }
    let damaged = manifest.damaged();
    if damaged.is_empty() {
        Ok(manifest)
    } else {
        Err(BackupError::Damaged(damaged.join(", ")))
    }
}

/// Fetch the newest backup of one copy and check everything in it.
fn test_one(target: &Target, access: &Access, dir: &Path) -> Result<()> {
    let repo = access.open()?;
    repo.check()?;
    let newest = repo
        .list()?
        .into_iter()
        .next()
        .ok_or(BackupError::NoBackups)?;
    repo.restore(&newest.id, dir)?;
    let manifest = stage::verify(dir)?;
    // A good but old backup means the newer ones are gone.
    if target
        .last_backup
        .is_some_and(|t| t - manifest.created > TimeDelta::minutes(1))
    {
        return Err(BackupError::BadCopy("the newest backup is missing".into()));
    }
    Ok(())
}

/// Restore the newest backup of every copy into a work folder and check it.
/// The live data is not touched.
pub fn run_test(
    smb_db: &Path,
    which: Which,
    access: AccessFor<'_>,
    now: DateTime<Utc>,
) -> Result<()> {
    let work = Work::begin(smb_db)?;
    let state = BackupState::load(&path_for(smb_db))?;
    if state.targets.is_empty() {
        return Err(BackupError::NotSetUp);
    }
    let mut first_error = None;
    let due = |t: &&Target| which == Which::All || t.test_due(now);
    for (i, target) in state.targets.iter().filter(due).enumerate() {
        let dir = work.folder(&format!("test{i}"))?;
        let result = access(&target.location).and_then(|a| test_one(target, &a, &dir));
        record(smb_db, &target.location, |t| {
            if result.is_ok() {
                t.last_test = Some(now);
            }
            t.test_error = result.as_ref().err().map(ToString::to_string);
        })?;
        if let Err(e) = result {
            first_error.get_or_insert(e);
        }
        std::fs::remove_dir_all(&dir)?;
    }
    first_error.map_or(Ok(()), Err)
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Restored {
    pub title: String,
    pub demo: bool,
    /// When the restored backup was made.
    pub created: DateTime<Utc>,
    pub files: usize,
    /// The data as it was before the restore. `None` if there was none.
    pub safety_copy: Option<PathBuf>,
    /// Data on this PC that the backup does not contain; left as it was.
    pub untouched: Vec<String>,
}

/// `x.db-wal` for `x.db`.
fn side_file(db: &Path, suffix: &str) -> PathBuf {
    let mut name = db.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// Whether another program, or this one, has the file open. Only Windows can
/// tell.
#[cfg(windows)]
fn in_use(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound)
}

#[cfg(not(windows))]
fn in_use(_path: &Path) -> bool {
    false
}

/// Put `from` in the place of `live`. On Windows this fails while a program
/// has the file open.
fn replace(from: &Path, live: &Path) -> Result<()> {
    if let Some(parent) = live.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let incoming = side_file(live, ".restoring");
    std::fs::copy(from, &incoming)?;
    // The old write-ahead log must not be applied to the new database.
    for suffix in ["-wal", "-shm", "-journal"] {
        match std::fs::remove_file(side_file(live, suffix)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                let _ = std::fs::remove_file(&incoming);
                return Err(e.into());
            }
            _ => {}
        }
    }
    std::fs::rename(&incoming, live).map_err(|e| {
        let _ = std::fs::remove_file(&incoming);
        e.into()
    })
}

/// Replace the live files with the checked copy in `dir`. `written` lists
/// what was replaced, also when a later file fails.
fn write_live(
    smb_db: &Path,
    dir: &Path,
    manifest: &Manifest,
    written: &mut Vec<String>,
) -> Result<()> {
    for entry in &manifest.files {
        let live = layout::live_path(smb_db, &entry.logical)
            .ok_or_else(|| BackupError::BadCopy(entry.logical.clone()))?;
        let from = dir.join(&entry.logical);
        if live == smb_db {
            // A program still open on the old data must notice, see
            // `raise_revision`. An unreadable old database has no counter.
            let old = db::db_revision(&live).unwrap_or(0);
            db::raise_revision(&from, old)?;
        }
        written.push(entry.logical.clone());
        replace(&from, &live)?;
    }
    Ok(())
}

/// Undo a restore that failed half way.
fn roll_back(smb_db: &Path, safety: Option<&Path>, written: &[String]) -> Result<()> {
    for logical in written {
        let Some(live) = layout::live_path(smb_db, logical) else {
            continue;
        };
        match safety.map(|s| s.join(logical)).filter(|s| s.is_file()) {
            Some(old) => replace(&old, &live)?,
            None if live.is_file() => std::fs::remove_file(&live)?,
            None => {}
        }
    }
    Ok(())
}

/// Replace the company's data with a backup. The backup is fetched and
/// checked first, the present data is copied to a safety folder, and if
/// anything fails after that the present data is put back.
pub fn restore(
    smb_db: &Path,
    access: &Access,
    snapshot: &Snapshot,
    now: DateTime<Utc>,
) -> Result<Restored> {
    let work = Work::begin(smb_db)?;
    let dir = work.folder("restore")?;
    access.open()?.restore(&snapshot.id, &dir)?;
    let manifest = stage::verify(&dir)?;

    let present = layout::present(smb_db)?;
    if let Some(item) = present.iter().find(|i| in_use(&i.live)) {
        return Err(BackupError::InUse(item.logical.clone()));
    }
    let safety_copy = if present.is_empty() {
        None
    } else {
        let name = format!("before-restore-{}", now.format("%Y%m%d-%H%M%S"));
        let safety = smb_db.with_file_name(name);
        std::fs::create_dir_all(&safety)?;
        if smb_db.is_file() {
            stage::stage(smb_db, &safety, now)?;
        } else {
            for item in &present {
                let copy = safety.join(&item.logical);
                if let Some(parent) = copy.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                for suffix in ["", "-wal"] {
                    let from = side_file(&item.live, suffix);
                    if from.is_file() {
                        std::fs::copy(from, side_file(&copy, suffix))?;
                    }
                }
            }
        }
        Some(safety)
    };

    let mut written = Vec::new();
    if let Err(e) = write_live(smb_db, &dir, &manifest, &mut written) {
        return Err(match roll_back(smb_db, safety_copy.as_deref(), &written) {
            Ok(()) => BackupError::RolledBack(e.to_string()),
            Err(undo) => BackupError::HalfRestored {
                why: format!("{e}; {undo}"),
                safety: safety_copy
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
            },
        });
    }
    Ok(Restored {
        untouched: present
            .into_iter()
            .map(|i| i.logical)
            .filter(|l| !written.contains(l))
            .collect(),
        title: manifest.title,
        demo: manifest.demo,
        created: manifest.created,
        files: written.len(),
        safety_copy,
    })
}
