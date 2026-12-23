//! The recovery key and server passwords. On this PC they are in the Windows
//! Credential Manager; the recovery key is also on the owner's printed sheet.

use crate::{BackupError, Result};
use std::path::Path;

/// 48 hexadecimal digits: 192 random bits.
const KEY_DIGITS: usize = 48;
/// Digits the owner types back from the sheet.
pub const CONFIRM_DIGITS: usize = 8;
#[cfg(windows)]
const SERVICE: &str = "smbcraft-backup";

/// Sign-in for a backup server.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Login {
    pub user: String,
    pub password: String,
}

/// Never print the password.
impl std::fmt::Debug for Login {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Login({})", self.user)
    }
}

/// A new recovery key, in groups of four for writing down.
pub fn new_key() -> String {
    let mut digits = String::new();
    while digits.len() < KEY_DIGITS {
        // The first and last 12 digits of a v4 UUID are all random.
        let id = uuid::Uuid::new_v4().simple().to_string();
        digits.push_str(&id[..12]);
        digits.push_str(&id[20..]);
    }
    group(&digits.to_ascii_uppercase())
}

fn group(digits: &str) -> String {
    let chars: Vec<char> = digits.chars().collect();
    let groups: Vec<String> = chars.chunks(4).map(|c| c.iter().collect()).collect();
    groups.join("-")
}

/// A typed key in its standard form; spaces, dashes and case do not matter.
/// `None` when it cannot be a recovery key.
pub fn normalise(typed: &str) -> Option<String> {
    let digits: String = typed
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| match c {
            // Letters a reader may take a digit for.
            'O' | 'o' => '0',
            'I' | 'i' | 'l' | 'L' => '1',
            c => c.to_ascii_uppercase(),
        })
        .collect();
    (digits.len() == KEY_DIGITS && digits.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| group(&digits))
}

/// Whether `typed` is the end of `key`, as asked for after printing the sheet.
pub fn confirms(key: &str, typed: &str) -> bool {
    let plain = |s: &str| {
        s.chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_uppercase())
            .collect::<String>()
    };
    let typed = plain(typed);
    typed.len() == CONFIRM_DIGITS && plain(key).ends_with(&typed)
}

#[cfg(windows)]
fn entry(name: &str) -> Result<keyring_core::Entry> {
    static STORE: std::sync::OnceLock<std::result::Result<(), String>> = std::sync::OnceLock::new();
    STORE
        .get_or_init(|| {
            // DealCraft's host may have set the same store already.
            let store = windows_native_keyring_store::Store::new().map_err(|e| e.to_string())?;
            keyring_core::set_default_store(store);
            Ok(())
        })
        .clone()
        .map_err(BackupError::Credentials)?;
    keyring_core::Entry::new(SERVICE, name).map_err(|e| BackupError::Credentials(e.to_string()))
}

#[cfg(windows)]
fn write(name: &str, secret: &str) -> Result<()> {
    entry(name)?
        .set_password(secret)
        .map_err(|e| BackupError::Credentials(e.to_string()))
}

#[cfg(windows)]
fn read(name: &str) -> Result<Option<String>> {
    match entry(name)?.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(keyring_core::Error::NoEntry) => Ok(None),
        Err(e) => Err(BackupError::Credentials(e.to_string())),
    }
}

#[cfg(not(windows))]
fn write(_name: &str, _secret: &str) -> Result<()> {
    Err(BackupError::Credentials(
        "storing the recovery key is only built for Windows; set SMBCRAFT_BACKUP_KEY instead"
            .into(),
    ))
}

#[cfg(not(windows))]
fn read(_name: &str) -> Result<Option<String>> {
    Ok(None)
}

fn key_name(smb_db: &Path) -> String {
    let full = std::path::absolute(smb_db).unwrap_or_else(|_| smb_db.to_path_buf());
    format!("recovery-key:{}", full.display())
}

/// Remember the recovery key for the company in `smb_db`.
pub fn store_key(smb_db: &Path, key: &str) -> Result<()> {
    write(&key_name(smb_db), key)
}

/// The recovery key on this PC: `SMBCRAFT_BACKUP_KEY`, else the stored one.
pub fn load_key(smb_db: &Path) -> Result<Option<String>> {
    if let Some(key) = std::env::var("SMBCRAFT_BACKUP_KEY")
        .ok()
        .and_then(|k| normalise(&k))
    {
        return Ok(Some(key));
    }
    read(&key_name(smb_db))
}

/// Remember the sign-in for the server at `location`.
pub fn store_login(location: &str, login: &Login) -> Result<()> {
    write(
        &format!("server:{location}"),
        &format!("{}\n{}", login.user, login.password),
    )
}

pub fn load_login(location: &str) -> Result<Option<Login>> {
    Ok(read(&format!("server:{location}"))?.and_then(|text| {
        let (user, password) = text.split_once('\n')?;
        Some(Login {
            user: user.into(),
            password: password.into(),
        })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_survives_being_typed_from_paper() {
        let key = new_key();
        assert_ne!(key, new_key());
        assert_eq!(normalise(&key).as_ref(), Some(&key));
        let sloppy = key.to_lowercase().replace('-', "  ").replace('0', "o");
        assert_eq!(normalise(&sloppy).as_ref(), Some(&key));
        assert_eq!(normalise(&key[1..]), None);
        assert_eq!(normalise(""), None);
    }

    #[test]
    fn only_the_end_of_the_key_confirms_the_sheet() {
        let key = "1111-2222-3333-4444-5555-6666-7777-8888-9999-AAAA-BBBB-CCCC";
        assert!(confirms(key, "bbbb cccc"));
        assert!(!confirms(key, "cccc"));
        assert!(!confirms(key, ""));
        assert!(!confirms(key, "1111-2222"));
    }
}
