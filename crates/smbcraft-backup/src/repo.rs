//! One encrypted repository in the restic format, in a folder or on a restic
//! REST server. `restic` and LifeboatCraft can open it with the recovery key.
//!
//! Nothing here deletes a backup. Equal blocks are stored once, so a daily
//! copy adds little.

use crate::key::Login;
use crate::{BackupError, Result};
use chrono::{DateTime, Utc};
use rustic_backend::{BackendOptions, LocalBackend};
use rustic_core::repofile::SnapshotFile;
use rustic_core::{
    BackupOptions, CheckOptions, ConfigOptions, Credentials, IndexedFullStatus, KeyOptions,
    LocalDestination, LsOptions, PathList, Repository, RepositoryBackends, RepositoryOptions,
    RestoreOptions, RusticError, SnapshotOptions,
};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Marks our snapshots in a repository that holds others too.
const LABEL: &str = "smbcraft";
/// Folder name inside every snapshot, the same on every PC.
const ROOT: &str = "smbcraft";
/// Longest part of a library message shown to the user.
const MAX_MESSAGE: usize = 300;

/// What is needed to open a repository.
#[derive(Clone)]
pub struct Access {
    /// Folder, or `https://` address of a restic REST server.
    pub location: String,
    pub login: Option<Login>,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Snapshot {
    pub id: String,
    pub time: DateTime<Utc>,
}

/// When a snapshot was made. In full precision: two backups in one second must
/// still have an order, or "the newest" could be the older one.
fn taken(snapshot: &SnapshotFile) -> DateTime<Utc> {
    let at = snapshot.time.timestamp();
    DateTime::from_timestamp_nanos(i64::try_from(at.as_nanosecond()).unwrap_or_default())
}

pub struct Repo {
    inner: Repository<IndexedFullStatus>,
    access: Access,
}

pub fn is_server(location: &str) -> bool {
    location.starts_with("https://") || location.starts_with("http://")
}

/// Percent-encode a user name or password for use inside an address.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

impl Access {
    fn failed(&self, e: &RusticError) -> BackupError {
        let mut text = e.display_log();
        if is_server(&self.location) {
            if text.contains("401 Unauthorized") {
                return BackupError::SignIn;
            }
            if text.contains("client error (Connect)") {
                return BackupError::NoServer(self.location.clone());
            }
        }
        let mut secrets = vec![self.key.clone()];
        if let Some(login) = &self.login {
            secrets.extend([encode(&login.password), login.password.clone()]);
        }
        for secret in secrets.iter().filter(|s| !s.is_empty()) {
            text = text.replace(secret.as_str(), "***");
        }
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        BackupError::Repository(text.chars().take(MAX_MESSAGE).collect())
    }

    fn backends(&self) -> Result<RepositoryBackends> {
        if !is_server(&self.location) {
            let folder = self.location.replace('\\', "/");
            let backend = LocalBackend::new(folder, Vec::<(String, String)>::new())
                .map_err(|e| self.failed(&e))?;
            return Ok(RepositoryBackends::new(Arc::new(backend), None));
        }
        let mut address = self.location.clone();
        if let (Some(login), Some((scheme, rest))) = (&self.login, self.location.split_once("://"))
        {
            address = format!(
                "{scheme}://{}:{}@{rest}",
                encode(&login.user),
                encode(&login.password)
            );
        }
        let mut options = BackendOptions::default();
        options.repository = Some(format!("rest:{address}"));
        options.to_backends().map_err(|e| self.failed(&e))
    }

