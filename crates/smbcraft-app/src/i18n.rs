//! Interface translations through craft-i18n (storytold/craft-libs).
//!
//! English is the key. `build.rs` embeds the catalogs: from a craft-i18n
//! checkout when `CRAFT_I18N_DIR` is set, otherwise from this repository's
//! pre-cutover `i18n/<locale>.tsv`. A missing translation shows in English.

use std::sync::LazyLock;

include!(concat!(env!("OUT_DIR"), "/craft_i18n.rs"));

/// Languages the interface is ready for, besides English.
pub const OFFERED: &[&str] = &["de"];

pub static I18N: LazyLock<craft_i18n::I18n> = LazyLock::new(|| {
    let (i18n, problems) = craft_i18n::I18n::new(CRAFT_I18N, OFFERED);
    for p in problems {
        eprintln!("translation catalog: {p}");
    }
    i18n
});

/// Translate `source` (English) into `code` (`"en"` returns it unchanged).
pub fn t(code: &str, source: &'static str) -> &'static str {
    if code == "en" {
        return source;
    }
    match I18N.from_code(code) {
        Some(lang) => I18N.t(lang, source),
        None => source,
    }
}

/// Translate a stable id into `code`, falling back to the English label.
///
/// The label is the same text `en.tsv` holds for the id; it is the fallback for a
/// locale whose catalog has no row yet, which is every locale during the migration.
pub fn tid(code: &str, id: &str, label: &'static str) -> &'static str {
    match I18N.from_code(code) {
        Some(lang) => I18N.tid(lang, id, label),
        None => label,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalogs_parse_cleanly() {
        assert!(I18N.check_all().is_empty(), "{:?}", I18N.check_all());
    }

    #[test]
    fn german_comes_from_the_catalog_and_unknown_text_stays_english() {
        assert_eq!(t("de", "Invoices"), "Rechnungen");
        assert_eq!(t("en", "Invoices"), "Invoices");
        assert_eq!(t("de", "No such string 123"), "No such string 123");
        assert_eq!(t("xx", "Invoices"), "Invoices");
    }
}
