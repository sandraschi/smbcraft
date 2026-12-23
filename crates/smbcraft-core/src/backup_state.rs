//! What is known about the company's backups: where they go, when each copy
//! was last written and last tested, and what is wrong. The dashboard, the CLI
//! and the MCP server read it here; the `smbcraft-backup` crate does the work.
//!
//! A backup counts only after a restore test passed on it.

use crate::error::SmbError;
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A new backup is made after this many hours, and is late after twice that.
const BACKUP_EVERY_HOURS: i64 = 24;
const BACKUP_LATE_HOURS: i64 = 48;
/// A copy is tested after this many days, and the test is late a day later.
const TEST_EVERY_DAYS: i64 = 7;
const TEST_LATE_DAYS: i64 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// A USB drive or a network storage in the office.
    SecondDevice,
    /// A server somewhere else.
    OffSite,
}

impl Place {
    /// English name, also the key for translation.
    pub fn text(self) -> &'static str {
        match self {
            Self::SecondDevice => "Second device",
            Self::OffSite => "Off-site server",
        }
    }
}

/// One copy of the backup. Passwords and the recovery key are not in here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub place: Place,
    /// Folder or server address.
    pub location: String,
    #[serde(default)]
    pub last_backup: Option<DateTime<Utc>>,
    /// Why the latest attempt failed; `None` when it succeeded.
    #[serde(default)]
    pub backup_error: Option<String>,
    #[serde(default)]
    pub last_test: Option<DateTime<Utc>>,
    #[serde(default)]
    pub test_error: Option<String>,
}

impl Target {
    pub fn new(place: Place, location: impl Into<String>) -> Self {
        Self {
            place,
            location: location.into(),
            last_backup: None,
            backup_error: None,
            last_test: None,
            test_error: None,
        }
    }

    pub fn backup_due(&self, now: DateTime<Utc>) -> bool {
        older(self.last_backup, now, TimeDelta::hours(BACKUP_EVERY_HOURS))
    }

    pub fn test_due(&self, now: DateTime<Utc>) -> bool {
        self.last_backup.is_some() && older(self.last_test, now, TimeDelta::days(TEST_EVERY_DAYS))
    }

    fn problem(&self, now: DateTime<Utc>) -> Option<ProblemKind> {
        if self.backup_error.is_some() {
            Some(ProblemKind::BackupFailed)
        } else if older(self.last_backup, now, TimeDelta::hours(BACKUP_LATE_HOURS)) {
            Some(ProblemKind::BackupLate)
        } else if self.test_error.is_some() {
            Some(ProblemKind::TestFailed)
        } else if older(self.last_test, now, TimeDelta::days(TEST_LATE_DAYS)) {
            Some(ProblemKind::NotTested)
        } else {
            None
        }
    }
}

