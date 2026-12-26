//! The command palette (Ctrl+K): one search field over actions, pages, view
//! settings and the records of the embedded crafts.
//!
//! Down moves the focus from the field into the list, where the arrow keys
//! move on and Enter runs the focused entry. Enter in the field runs the first.

use super::SmbCraftApp;
use crate::context::{AppLocale, Page};
use crate::live_metrics::{self, FleetSearchHit};
use crate::prefs::Layout;
use crate::subapps::overview;
use crate::ui::theme::Skin;
use crate::ui::widgets;
use eframe::egui::{self, vec2, Key, RichText};
use smbcraft_core::auth::Permission;
use smbcraft_core::Command;

const MAX_RECORDS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum PaletteAction {
    Go(Page, usize),
    /// Open the page where a new record is entered.
    New(Page, usize),
    Layout(Layout),
    Skin(Skin),
    Locale(AppLocale),
    Undo,
    Redo,
    SyncBus,
    Refresh,
    Shortcuts,
}

impl PaletteAction {
    /// What kind of entry this is, shown at the end of its row.
    fn group(self) -> &'static str {
        match self {
            PaletteAction::Go(..) => "Page",
            PaletteAction::Layout(_) | PaletteAction::Skin(_) | PaletteAction::Locale(_) => "View",
            _ => "Action",
        }
    }
}

/// What the palette holds while it is open.
#[derive(Default)]
pub(super) struct PaletteState {
    pub focus_field: bool,
    /// The last record search and its result; the databases are read once per
    /// change of the text, not in every frame.
    searched: String,
    records: Vec<FleetSearchHit>,
}

/// How well `label` fits the typed words: `None` unless it has all of them.
/// Lower is better; words that start a word of the label beat others.
fn score(label: &str, words: &[&str]) -> Option<usize> {
    let label = label.to_lowercase();
    let mut total = 0;
    for word in words {
        let at = label.find(word)?;
        let starts_word = label.match_indices(word).any(|(i, _)| {
            !label[..i]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric)
        });
        total += if starts_word { 0 } else { 1000 } + at;
    }
    Some(total)
}

/// The entries that fit `query`, best first; all of them for an empty query.
fn ranked(actions: Vec<(String, PaletteAction)>, query: &str) -> Vec<(String, PaletteAction)> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut hits: Vec<_> = actions
        .into_iter()
        .filter_map(|(label, action)| Some((score(&label, &words)?, label, action)))
        .collect();
    // Stable: entries that fit equally well keep their order.
    hits.sort_by_key(|(score, _, _)| *score);
    hits.into_iter().map(|(_, l, a)| (l, a)).collect()
}

impl SmbCraftApp {
    pub(super) fn open_palette(&mut self) {
        self.show_command_palette = true;
        self.palette.focus_field = true;
    }

    pub(super) fn palette_actions(&self) -> Vec<(String, PaletteAction)> {
        let loc = self.ctx.locale;
        let mut out: Vec<(String, PaletteAction)> = Vec::new();
        for (label, page, sub) in [
            ("New Invoice...", Page::Invoices, 0),
            ("New Expense...", Page::Expenses, 0),
            ("New Client...", Page::Clients, 0),
            ("New Task...", Page::Tasks, 0),
            ("Onboard Employee...", Page::Team, 1),
        ] {
            if self.ctx.can_view(page) {
                out.push((loc.t(label).to_string(), PaletteAction::New(page, sub)));
            }
        }
        if self.ctx.engine.can_undo() {
            out.push((loc.t("Undo").to_string(), PaletteAction::Undo));
        }
        if self.ctx.engine.can_redo() {
            out.push((loc.t("Redo").to_string(), PaletteAction::Redo));
        }
        if self.ctx.db_path.is_some() {
            if self.ctx.engine.role().has(Permission::EditWorkflows) {
                out.push((loc.t("Sync Craft Bus").to_string(), PaletteAction::SyncBus));
            }
            out.push((
                loc.t("Refresh Live Fleet").to_string(),
                PaletteAction::Refresh,
            ));
        }
        out.push((
            loc.t("Keyboard Shortcuts").to_string(),
            PaletteAction::Shortcuts,
        ));
        for s in self.visible_subpages() {
            let (c, t) = self.crafts.titles(s.page, s.sub, loc);
            out.push((format!("{c} / {t}"), PaletteAction::Go(s.page, s.sub)));
        }
        out.extend(Layout::ALL.iter().map(|l| {
            (
                format!("{}: {}", loc.t("Layout"), l.label()),
                PaletteAction::Layout(*l),
            )
        }));
        out.extend(Skin::ALL.iter().map(|s| {
            (
                format!("{}: {}", loc.t("Skin"), s.label()),
                PaletteAction::Skin(*s),
            )
        }));
        out.push((
            "Language: English".into(),
            PaletteAction::Locale(AppLocale::English),
        ));
        out.push((
            "Sprache: Deutsch".into(),
            PaletteAction::Locale(AppLocale::Deutsch),
        ));
        out
    }

