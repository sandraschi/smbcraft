//! Backup of SMBCraft and every embedded craft: consistent copies of all
//! databases, stored encrypted in two places, tested by restoring them.
//!
//! When a backup is due and what is wrong is decided in
//! [`smbcraft_core::backup_state`]; this crate does the work.
#![forbid(unsafe_code)]

pub mod job;
pub mod key;
pub mod layout;
pub mod repo;
pub mod stage;

#[cfg(test)]
mod server_tests;
#[cfg(test)]
mod tests;

use smbcraft_core::error::SmbError;

pub type Result<T> = std::result::Result<T, BackupError>;

/// Messages are shown to the user and written to `backup.json`: they never
/// contain a key or password.
#[derive(Debug, Clone, thiserror::Error)]
pub enum BackupError {
    #[error("There is no data to back up yet.")]
    NothingToBackUp,
    #[error("No backup is set up.")]
    NotSetUp,
    #[error("The recovery key is not on this PC. Enter it again on the Backup page.")]
    NoKey,
    #[error("The recovery key does not fit this backup.")]
    WrongKey,
    #[error("{0} cannot be reached. Is the drive plugged in?")]
    NotReachable(String),
    #[error(
        "{0} cannot be reached. Check the address, the connection and the certificate of the server."
    )]
    NoServer(String),
    #[error("The server refused the user name or password.")]
    SignIn,
    #[error(
        "There is no backup in {0}. Check the drive or address, and the user name and password."
    )]
    NoRepository(String),
    #[error("{0} contains other files. Choose an empty or new folder.")]
    FolderNotEmpty(String),
    #[error("There are no SMBCraft backups in this place.")]
    NoBackups,
    #[error("{0}")]
    BadTarget(&'static str),
    #[error("Another backup, test or restore is running.")]
    AlreadyRunning,
    #[error("{0} is locked by another program.")]
    Busy(String),
    #[error("{0} is open in another program. Close it and try again. Nothing was changed.")]
    InUse(String),
    #[error("Backed up, but this data is damaged: {0}.")]
    Damaged(String),
    #[error("The backup is not usable: {0}.")]
    BadCopy(String),
    #[error("The restore failed and your data is as it was before: {0}")]
    RolledBack(String),
    #[error("The restore stopped half way: {why}. Your earlier data is in {safety}.")]
    HalfRestored { why: String, safety: String },
    #[error("{0}")]
    Repository(String),
    #[error("The credential store cannot be used: {0}")]
    Credentials(String),
    #[error("{0}")]
    Io(String),
}

impl From<std::io::Error> for BackupError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

impl From<SmbError> for BackupError {
    fn from(e: SmbError) -> Self {
        Self::Io(e.to_string())
    }
}
