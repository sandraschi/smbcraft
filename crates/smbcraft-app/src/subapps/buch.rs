//! Embedded full BuchCraft (`buchcraft-app` + `buchcraft-core` + `buchcraft-store`).
//!
//! Double-entry bookkeeping, Austrian U30 VAT prefill, bank CSV inbox, journal,
//! balances, account ledger, drafts approval, and retention directly inside SMBCraft.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use buchcraft_app::{BuchApp, View as BuchView};
use eframe::egui::{RichText, Ui};
use std::path::PathBuf;

const PAGES: &[SubPage] = &[
    sp(Page::Bookkeeping, 0, "Ledger Overview"),
    sp(Page::Bookkeeping, 1, "Bank Inbox"),
    sp(Page::Bookkeeping, 2, "New Entry"),
    sp(Page::Bookkeeping, 3, "Journal"),
    sp(Page::Bookkeeping, 4, "Balances"),
    sp(Page::Bookkeeping, 5, "Account Ledger"),
    sp(Page::Bookkeeping, 6, "U30 VAT"),
    sp(Page::Bookkeeping, 7, "Drafts"),
];

#[derive(Default)]
pub struct BuchCraft {
    inner: Option<BuchApp>,
    init_error: Option<String>,
    last_sub: Option<usize>,
}

impl BuchCraft {
    fn resolve_db_path(ctx: &SmbContext) -> PathBuf {
        match &ctx.db_path {
            None => {
                std::env::temp_dir().join(format!("smbcraft_buch_test_{}.db", uuid::Uuid::new_v4()))
            }
            Some(smb_db) => {
                let default_smb_dir = std::env::var("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("smbcraft");
                if smb_db.parent() == Some(default_smb_dir.as_path()) {
                    buchcraft_app::default_db()
                } else {
                    smb_db
                        .parent()
                        .map(|p| p.join("buchcraft.db"))
                        .unwrap_or_else(buchcraft_app::default_db)
                }
            }
        }
    }

    fn ensure_open(&mut self, ctx: &SmbContext) {
        if self.inner.is_some() || self.init_error.is_some() {
            return;
        }
        let db_path = Self::resolve_db_path(ctx);
        match buchcraft_app::open(db_path) {
            Ok(app) => self.inner = Some(app),
            Err(err) => self.init_error = Some(err),
        }
    }

    fn sub_to_view(sub: usize) -> BuchView {
        match sub {
            1 => BuchView::BankInbox,
            2 => BuchView::NewEntry,
            3 => BuchView::Journal,
            4 => BuchView::Balances,
            5 => BuchView::AccountLedger,
            6 => BuchView::U30,
            7 => BuchView::Drafts,
            _ => BuchView::Overview,
        }
    }
}

impl SubApp for BuchCraft {
    fn id(&self) -> &'static str {
        "buchcraft"
    }

    fn monogram(&self) -> &'static str {
        "Bu"
    }

    fn title(&self, _locale: AppLocale) -> &'static str {
        "BuchCraft"
    }

    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }

    fn render(&mut self, ui: &mut Ui, _page: Page, sub: usize, ctx: &mut SmbContext) {
        self.ensure_open(ctx);
        if let Some(ref err) = self.init_error {
            ui.label(RichText::new(format!("BuchCraft failed to open: {err}")).color(ctx.pal.bad));
            return;
        }
        super::austrian_books_notice(ui, ctx);
        if let Some(ref mut app) = self.inner {
            app.set_lang_de(ctx.locale == AppLocale::Deutsch);
            if self.last_sub != Some(sub) {
                app.set_view(Self::sub_to_view(sub));
                self.last_sub = Some(sub);
            }
            app.render_embedded(ui);
        }
    }
}
