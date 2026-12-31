//! HireCraft on the craft-biz-ui suite shell: the pipeline board and the
//! candidates table sit in the rail; menus, zoom, skins, language, the Help
//! Center, the command palette, the signals dock and the shared chat dock
//! come from the shell, like in every other back-office craft.
//!
//! The views are drawn by [`HireCraftApp`], the same code SMBCraft embeds.
//! `hirecraft-app --classic` still opens the earlier bookend window.

use crate::HireCraftApp;
use craft_biz::bus::Bus;
use craft_biz_ui::app::{AppMenus, Frame, NavEntry, SuiteApp, Wiring};
use craft_biz_ui::help::{AppInfo, Doc};
use craft_biz_ui::menu::Item;
use craft_biz_ui::Tone;
use eframe::egui::Ui;
use hirecraft_core::tools;
use serde_json::{json, Value};
use std::path::PathBuf;

/// Rail entries: 0 pipeline board, 1 candidates table.
pub const VIEWS: usize = 2;

/// Where each tool is done in the window (craft_biz_ui::coverage).
pub const COVERAGE: &[(&str, &str)] = &[
    ("hire_stats", "figures above the views and the status bar"),
    ("req_create", "File > New requisition / candidate"),
    (
        "req_list",
        "File > New requisition / candidate: requisition list",
    ),
    ("candidate_create", "File > New requisition / candidate"),
    ("candidate_get", "Candidate panel"),
    ("candidate_list", "Pipeline board and Candidates table"),
    ("candidate_advance", "Candidate panel: stage buttons"),
    ("candidate_hire", "Candidate panel: Hire"),
    ("scorecard_add", "Candidate panel: scorecard"),
];

pub struct HireSuite {
    app: HireCraftApp,
    /// Shown when the service runs without a bus of its own.
    bus: Bus,
    last_view: usize,
}

impl HireSuite {
    pub fn new(mut app: HireCraftApp) -> HireSuite {
        app.suite = true;
        let bus = Bus::new(Bus::default_root());
        let last_view = usize::from(!app.show_kanban);
        HireSuite {
            app,
            bus,
            last_view,
        }
    }

    pub fn open(db: PathBuf) -> Result<HireSuite, String> {
        HireCraftApp::open(db).map(HireSuite::new)
    }
}

/// Settings file of the window (zoom, theme, skin, language, layout).
pub fn settings_file() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("hirecraft").join("suite.json")
}