    pub(super) fn run_palette(&mut self, action: PaletteAction) {
        match action {
            PaletteAction::Go(p, s) | PaletteAction::New(p, s) => self.goto(p, s),
            PaletteAction::Layout(l) => self.set_layout(l),
            PaletteAction::Skin(s) => self.set_skin(s),
            PaletteAction::Locale(l) => self.ctx.locale = l,
            PaletteAction::Undo => self.undo(),
            PaletteAction::Redo => self.redo(),
            PaletteAction::SyncBus => overview::sync_bus(&mut self.ctx),
            PaletteAction::Refresh => {
                self.ctx.refresh_live_metrics();
                self.ctx.status(self.ctx.t("Live figures refreshed."));
            }
            PaletteAction::Shortcuts => self.show_shortcuts = true,
        }
    }

    pub(super) fn undo(&mut self) {
        if self.ctx.engine.can_undo() {
            self.ctx.run_ok(Command::Undo, self.ctx.locale.t("Undone."));
        }
    }

    pub(super) fn redo(&mut self) {
        if self.ctx.engine.can_redo() {
            self.ctx.run_ok(Command::Redo, self.ctx.locale.t("Redone."));
        }
    }

    fn search_records(&mut self) {
        let query = self.palette_filter.trim().to_string();
        if query == self.palette.searched {
            return;
        }
        self.palette.records =
            live_metrics::search_live_fleet(self.ctx.db_path.as_deref(), &query, MAX_RECORDS)
                .into_iter()
                .filter(|h| self.ctx.can_view(h.page))
                .collect();
        self.palette.searched = query;
    }

