//! WikiCraft + FormCraft: SOPs, checklists and intake templates.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use crate::ui::widgets;
use eframe::egui::{self, RichText, Ui};
use smbcraft_core::Command;

const PAGES: &[SubPage] = &[sp(Page::Wiki, 0, "SOPs & Checklists", "SOPs & Checklisten")];

pub struct WikiCraft {
    pub title: String,
    pub category: String,
    pub body: String,
}

impl Default for WikiCraft {
    fn default() -> Self {
        Self {
            title: String::new(),
            category: "SOP".into(),
            body: String::new(),
        }
    }
}

impl SubApp for WikiCraft {
    fn id(&self) -> &'static str {
        "wikicraft"
    }
    fn monogram(&self) -> &'static str {
        "Wi"
    }
    fn title(&self, _locale: AppLocale) -> &'static str {
        "WikiCraft"
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn render(&mut self, ui: &mut Ui, _page: Page, _sub: usize, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        widgets::panel(ui, &pal, ctx.tr("New SOP", "Neue SOP"), None, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.title)
                        .hint_text(ctx.tr("SOP title", "Titel")),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.category)
                        .desired_width(120.0)
                        .hint_text(ctx.tr("Category", "Kategorie")),
                );
            });
            ui.add(
                egui::TextEdit::multiline(&mut self.body)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .hint_text(ctx.tr(
                        "Body / steps, one per line",
                        "Inhalt / Schritte, je Zeile einer",
                    )),
            );
            if widgets::primary(ui, &pal, ctx.tr("Add SOP", "SOP anlegen")).clicked() {
                let cmd = Command::AddWikiPage {
                    id: None,
                    title: self.title.clone(),
                    category: Some(self.category.clone()),
                    body: self.body.clone(),
                };
                if ctx.run_ok(cmd, "Added SOP and saved to DB.") {
                    self.title.clear();
                    self.body.clear();
                }
            }
        });
        ui.add_space(10.0);
        let mut del: Option<String> = None;
        let q = ctx.search_query.clone();
        let pages: Vec<_> = ctx
            .engine
            .ws
            .wiki_pages
            .iter()
            .filter(|w| widgets::matches(&q, &[&w.title, &w.category, &w.body]))
            .collect();
        if pages.is_empty() {
            widgets::empty_state(ui, &pal, ctx.tr("No SOPs match.", "Keine passenden SOPs."));
        }
        let cols = if ui.available_width() > 900.0 { 2 } else { 1 };
        ui.columns(cols, |c| {
            for (i, w) in pages.iter().enumerate() {
                let ui = &mut c[i % cols];
                widgets::card(ui, &pal, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&w.title).size(16.0).strong().color(pal.text));
                        widgets::badge(ui, &pal, &w.category, pal.series(i));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Delete").clicked() {
                                del = Some(w.id.clone());
                            }
                        });
                    });
                    ui.add_space(4.0);
                    for line in w.body.lines() {
                        ui.label(RichText::new(line).color(pal.text));
                    }
                });
                ui.add_space(8.0);
            }
        });
        if let Some(id) = del {
            ctx.run_ok(Command::DeleteWikiPage { id }, "Deleted SOP.");
        }
    }
}
