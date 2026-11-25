//! MoneyCraft: embeds the full standalone `moneycraft-ui` terminal inside SMBCraft.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use eframe::egui::Ui;
use moneycraft_ui::{ActiveWorkspace, MoneyCraftGui};
use std::path::PathBuf;

const PAGES: &[SubPage] = &[
    sp(Page::Accounts, 0, "Wealth & Cashflow"),
    sp(Page::Accounts, 1, "Portfolio Ledger"),
];

#[derive(Default)]
pub struct MoneyCraft {
    inner: Option<MoneyCraftGui>,
    last_sub: Option<usize>,
    init_err: Option<String>,
}

impl MoneyCraft {
    fn resolve_db_path(ctx: &SmbContext) -> Option<PathBuf> {
        let smb_db = ctx.db_path.as_ref()?;
        let default_smb_dir = std::env::var("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("smbcraft");
        if smb_db.parent() == Some(default_smb_dir.as_path()) {
            Some(moneycraft_ui::default_db())
        } else {
            Some(
                smb_db
                    .parent()
                    .map(|p| p.join("moneycraft.db"))
                    .unwrap_or_else(moneycraft_ui::default_db),
            )
        }
    }

    fn ensure_open(&mut self, ctx: &SmbContext) {
        if self.inner.is_some() || self.init_err.is_some() {
            return;
        }
        let db = Self::resolve_db_path(ctx);
        match MoneyCraftGui::open_embedded_at(db.as_deref()) {
            Ok(app) => self.inner = Some(app),
            Err(e) => self.init_err = Some(e),
        }
    }
}

impl SubApp for MoneyCraft {
    fn id(&self) -> &'static str {
        "moneycraft"
    }
    fn monogram(&self) -> &'static str {
        "Mo"
    }
    fn title(&self, _locale: AppLocale) -> &'static str {
        "MoneyCraft"
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn render(&mut self, ui: &mut Ui, _page: Page, sub: usize, ctx: &mut SmbContext) {
        self.ensure_open(ctx);
        if let Some(err) = &self.init_err {
            ui.colored_label(
                ctx.pal.bad,
                format!("Failed to initialize MoneyCraft: {err}"),
            );
            return;
        }
        if let Some(app) = self.inner.as_mut() {
            app.set_lang_de(ctx.locale == AppLocale::Deutsch);
            if self.last_sub != Some(sub) {
                let ws = match sub {
                    1 => ActiveWorkspace::PortfolioLedger,
                    _ => ActiveWorkspace::PersonalWealth,
                };
                app.set_workspace(ws);
                self.last_sub = Some(sub);
            }
            app.render_embedded(ui);
        }
    }
}
