//! Embedded full DealCraft (`dealcraft-app` + `dealcraft-core`).
//!
//! Sales CRM workbench (Pipeline board, My Work, Deals, Leads, Contacts,
//! Organizations, Activities, Quotes, and Settings) mounted directly inside SMBCraft.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use craft_biz_ui::app::Shell;
use dealcraft_app::{
    DealApp, V_ACTIVITIES, V_CONTACTS, V_DEALS, V_LEADS, V_MY, V_ORGS, V_PIPELINE, V_QUOTES,
    V_SETTINGS,
};
use eframe::egui::{RichText, Ui};
use std::path::PathBuf;

const PAGES: &[SubPage] = &[
    sp(Page::Deals, V_PIPELINE, "Pipeline"),
    sp(Page::Deals, V_MY, "My Work"),
    sp(Page::Deals, V_DEALS, "Deals"),
    sp(Page::Deals, V_LEADS, "Leads"),
    sp(Page::Deals, V_CONTACTS, "Contacts"),
    sp(Page::Deals, V_ORGS, "Organizations"),
    sp(Page::Deals, V_ACTIVITIES, "Activities"),
    sp(Page::Deals, V_QUOTES, "Quotes"),
    sp(Page::Deals, V_SETTINGS, "CRM Settings"),
];

#[derive(Default)]
pub struct DealCraft {
    shell: Option<Shell<DealApp>>,
    last_sub: Option<usize>,
    init_error: Option<String>,
}

impl DealCraft {
    fn resolve_db(ctx: &SmbContext) -> PathBuf {
        match &ctx.db_path {
            None => {
                std::env::temp_dir().join(format!("smbcraft_deal_test_{}.db", uuid::Uuid::new_v4()))
            }
            Some(smb_db) => {
                let default_smb_dir = std::env::var("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("smbcraft");
                if smb_db.parent() == Some(default_smb_dir.as_path()) {
                    dealcraft_core::default_db()
                } else {
                    smb_db
                        .parent()
                        .map(|p| p.join("dealcraft.db"))
                        .unwrap_or_else(dealcraft_core::default_db)
                }
            }
        }
    }
}

impl SubApp for DealCraft {
    fn id(&self) -> &'static str {
        "dealcraft"
    }

    fn monogram(&self) -> &'static str {
        "Dl"
    }

    fn title(&self, _locale: AppLocale) -> &'static str {
        "DealCraft"
    }

    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }

    fn render(&mut self, ui: &mut Ui, _page: Page, sub: usize, ctx: &mut SmbContext) {
        if self.shell.is_none() && self.init_error.is_none() {
            let db = Self::resolve_db(ctx);
            match dealcraft_app::open_embedded(&db) {
                Ok(shell) => self.shell = Some(shell),
                Err(err) => self.init_error = Some(err),
            }
        }
        if let Some(ref err) = self.init_error {
            ui.label(RichText::new(format!("DealCraft failed to open: {err}")).color(ctx.pal.bad));
            return;
        }
        if let Some(ref mut shell) = self.shell {
            shell.set_lang_de(ctx.locale == AppLocale::Deutsch);
            shell.set_search(&ctx.search_query);
            if self.last_sub != Some(sub) {
                shell.set_view(sub);
                self.last_sub = Some(sub);
            }
            shell.show(ui);
        }
    }
}
