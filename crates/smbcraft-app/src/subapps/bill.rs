//! Embedded full BillCraft (`billcraft-app` + `billcraft-core` + `billcraft-store`).
//!
//! No miniature CRUD stub: this mounts the real, standalone BillCraft application
//! (invoices, line items, subscriptions, ebInterface XML, XRechnung/Peppol parties,
//! SEPA, and Paid/Overdue KPIs) directly inside the SMBCraft shell.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use billcraft_app::BillCraftApp;
use eframe::egui::{RichText, Ui};
use std::path::PathBuf;

const PAGES: &[SubPage] = &[
    sp(Page::Invoices, 0, "Invoices"),
    sp(Page::Invoices, 1, "Subscriptions & Setup"),
];

#[derive(Default)]
pub struct BillCraft {
    inner: Option<BillCraftApp>,
    init_error: Option<String>,
}

impl BillCraft {
    fn resolve_db_path(ctx: &SmbContext) -> PathBuf {
        match &ctx.db_path {
            None => {
                std::env::temp_dir().join(format!("smbcraft_bill_test_{}.db", uuid::Uuid::new_v4()))
            }
            Some(smb_db) => {
                let default_smb_dir = std::env::var("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("smbcraft");
                if smb_db.parent() == Some(default_smb_dir.as_path()) {
                    billcraft_app::default_db()
                } else {
                    smb_db
                        .parent()
                        .map(|p| p.join("billcraft.db"))
                        .unwrap_or_else(billcraft_app::default_db)
                }
            }
        }
    }

    fn ensure_open(&mut self, ctx: &SmbContext) {
        if self.inner.is_some() || self.init_error.is_some() {
            return;
        }
        let db_path = Self::resolve_db_path(ctx);
        match BillCraftApp::open(db_path) {
            Ok(app) => self.inner = Some(app),
            Err(err) => self.init_error = Some(err),
        }
    }
}

impl SubApp for BillCraft {
    fn id(&self) -> &'static str {
        "billcraft"
    }

    fn monogram(&self) -> &'static str {
        "Bi"
    }

    fn title(&self, _locale: AppLocale) -> &'static str {
        "BillCraft"
    }

    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }

    fn render(&mut self, ui: &mut Ui, _page: Page, _sub: usize, ctx: &mut SmbContext) {
        self.ensure_open(ctx);
        if let Some(ref err) = self.init_error {
            ui.label(RichText::new(format!("BillCraft failed to open: {err}")).color(ctx.pal.bad));
            return;
        }
        super::austrian_books_notice(ui, ctx);
        if let Some(ref mut app) = self.inner {
            app.set_lang_de(ctx.locale == AppLocale::Deutsch);
            app.render_embedded(ui);
        }
    }

    fn badge(&self, ctx: &SmbContext) -> usize {
        ctx.live.bill_overdue_invoices
    }
}