    pub(super) fn render_palette(&mut self, ectx: &egui::Context) {
        use craft_biz_ui::a11y::AutomationId as _;
        if !self.show_command_palette {
            return;
        }
        let loc = self.ctx.locale;
        let pal = self.ctx.pal;
        self.search_records();
        let entries = ranked(self.palette_actions(), &self.palette_filter);
        let mut chosen: Option<PaletteAction> = None;
        let mut chosen_record: Option<usize> = None;
        let shown = egui::Modal::new(egui::Id::unique("command_palette"))
            .area(
                egui::Modal::default_area(egui::Id::unique("command_palette"))
                    .anchor(egui::Align2::CENTER_TOP, vec2(0.0, 72.0)),
            )
            .show(ectx, |ui| {
                let width = (ui.ctx().content_rect().width() - 60.0).clamp(280.0, 600.0);
                ui.set_width(width);
                ui.label(
                    RichText::new(loc.t("Command Palette"))
                        .size(12.0)
                        .color(pal.muted),
                );
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.palette_filter)
                        .desired_width(f32::INFINITY)
                        .font(egui::FontId::proportional(17.0))
                        .hint_text(loc.t("Search actions, pages and records")),
                );
                let field = field.automation_id("palette.query");
                if std::mem::take(&mut self.palette.focus_field) {
                    field.request_focus();
                }
                let down = ui.input(|i| i.key_pressed(Key::ArrowDown)) && field.has_focus();
                let enter = ui.input(|i| i.key_pressed(Key::Enter)) && field.lost_focus();
                if enter {
                    match entries.first() {
                        Some((_, action)) => chosen = Some(*action),
                        None if !self.palette.records.is_empty() => chosen_record = Some(0),
                        None => field.request_focus(),
                    }
                }
                ui.add_space(4.0);
                let mut first = None;
                egui::ScrollArea::vertical()
                    .max_height(380.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let mut row = |ui: &mut egui::Ui, label: &str, tag: &str| {
                            let resp = widgets::choice_row(ui, &pal, label, tag);
                            if resp.gained_focus() {
                                resp.scroll_to_me(None);
                            }
                            first.get_or_insert(resp.id);
                            resp.clicked()
                        };
                        for (label, action) in &entries {
                            if row(ui, label, loc.t(action.group())) {
                                chosen = Some(*action);
                            }
                        }
                        if !self.palette.records.is_empty() {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(loc.t("LIVE CRAFT RECORDS"))
                                    .size(10.5)
                                    .strong()
                                    .color(pal.muted),
                            );
                            for (i, h) in self.palette.records.iter().enumerate() {
                                let label = format!("{} ({})", h.title, h.detail);
                                if row(ui, &label, h.craft) {
                                    chosen_record = Some(i);
                                }
                            }
                        }
                        if entries.is_empty() && self.palette.records.is_empty() {
                            ui.label(loc.t("No matching command or record."));
                        }
                    });
                if down {
                    if let Some(id) = first {
                        ui.memory_mut(|m| m.request_focus(id));
                    }
                }
            });
        let mut close = shown.should_close();
        if let Some(record) = chosen_record.and_then(|i| self.palette.records.get(i)) {
            let (page, sub) = (record.page, record.sub);
            self.ctx.search_query = self.palette_filter.trim().to_string();
            self.goto(page, sub);
            close = true;
        } else if let Some(action) = chosen {
            self.run_palette(action);
            close = true;
        }
        if close {
            self.show_command_palette = false;
            self.palette_filter.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable as _;
    use egui_kittest::Harness;

    fn labels(query: &str) -> Vec<String> {
        ranked(SmbCraftApp::new_headless().palette_actions(), query)
            .into_iter()
            .map(|(l, _)| l)
            .collect()
    }

    #[test]
    fn words_match_in_any_order_and_word_starts_come_first() {
        assert!(labels("invoice new")[0].starts_with("New Invoice"));
        assert!(labels("day")[0].contains("Daylight"));
        assert!(labels("no such entry anywhere").is_empty());
        assert_eq!(labels(""), labels("  "));
    }

    #[test]
    fn arrow_keys_move_the_focus_into_the_list_and_enter_runs_the_entry() {
        let mut app = SmbCraftApp::new_headless();
        app.open_palette();
        app.palette_filter = "skin".into();
        let wanted = ranked(app.palette_actions(), "skin")[1].1;
        {
            let mut harness = Harness::builder()
                .with_size(vec2(1000.0, 700.0))
                .with_context_setup(craft_biz_ui::theme::install_fonts)
                .build_ui(|ui| app.render_palette(ui.ctx()));
            harness.run_steps(3);
            harness.key_press(Key::ArrowDown);
            harness.run_steps(2);
            harness.key_press(Key::ArrowDown);
            harness.run_steps(2);
            assert!(harness
                .query_all(egui_kittest::kittest::By::new().predicate(|n| n.is_focused()))
                .next()
                .is_some());
            harness.key_press(Key::Enter);
            harness.run_steps(2);
            assert!(harness.query_by_label("Command Palette").is_none());
        }
        assert_eq!(PaletteAction::Skin(app.ctx.skin), wanted);
        assert!(!app.show_command_palette);
    }
}
