//! Embedded full GainCraft (`gaincraft-app`) + ContractCraft (`contractcraft-app`).
//!
//! No miniature CRUD stubs: mounts both the real GainCraft CRM / Customer Success
//! workstation (Overview, Accounts + Customer 360, CTA cockpit, Renewals, Signals)
//! and the real ContractCraft lifecycle workstation (Pipeline, Risk scan, Redline,
//! Ed25519 seals, Deadlines) directly inside SMBCraft.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use contractcraft_app::ContractApp;
use craft_biz_ui::app::Shell;
use eframe::egui::{RichText, Ui};
use gaincraft_app::GainApp;
use std::path::PathBuf;

const PAGES: &[SubPage] = &[
    sp(Page::Clients, 0, "Clients & CRM"),
    sp(Page::Contracts, 0, "Contracts"),
];

#[derive(Default)]
pub struct GainCraft {
    gain_shell: Option<Shell<GainApp>>,
    gain_err: Option<String>,
    contracts_shell: Option<Shell<ContractApp>>,
    contracts_err: Option<String>,
}

impl SubApp for GainCraft {
    fn id(&self) -> &'static str {
        "gaincraft"
    }

    fn monogram(&self) -> &'static str {
        "Ga"
    }

    fn title(&self, _locale: AppLocale) -> &'static str {
        "GainCraft + ContractCraft"
    }

    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }

    fn render(&mut self, ui: &mut Ui, page: Page, _sub: usize, ctx: &mut SmbContext) {
        if page == Page::Contracts {
            self.contracts(ui, ctx);
        } else {
            self.clients(ui, ctx);
        }
    }
}

impl GainCraft {
    fn resolve_sibling_db(
        ctx: &SmbContext,
        test_prefix: &str,
        filename: &str,
        default: fn() -> PathBuf,
    ) -> PathBuf {
        match &ctx.db_path {
            None => std::env::temp_dir().join(format!(
                "smbcraft_{test_prefix}_test_{}.db",
                uuid::Uuid::new_v4()
            )),
            Some(smb_db) => {
                let default_smb_dir = std::env::var("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("smbcraft");
                if smb_db.parent() == Some(default_smb_dir.as_path()) {
                    default()
                } else {
                    smb_db
                        .parent()
                        .map(|p| p.join(filename))
                        .unwrap_or_else(default)
                }
            }
        }
    }

    fn clients(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        if self.gain_shell.is_none() && self.gain_err.is_none() {
            let db =
                Self::resolve_sibling_db(ctx, "gain", "gaincraft.db", gaincraft_app::default_db);
            match gaincraft_app::open_embedded(&db) {
                Ok(shell) => self.gain_shell = Some(shell),
                Err(err) => self.gain_err = Some(err),
            }
        }
        if let Some(ref err) = self.gain_err {
            ui.label(RichText::new(format!("GainCraft failed to open: {err}")).color(ctx.pal.bad));
            return;
        }
        if let Some(ref mut shell) = self.gain_shell {
            shell.set_lang_de(ctx.locale == AppLocale::Deutsch);
            shell.set_search(&ctx.search_query);
            shell.show(ui);
        }
    }

    fn contracts(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        if self.contracts_shell.is_none() && self.contracts_err.is_none() {
            let db = Self::resolve_sibling_db(
                ctx,
                "contract",
                "contractcraft.db",
                contractcraft_app::default_db,
            );
            match contractcraft_app::open_embedded(&db) {
                Ok(shell) => self.contracts_shell = Some(shell),
                Err(err) => self.contracts_err = Some(err),
            }
        }
        if let Some(ref err) = self.contracts_err {
            ui.label(
                RichText::new(format!("ContractCraft failed to open: {err}")).color(ctx.pal.bad),
            );
            return;
        }
        if let Some(ref mut shell) = self.contracts_shell {
            shell.set_lang_de(ctx.locale == AppLocale::Deutsch);
            shell.set_search(&ctx.search_query);
            shell.show(ui);
        }
    }
}
