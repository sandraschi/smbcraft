//! Embedded full WikiCraft Studio (`wikicraft-app` + `wikicraft-core` + `wikicraft-store`).
//!
//! No miniature CRUD stub: this mounts the real, standalone WikiCraft application
//! (SQLite WAL + FTS5 full-text search, Markdown reader/editor, `[[wiki-links]]`
//! & backlinks, ADR Matrix, GitHub Wiki sync, and Static Site Export) directly
//! inside the SMBCraft shell.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use eframe::egui::{RichText, Ui};
use std::path::PathBuf;
use wikicraft_app::{WikiCraftApp, WikiView};

const PAGES: &[SubPage] = &[
    sp(Page::Wiki, 0, "Knowledge Base"),
    sp(Page::Wiki, 1, "Search (FTS5)"),
    sp(Page::Wiki, 2, "ADR Matrix"),
    sp(Page::Wiki, 3, "Wiki Graph"),
];

#[derive(Default)]
pub struct WikiCraft {
    inner: Option<WikiCraftApp>,
    init_error: Option<String>,
    last_sub: Option<usize>,
}

impl WikiCraft {
    fn resolve_db_path(ctx: &SmbContext) -> PathBuf {
        match &ctx.db_path {
            None => {
                std::env::temp_dir().join(format!("smbcraft_wiki_test_{}.db", uuid::Uuid::new_v4()))
            }
            Some(smb_db) => {
                let default_smb_dir = std::env::var("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("smbcraft");
                if smb_db.parent() == Some(default_smb_dir.as_path()) {
                    wikicraft_app::default_db()
                } else {
                    smb_db
                        .parent()
                        .map(|p| p.join("wikicraft.db"))
                        .unwrap_or_else(wikicraft_app::default_db)
                }
            }
        }
    }

    fn ensure_open(&mut self, ctx: &SmbContext) {
        if self.inner.is_some() || self.init_error.is_some() {
            return;
        }
        let db_path = Self::resolve_db_path(ctx);
        match WikiCraftApp::open(db_path) {
            Ok(app) => self.inner = Some(app),
            Err(err) => self.init_error = Some(err),
        }
    }

    fn sub_to_view(sub: usize) -> WikiView {
        match sub {
            1 => WikiView::Search,
            2 => WikiView::Adrs,
            3 => WikiView::Graph,
            _ => WikiView::Pages,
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

    fn render(&mut self, ui: &mut Ui, _page: Page, sub: usize, ctx: &mut SmbContext) {
        self.ensure_open(ctx);
        if let Some(ref err) = self.init_error {
            ui.label(RichText::new(format!("WikiCraft failed to open: {err}")).color(ctx.pal.bad));
            return;
        }
        if let Some(ref mut app) = self.inner {
            app.set_search(&ctx.search_query);
            if self.last_sub != Some(sub) {
                app.set_view(Self::sub_to_view(sub));
                self.last_sub = Some(sub);
            }
            app.render_embedded(ui);
        }
    }
}