impl SuiteApp for HireSuite {
    fn name(&self) -> &'static str {
        "HireCraft"
    }

    fn id(&self) -> &'static str {
        "hirecraft"
    }

    fn tone(&self) -> Tone {
        Tone::Violet
    }

    fn version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    fn tools(&self) -> Vec<Value> {
        tools::tools()
    }

    fn call(&mut self, tool: &str, args: &Value) -> Result<Value, String> {
        let out = tools::call(&self.app.service, tool, args);
        self.app.refresh();
        out
    }

    fn reload(&mut self) -> Result<(), String> {
        self.app.refresh();
        Ok(())
    }

    fn nav(&self, f: &Frame) -> Vec<NavEntry> {
        vec![
            NavEntry::new("B", f.t("Pipeline-Tafel", "Pipeline board"))
                .view(0)
                .group(f.t("Bewerbungen", "Hiring"))
                .badge(self.app.candidates.len(), Tone::Neutral),
            NavEntry::new("T", f.t("Bewerberliste", "Candidates table")).view(1),
        ]
    }

    fn view(&mut self, ui: &mut Ui, view: usize, f: &mut Frame) {
        if view != self.last_view {
            self.app.show_kanban = view == 0;
        }
        self.app.lang_de = f.lang_de;
        self.app.dark = f.dark;
        self.app.render_body(ui, false);
        let now = usize::from(!self.app.show_kanban);
        if now != view {
            f.goto(now);
        }
        self.last_view = now;
    }

    fn bus(&self) -> &Bus {
        self.app.service.bus().unwrap_or(&self.bus)
    }

    fn wiring(&self) -> Wiring {
        (
            Vec::new(),
            vec![(
                "candidate.hired",
                "ContractCraft: employment contract; TeamCraft: the new employee; AssetCraft: equipment reminder",
            )],
        )
    }

    fn status_info(&self) -> String {
        let s = &self.app.stats;
        let notice = if self.app.notice.is_empty() {
            "Ready"
        } else {
            &self.app.notice
        };
        format!(
            "open reqs {} | candidates {} | hired {} | {notice}",
            s.open_reqs, s.total_candidates, s.hired_count
        )
    }

    fn smoke_tool(&self) -> &'static str {
        "hire_stats"
    }

    fn menus(&self, f: &Frame) -> AppMenus {
        AppMenus {
            file_new: vec![
                Item::action(
                    f.t(
                        "Neue Stelle / neuer Bewerber",
                        "New requisition / candidate",
                    ),
                    "app.forms",
                )
                .checked(self.app.show_forms),
                Item::action(
                    f.t("Northwind-Demo laden", "Load Northwind demo"),
                    "app.demo",
                ),
            ],
            ..AppMenus::default()
        }
    }

    fn menu_action(&mut self, id: &str, _f: &mut Frame) {
        match id {
            "app.forms" => self.app.show_forms = !self.app.show_forms,
            "app.demo" => self.app.load_demo(),
            _ => {}
        }
    }

    fn save(&mut self) -> Result<String, String> {
        Ok("HireCraft stores every change at once.".into())
    }

    fn close(&mut self) {
        self.app.show_forms = false;
        self.app.show_kanban = true;
    }

    fn info(&self) -> AppInfo {
        AppInfo {
            name: self.name().into(),
            version: self.version().into(),
            license: "MIT OR Apache-2.0".into(),
            description:
                "Hiring desk: requisitions, candidates, scorecards and the hire hand-over.".into(),
            repository: "https://github.com/sandraschi/hirecraft".into(),
            ..AppInfo::default()
        }
    }

    fn help_md(&self) -> Option<&'static str> {
        Some(include_str!("../../../HELP.md"))
    }

    fn docs(&self) -> Vec<Doc> {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        vec![
            Doc::embedded(
                "README",
                root.join("README.md"),
                include_str!("../../../README.md"),
            ),
            Doc::embedded(
                "HELP",
                root.join("HELP.md"),
                include_str!("../../../HELP.md"),
            ),
        ]
    }

    /// Shared chat dock (Window > Chat, Ctrl+J) over the hiring tools.
    fn chat(&self) -> bool {
        true
    }

    fn chat_selection(&mut self, view: usize) -> Option<Value> {
        Some(json!({
            "view": if view == 0 { "pipeline_board" } else { "candidates_table" },
            "selected_candidate": self.app.selected,
        }))
    }

    fn chat_confirm_note(&self, tool: &str, _args: &Value) -> Option<String> {
        (craft_biz::mcp::normalize_tool_name(tool) == "candidate_hire").then(|| {
            "Hires the candidate and tells ContractCraft, TeamCraft and AssetCraft. This is not undone from here."
                .to_string()
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use craft_biz_ui::app::Shell;

    fn suite(tag: &str) -> (PathBuf, HireSuite) {
        let dir =
            std::env::temp_dir().join(format!("hirecraft-suite-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let s = HireSuite::open(dir.join("hire.db")).unwrap();
        (dir, s)
    }

    #[test]
    fn every_tool_has_a_place_in_the_window() {
        let (dir, s) = suite("coverage");
        craft_biz_ui::coverage::check(&s.tools(), COVERAGE).unwrap();
        drop(s);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn shell_smoke_passes_and_the_rail_has_both_views() {
        let (dir, s) = suite("smoke");
        assert_eq!(s.nav(&Frame::idle()).len(), VIEWS);
        let mut sh = Shell::new(s, None);
        let v = sh.smoke().unwrap();
        assert!(v.to_string().contains("open_reqs"), "{v}");
        drop(sh);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_tool_call_shows_up_in_the_window_at_once() {
        let (dir, mut s) = suite("call");
        s.call(
            "req_create",
            &json!({"id": "REQ-MOCK", "title": "Mock role", "department": "QA"}),
        )
        .unwrap();
        s.call(
            "candidate_create",
            &json!({"id": "CAND-MOCK", "req_id": "REQ-MOCK", "name": "Joe Mocky (mock)", "email": "joe@mock.invalid"}),
        )
        .unwrap();
        assert!(s.app.candidates.iter().any(|c| c.id == "CAND-MOCK"));
        assert!(s.call("hire_nope", &json!({})).is_err());
        drop(s);
        let _ = std::fs::remove_dir_all(dir);
    }
}