    fn open_with(&self, create: bool) -> Result<Repo> {
        let folder = (!is_server(&self.location)).then(|| Path::new(&self.location));
        if let Some(folder) = folder.filter(|f| !f.is_dir()) {
            if !create {
                return Err(BackupError::NotReachable(self.location.clone()));
            }
            std::fs::create_dir_all(folder)?;
        }
        let mut options = RepositoryOptions::default();
        // Without a local cache a restore test reads the copy itself.
        options.no_cache = true;
        let repo = Repository::new(&options, &self.backends()?).map_err(|e| self.failed(&e))?;
        let credentials = Credentials::password(&self.key);
        if repo.config_id().map_err(|e| self.failed(&e))?.is_none() {
            if !create {
                return Err(BackupError::NoRepository(self.location.clone()));
            }
            // A folder with other files in it was probably picked by mistake.
            if let Some(folder) = folder {
                if std::fs::read_dir(folder)?.next().is_some() {
                    return Err(BackupError::FolderNotEmpty(self.location.clone()));
                }
            }
            let new = Repository::new(&options, &self.backends()?).map_err(|e| self.failed(&e))?;
            new.init(
                &credentials,
                &KeyOptions::default(),
                &ConfigOptions::default(),
            )
            .map_err(|e| self.failed(&e))?;
        }
        let open = repo.open(&credentials).map_err(|e| {
            if e.is_incorrect_password() {
                BackupError::WrongKey
            } else {
                self.failed(&e)
            }
        })?;
        Ok(Repo {
            inner: open.to_indexed().map_err(|e| self.failed(&e))?,
            access: self.clone(),
        })
    }

    /// Open the repository, creating it in an empty place. For setup only.
    pub fn open_or_create(&self) -> Result<Repo> {
        self.open_with(true)
    }

    /// Open an existing repository. A missing one is an error: the drive may
    /// be unplugged, or another one may have its letter.
    pub fn open(&self) -> Result<Repo> {
        self.open_with(false)
    }
}

impl Repo {
    /// Store everything in `dir` as a new snapshot.
    pub fn backup(&self, dir: &Path) -> Result<Snapshot> {
        let failed = |e: Box<RusticError>| self.access.failed(&e);
        let snapshot = SnapshotOptions::default()
            .label(LABEL.to_string())
            .to_snapshot()
            .map_err(failed)?;
        let source = PathList::from_string(&dir.to_string_lossy()).map_err(failed)?;
        let options = BackupOptions::default().as_path(PathBuf::from(ROOT));
        let saved = self
            .inner
            .backup(&options, &source, snapshot)
            .map_err(failed)?;
        Ok(Snapshot {
            id: saved.id.to_string(),
            time: taken(&saved),
        })
    }

    /// Our snapshots, newest first.
    pub fn list(&self) -> Result<Vec<Snapshot>> {
        let mut all: Vec<Snapshot> = self
            .inner
            .get_all_snapshots()
            .map_err(|e| self.access.failed(&e))?
            .iter()
            .filter(|s| s.label == LABEL)
            .map(|s| Snapshot {
                id: s.id.to_string(),
                time: taken(s),
            })
            .collect();
        all.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| b.id.cmp(&a.id)));
        Ok(all)
    }

    /// Write the files of a snapshot into the empty folder `dest`.
    pub fn restore(&self, id: &str, dest: &Path) -> Result<()> {
        let failed = |e: Box<RusticError>| self.access.failed(&e);
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(BackupError::Repository("not a backup id".into()));
        }
        let path = format!("{id}:{ROOT}");
        let node = self
            .inner
            .node_from_snapshot_path(&path, |_| true)
            .map_err(failed)?;
        let mut target = dest.to_string_lossy().replace('\\', "/");
        target.push('/');
        let target = LocalDestination::new(&target, true, !node.is_dir()).map_err(failed)?;
        let mut listing = LsOptions::default();
        listing.recursive = true;
        let options = RestoreOptions::default();
        let plan = self
            .inner
            .prepare_restore(
                &options,
                self.inner.ls(&node, &listing).map_err(failed)?,
                &target,
                false,
            )
            .map_err(failed)?;
        // The library panics on a data file it cannot decrypt. That is a damaged
        // copy, and the job must live on to record it.
        catch_unwind(AssertUnwindSafe(|| {
            self.inner
                .restore(plan, &options, self.inner.ls(&node, &listing)?, &target)
        }))
        .map_err(|_| BackupError::BadCopy("a file in it is damaged".into()))?
        .map_err(failed)
    }

    /// Check the structure of the whole repository.
    pub fn check(&self) -> Result<()> {
        self.inner
            .check(CheckOptions::default())
            .map_err(|e| self.access.failed(&e))?
            .is_ok()
            .map_err(|_| BackupError::BadCopy("files in it are damaged or missing".into()))
    }
}