/// Never, or longer ago than `limit`. A time in the future (the clock was set
/// back) counts as too old, so a wrong clock cannot stop the backups.
fn older(at: Option<DateTime<Utc>>, now: DateTime<Utc>, limit: TimeDelta) -> bool {
    at.is_none_or(|t| now - t >= limit || t - now > TimeDelta::hours(1))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProblemKind {
    /// `backup.json` cannot be read.
    StateUnreadable,
    NotSetUp,
    NoSecondDevice,
    NoOffSite,
    KeyNotConfirmed,
    BackupFailed,
    BackupLate,
    TestFailed,
    NotTested,
}

impl ProblemKind {
    /// Complete English text, also the key for translation.
    pub fn text(self) -> &'static str {
        match self {
            Self::StateUnreadable => "The backup settings cannot be read. No backup is made.",
            Self::NotSetUp => "There is no backup of your data. Set it up now.",
            Self::NoSecondDevice => "No backup on a second device yet.",
            Self::NoOffSite => "No backup outside your premises yet.",
            Self::KeyNotConfirmed => "The recovery key is not confirmed yet.",
            Self::BackupFailed => "The last backup failed.",
            Self::BackupLate => "The last backup is more than two days old.",
            Self::TestFailed => "The restore test failed. This backup may not be usable.",
            Self::NotTested => "The restore test is missing or more than a week old.",
        }
    }

    /// The problem a message of [`Self::text`] stands for.
    pub fn from_text(text: &str) -> Option<Self> {
        [
            Self::StateUnreadable,
            Self::NotSetUp,
            Self::NoSecondDevice,
            Self::NoOffSite,
            Self::KeyNotConfirmed,
            Self::BackupFailed,
            Self::BackupLate,
            Self::TestFailed,
            Self::NotTested,
        ]
        .into_iter()
        .find(|kind| kind.text() == text)
    }

    /// Whether the data could be lost today, as opposed to setup left to do.
    pub fn urgent(self) -> bool {
        !matches!(self, Self::NoSecondDevice | Self::NoOffSite)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub kind: ProblemKind,
    /// The copy concerned, if it is about one.
    pub place: Option<Place>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupState {
    #[serde(default)]
    pub targets: Vec<Target>,
    /// The owner has typed the recovery key back from the printed sheet.
    #[serde(default)]
    pub key_confirmed: bool,
}

/// `backup.json` next to SMBCraft's database.
pub fn path_for(smb_db: &Path) -> PathBuf {
    smb_db.with_file_name("backup.json")
}

impl BackupState {
    /// A missing file is an empty state; an unreadable one is an error, so it
    /// is never mistaken for "not set up" and overwritten.
    pub fn load(path: &Path) -> Result<Self, SmbError> {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                serde_json::from_str(&text).map_err(|e| SmbError::Serialization(e.to_string()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(SmbError::Io(e.to_string())),
        }
    }

    /// Written to a temporary file first, so a crash leaves the old state.
    pub fn save(&self, path: &Path) -> Result<(), SmbError> {
        let io = |e: std::io::Error| SmbError::Io(e.to_string());
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| SmbError::Serialization(e.to_string()))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(io)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text).map_err(io)?;
        std::fs::rename(&tmp, path).map_err(io)
    }

    pub fn backup_due(&self, now: DateTime<Utc>) -> bool {
        self.targets.iter().any(|t| t.backup_due(now))
    }

    pub fn test_due(&self, now: DateTime<Utc>) -> bool {
        self.targets.iter().any(|t| t.test_due(now))
    }

    /// Everything that is wrong, worst first.
    pub fn problems(&self, now: DateTime<Utc>) -> Vec<Problem> {
        let general = |kind| Problem { kind, place: None };
        if self.targets.is_empty() {
            return vec![general(ProblemKind::NotSetUp)];
        }
        let mut out: Vec<Problem> = self
            .targets
            .iter()
            .filter_map(|t| {
                t.problem(now).map(|kind| Problem {
                    kind,
                    place: Some(t.place),
                })
            })
            .collect();
        if !self.key_confirmed {
            out.push(general(ProblemKind::KeyNotConfirmed));
        }
        for (place, kind) in [
            (Place::SecondDevice, ProblemKind::NoSecondDevice),
            (Place::OffSite, ProblemKind::NoOffSite),
        ] {
            if self.targets.iter().all(|t| t.place != place) {
                out.push(general(kind));
            }
        }
        out
    }

    /// The state for the CLI and the MCP server.
    pub fn report(&self, now: DateTime<Utc>) -> serde_json::Value {
        let problems: Vec<_> = self
            .problems(now)
            .iter()
            .map(|p| {
                serde_json::json!({ "kind": p.kind, "place": p.place, "message": p.kind.text() })
            })
            .collect();
        serde_json::json!({
            "backup_ok": problems.is_empty(),
            "problems": problems,
            "key_confirmed": self.key_confirmed,
            "copies": self.targets,
        })
    }

    /// "Backup OK": both copies are recent and passed their restore test, and
    /// the recovery key is on paper.
    pub fn ok(&self, now: DateTime<Utc>) -> bool {
        self.problems(now).is_empty()
    }
}

/// The problems of the backup next to `smb_db`.
pub fn problems_for(smb_db: &Path, now: DateTime<Utc>) -> Vec<Problem> {
    match BackupState::load(&path_for(smb_db)) {
        Ok(state) => state.problems(now),
        Err(_) => vec![Problem {
            kind: ProblemKind::StateUnreadable,
            place: None,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default()
    }

    fn healthy() -> BackupState {
        let an_hour_ago = Some(now() - TimeDelta::hours(1));
        let target = |place, location: &str| Target {
            last_backup: an_hour_ago,
            last_test: an_hour_ago,
            ..Target::new(place, location)
        };
        BackupState {
            targets: vec![
                target(Place::SecondDevice, "E:/backup"),
                target(Place::OffSite, "https://backup.example/"),
            ],
            key_confirmed: true,
        }
    }

    fn kinds(state: &BackupState) -> Vec<ProblemKind> {
        state.problems(now()).into_iter().map(|p| p.kind).collect()
    }

    #[test]
    fn only_two_recent_and_tested_copies_with_a_confirmed_key_are_ok() {
        assert!(healthy().ok(now()));
        assert_eq!(kinds(&BackupState::default()), [ProblemKind::NotSetUp]);

        let mut state = healthy();
        state.targets[0].last_test = None;
        assert_eq!(kinds(&state), [ProblemKind::NotTested]);

        let mut state = healthy();
        state.targets[1].last_backup = Some(now() - TimeDelta::days(3));
        assert_eq!(kinds(&state), [ProblemKind::BackupLate]);

        let mut state = healthy();
        state.targets[1].backup_error = Some("unplugged".into());
        assert_eq!(kinds(&state), [ProblemKind::BackupFailed]);

        let mut state = healthy();
        state.targets[0].test_error = Some("wrong checksum".into());
        assert_eq!(kinds(&state), [ProblemKind::TestFailed]);

        let mut state = healthy();
        state.key_confirmed = false;
        state.targets.pop();
        assert_eq!(
            kinds(&state),
            [ProblemKind::KeyNotConfirmed, ProblemKind::NoOffSite]
        );
    }

    #[test]
    fn a_clock_that_was_set_back_does_not_stop_the_backups() {
        let mut state = healthy();
        state.targets[0].last_backup = Some(now() + TimeDelta::days(400));
        assert!(state.backup_due(now()));
        assert!(!state.ok(now()));
    }

    #[test]
    fn damaged_settings_are_reported_and_not_taken_for_a_missing_setup() -> Result<(), SmbError> {
        let dir = std::env::temp_dir().join(format!("smb_bs_{}", uuid::Uuid::new_v4().simple()));
        let db = dir.join("smbcraft.db");
        healthy().save(&path_for(&db))?;
        assert_eq!(BackupState::load(&path_for(&db))?, healthy());

        std::fs::write(path_for(&db), "{ damaged").map_err(|e| SmbError::Io(e.to_string()))?;
        assert_eq!(
            problems_for(&db, now())[0].kind,
            ProblemKind::StateUnreadable
        );
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
