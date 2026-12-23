//! `smbcraft-mcp backup ...`: the same jobs as the Backup page, for the
//! Windows Task Scheduler and for a PC without a window. Handled before the
//! database is opened, so a restore also works when it is damaged.
//!
//! Setup stays on the page: it shows the recovery key, which does not belong
//! in a terminal log.

use clap::Subcommand;
use serde_json::{json, Value};
use smbcraft_backup::job::{self, Which};
use smbcraft_backup::BackupError;
use smbcraft_core::backup_state::{path_for, BackupState, Place, Target};
use std::path::Path;

#[derive(Subcommand, Debug)]
pub enum BackupAction {
    /// Where the backups are, when they were made and tested, what is wrong
    Status,
    /// Back up to every copy that is set up, and test those that are due
    Run {
        /// Only copies whose last backup or test is too old
        #[arg(long, default_value_t = false)]
        due: bool,
    },
    /// Restore the newest backup of every copy into a work folder and check it
    Test,
    /// Backups of one copy, newest first
    List {
        /// Use the off-site server instead of the second device
        #[arg(long, default_value_t = false)]
        off_site: bool,
    },
    /// Replace the data of SMBCraft and all crafts with a backup
    Restore {
        /// Id from `backup list`, or "latest"
        id: String,
        #[arg(long, default_value_t = false)]
        off_site: bool,
        /// Required: the present data is replaced (a copy is kept)
        #[arg(long, default_value_t = false)]
        yes: bool,
    },
}

fn target(smb_db: &Path, off_site: bool) -> Result<Target, BackupError> {
    let place = if off_site {
        Place::OffSite
    } else {
        Place::SecondDevice
    };
    BackupState::load(&path_for(smb_db))?
        .targets
        .into_iter()
        .find(|t| t.place == place)
        .ok_or(BackupError::NotSetUp)
}

/// Run one action. The JSON is what the caller prints.
pub fn run(smb_db: &Path, action: &BackupAction) -> Result<Value, BackupError> {
    let now = chrono::Utc::now();
    let access = |location: &str| job::stored_access(smb_db, location);
    match action {
        BackupAction::Status => {
            let state = BackupState::load(&path_for(smb_db))?;
            Ok(state.report(now))
        }
        BackupAction::Run { due } => {
            let which = if *due { Which::Due } else { Which::All };
            let backup = job::run_backup(smb_db, which, &access, now);
            // Test what is there also when one of the copies failed.
            let test = job::run_test(smb_db, Which::Due, &access, now);
            let manifest = backup?;
            test?;
            Ok(json!({ "company": manifest.title, "files": manifest.files.len() }))
        }
        BackupAction::Test => {
            job::run_test(smb_db, Which::All, &access, now)?;
            Ok(json!({ "tested": true }))
        }
        BackupAction::List { off_site } => {
            let target = target(smb_db, *off_site)?;
            let list = access(&target.location)?.open()?.list()?;
            Ok(json!({ "location": target.location, "backups": list }))
        }
        BackupAction::Restore { id, off_site, yes } => {
            if !yes {
                return Err(BackupError::BadTarget(
                    "This replaces the data of SMBCraft and all crafts. Add --yes to do it.",
                ));
            }
            let access = access(&target(smb_db, *off_site)?.location)?;
            let list = access.open()?.list()?;
            let chosen = list
                .iter()
                .find(|s| id == "latest" || s.id == *id)
                .ok_or(BackupError::NoBackups)?;
            let restored = job::restore(smb_db, &access, chosen, now)?;
            Ok(json!({ "restored": restored }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restore_needs_yes_and_nothing_runs_without_a_setup() {
        let db = std::env::temp_dir()
            .join("smb_no_backup")
            .join("smbcraft.db");
        let restore = |yes| BackupAction::Restore {
            id: "latest".into(),
            off_site: false,
            yes,
        };
        assert!(matches!(
            run(&db, &restore(false)),
            Err(BackupError::BadTarget(_))
        ));
        assert!(matches!(
            run(&db, &restore(true)),
            Err(BackupError::NotSetUp)
        ));
        let status = run(&db, &BackupAction::Status).unwrap_or_default();
        assert_eq!(status["backup_ok"], false);
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join("smb_no_backup"));
    }
}
