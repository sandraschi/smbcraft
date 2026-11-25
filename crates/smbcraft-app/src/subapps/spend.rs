//! SpendCraft: embeds the full standalone `spendcraft-app` inside SMBCraft.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use eframe::egui::Ui;
use spendcraft_app::{ActiveTab, SpendApp};
use std::path::PathBuf;

const PAGES: &[SubPage] = &[
    sp(Page::Expenses, 0, "Claims Inbox"),
    sp(Page::Expenses, 1, "Fahrtenbuch (Trips)"),
    sp(Page::Expenses, 2, "Reisekosten (EStG)"),
    sp(Page::Expenses, 3, "SEPA pain.001 Batches"),
];

#[derive(Default)]
pub struct SpendCraft {
    inner: Option<SpendApp>,
    last_sub: Option<usize>,
    init_err: Option<String>,
}

impl SpendCraft {
    fn resolve_db_path(ctx: &SmbContext) -> PathBuf {
        match &ctx.db_path {
            None => std::env::temp_dir()
                .join(format!("smbcraft_spend_test_{}.db", uuid::Uuid::new_v4())),
            Some(smb_db) => {
                let default_smb_dir = std::env::var("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("smbcraft");
                if smb_db.parent() == Some(default_smb_dir.as_path()) {
                    spendcraft_app::default_db()
                } else {
                    smb_db
                        .parent()
                        .map(|p| p.join("spendcraft.db"))
                        .unwrap_or_else(spendcraft_app::default_db)
                }
            }
        }
    }

    fn ensure_open(&mut self, ctx: &SmbContext) {
        if self.inner.is_some() || self.init_err.is_some() {
            return;
        }
        let db = Self::resolve_db_path(ctx);
        match SpendApp::open(db, false) {
            Ok(app) => self.inner = Some(app),
            Err(e) => self.init_err = Some(e),
        }
    }

    fn sub_to_tab(sub: usize) -> ActiveTab {
        match sub {
            1 => ActiveTab::Fahrtenbuch,
            2 => ActiveTab::Reisekosten,
            3 => ActiveTab::SepaBatches,
            _ => ActiveTab::Claims,
        }
    }
}

impl SubApp for SpendCraft {
    fn id(&self) -> &'static str {
        "spendcraft"
    }
    fn monogram(&self) -> &'static str {
        "Sp"
    }
    fn title(&self, _locale: AppLocale) -> &'static str {
        "SpendCraft"
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn render(&mut self, ui: &mut Ui, _page: Page, sub: usize, ctx: &mut SmbContext) {
        self.ensure_open(ctx);
        if let Some(err) = &self.init_err {
            ui.colored_label(ctx.pal.bad, format!("SpendCraft failed to open: {err}"));
            return;
        }
        if let Some(app) = self.inner.as_mut() {
            app.set_lang_de(ctx.locale == AppLocale::Deutsch);
            if self.last_sub != Some(sub) {
                app.set_tab(Self::sub_to_tab(sub));
                self.last_sub = Some(sub);
            }
            app.render_embedded(ui);
        }
    }
    fn badge(&self, ctx: &SmbContext) -> usize {
        ctx.live.spend_pending_claims
    }
}
