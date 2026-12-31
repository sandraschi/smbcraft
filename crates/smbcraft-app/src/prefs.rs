//! UI preferences (skin, layout, language, zoom, split pane) stored as JSON
//! next to the database, e.g. `smbcraft.db` -> `smbcraft.ui.json`.
//! A missing or unreadable file falls back to defaults.

use crate::context::{AppLocale, Page};
use crate::ui::theme::Skin;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Layout {
    /// Collapsible craft tree on the left.
    #[default]
    Sidebar,
    /// Crafts as a tab row, pages as a second row.
    Tabs,
    /// Compact monogram rail with page tabs above the content.
    Rail,
    /// Sidebar plus two pages side by side.
    Split,
}

impl Layout {
    pub const ALL: [Layout; 4] = [Layout::Sidebar, Layout::Tabs, Layout::Rail, Layout::Split];

    pub fn label(self) -> &'static str {
        match self {
            Layout::Sidebar => "Sidebar",
            Layout::Tabs => "Tabs",
            Layout::Rail => "Rail",
            Layout::Split => "Split",
        }
    }

    pub fn next(self) -> Layout {
        let i = Self::ALL.iter().position(|l| *l == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPrefs {
    pub skin: Skin,
    pub layout: Layout,
    pub locale: AppLocale,
    pub zoom: f32,
    pub split: (Page, usize),
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self {
            skin: Skin::default(),
            layout: Layout::default(),
            locale: AppLocale::default(),
            zoom: 1.0,
            split: (Page::Invoices, 1),
        }
    }
}

pub const ZOOM_MIN: f32 = 0.7;
pub const ZOOM_MAX: f32 = 2.0;

pub fn path_for(db: &Path) -> PathBuf {
    db.with_extension("ui.json")
}

pub fn load(path: &Path) -> UiPrefs {
    let mut p: UiPrefs = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if !p.zoom.is_finite() {
        p.zoom = 1.0;
    }
    p.zoom = p.zoom.clamp(ZOOM_MIN, ZOOM_MAX);
    p
}

pub fn save(path: &Path, prefs: &UiPrefs) -> Result<(), String> {
    let json = serde_json::to_string_pretty(prefs).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("smbcraft-prefs-{}-{name}", std::process::id()))
    }

    #[test]
    fn prefs_round_trip_through_disk() {
        let path = tmp("rt.ui.json");
        let p = UiPrefs {
            skin: Skin::Sakura,
            layout: Layout::Rail,
            locale: AppLocale::Deutsch,
            zoom: 1.25,
            split: (Page::Team, 2),
        };
        assert!(save(&path, &p).is_ok());
        assert_eq!(load(&path), p);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn corrupt_or_partial_prefs_fall_back_safely() {
        let path = tmp("bad.ui.json");
        let _ = std::fs::write(&path, "{ not json");
        assert_eq!(load(&path), UiPrefs::default());
        // The name up to 0.5.1.
        let _ = std::fs::write(&path, r#"{"skin":"LcarsStarfleet"}"#);
        assert_eq!(load(&path).skin, Skin::StarshipConsole);
        let _ = std::fs::write(&path, r#"{"skin":"Ember","zoom":99.0}"#);
        let p = load(&path);
        assert_eq!(p.skin, Skin::Ember);
        assert_eq!(p.layout, Layout::default());
        assert!(p.zoom <= ZOOM_MAX);
        let _ = std::fs::remove_file(&path);
        assert_eq!(load(&path), UiPrefs::default());
    }
}
