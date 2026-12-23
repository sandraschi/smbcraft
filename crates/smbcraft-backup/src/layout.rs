//! Which files belong to the company's data and where they are on this PC.
//!
//! In a backup every file has a name that does not depend on the PC, such as
//! `billcraft/billcraft.db`, so a backup can be restored on another one.

use smbcraft_core::fleet::{craft_db_dir_for, craft_db_path};
use std::path::{Path, PathBuf};

const SMBCRAFT_DB: &str = "smbcraft/smbcraft.db";
/// ShopCraft keeps several databases in a folder of its own.
const SHOPCRAFT: &str = "shopcraft";

/// Every craft with one database called `<craft>.db`.
const CRAFTS: [&str; 16] = [
    "assetcraft",
    "billcraft",
    "buchcraft",
    "contractcraft",
    "dealcraft",
    "deskcraft",
    "formcraft",
    "gaincraft",
    "helmcraft",
    "hirecraft",
    "moneycraft",
    "spendcraft",
    "stockcraft",
    "taskcraft",
    "teamcraft",
    "wikicraft",
];

/// Files next to a craft's database that cannot be made again: the key that
/// proves ContractCraft's seals, and the users of a shared DealCraft.
const SIDE_FILES: [(&str, &str); 2] = [
    ("contractcraft", "seal.key"),
    ("dealcraft", "dealcraft.users.db"),
];
/// Folders next to a craft's database: DeskCraft's unsent mail.
const SIDE_FOLDERS: [(&str, &str); 1] = [("deskcraft", "outbox")];

/// A file of the company's data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Name inside a backup.
    pub logical: String,
    pub live: PathBuf,
}

/// Whether a name in a backup is a SQLite database.
pub fn is_database(logical: &str) -> bool {
    logical.ends_with(".db")
}

fn craft_db(smb_db: &Path, craft: &str) -> PathBuf {
    let dir = craft_db_dir_for(smb_db);
    if dir.is_none() {
        // The crafts themselves let this variable move their database.
        if let Ok(path) = std::env::var(format!("{}_DB", craft.to_ascii_uppercase())) {
            if !path.trim().is_empty() {
                return PathBuf::from(path);
            }
        }
    }
    craft_db_path(dir.as_deref(), craft, &format!("{craft}.db"))
}

fn shop_dir(smb_db: &Path) -> PathBuf {
    match craft_db_dir_for(smb_db) {
        Some(dir) => dir.join(SHOPCRAFT),
        None => craft_db_path(None, SHOPCRAFT, "")
            .components()
            .collect::<PathBuf>(),
    }
}

/// A plain file name: no folder, no drive, nothing Windows reads differently.
fn plain(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.ends_with(['.', ' '])
        && !name
            .chars()
            .any(|c| c.is_control() || r#"/\:*?"<>|"#.contains(c))
}

/// Where a file of a backup belongs on this PC. `None` for a name that is not
/// part of the known layout: a backup can only write to the crafts' own files.
pub fn live_path(smb_db: &Path, logical: &str) -> Option<PathBuf> {
    if logical == SMBCRAFT_DB {
        return Some(smb_db.to_path_buf());
    }
    let mut parts = logical.split('/');
    let (craft, name, inner) = (parts.next()?, parts.next()?, parts.next());
    if parts.next().is_some() || !plain(name) || !inner.is_none_or(plain) {
        return None;
    }
    if let Some(inner) = inner {
        return SIDE_FOLDERS
            .contains(&(craft, name))
            .then(|| craft_db(smb_db, craft).with_file_name(name).join(inner));
    }
    if craft == SHOPCRAFT {
        return is_database(name).then(|| shop_dir(smb_db).join(name));
    }
    if !CRAFTS.contains(&craft) {
        return None;
    }
    if name.strip_suffix(".db") == Some(craft) {
        return Some(craft_db(smb_db, craft));
    }
    SIDE_FILES
        .contains(&(craft, name))
        .then(|| craft_db(smb_db, craft).with_file_name(name))
}

/// The plain files of a folder; an absent folder has none.
fn files_in(dir: &Path) -> std::io::Result<Vec<String>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

/// Every file of the company's data that exists on this PC.
pub fn present(smb_db: &Path) -> std::io::Result<Vec<Item>> {
    let mut names = vec![SMBCRAFT_DB.to_string()];
    names.extend(CRAFTS.iter().map(|c| format!("{c}/{c}.db")));
    names.extend(SIDE_FILES.iter().map(|(c, f)| format!("{c}/{f}")));
    for file in files_in(&shop_dir(smb_db))? {
        names.push(format!("{SHOPCRAFT}/{file}"));
    }
    for (craft, folder) in SIDE_FOLDERS {
        for file in files_in(&craft_db(smb_db, craft).with_file_name(folder))? {
            names.push(format!("{craft}/{folder}/{file}"));
        }
    }
    Ok(names
        .into_iter()
        .filter_map(|logical| {
            let live = live_path(smb_db, &logical)?;
            live.is_file().then_some(Item { logical, live })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backup_can_only_name_the_crafts_own_files() {
        let db = Path::new("data").join("smbcraft.db");
        for good in [
            "smbcraft/smbcraft.db",
            "billcraft/billcraft.db",
            "shopcraft/retail.db",
            "contractcraft/seal.key",
            "deskcraft/outbox/mail.eml",
        ] {
            let path = live_path(&db, good);
            assert!(path.is_some_and(|p| p.starts_with("data")), "{good}");
        }
        for bad in [
            "",
            "billcraft",
            "billcraft/../smbcraft.db",
            "shopcraft/..",
            "shopcraft/C:evil.db",
            "shopcraft/a\\b.db",
            "shopcraft/run.exe",
            "deskcraft/outbox/..",
            "deskcraft/outbox/a/b",
            "/etc/passwd",
            "C:/Windows/win.ini",
            "unknown/unknown.db",
            "billcraft/seal.key",
        ] {
            assert_eq!(live_path(&db, bad), None, "{bad}");
        }
    }
}
