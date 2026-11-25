//! Embedded full DeskCraft (`deskcraft-app` + `deskcraft-core` + `deskcraft-store`).
//!
//! Support helpdesk with ticket views, conversation & reply composer, status board,
//! SLA/unhappy-customer radar, macros, and email ingest directly inside SMBCraft.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use craft_biz_ui::app::Shell;
use deskcraft_app::DeskApp;
use eframe::egui::{RichText, Ui};
use std::path::PathBuf;

const PAGES: &[SubPage] = &[sp(Page::Helpdesk, 0, "Support Desk")];

#[derive(Default)]
pub struct DeskCraft {
    shell: Option<Shell<DeskApp>>,
    init_error: Option<String>,
}

impl DeskCraft {
    fn resolve_db(ctx: &SmbContext) -> PathBuf {
        match &ctx.db_path {
            None => std::env::temp_dir()
                .join(format!("smbcraft_desk_test_{}.db", uuid::Uuid::new_v4())),
            Some(smb_db) => {
                let default_smb_dir = std::env::var("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("smbcraft");
                if smb_db.parent() == Some(default_smb_dir.as_path()) {
                    deskcraft_app::default_db()
                } else {
                    smb_db
                        .parent()
                        .map(|p| p.join("deskcraft.db"))
                        .unwrap_or_else(deskcraft_app::default_db)
                }
            }
        }
    }
}

impl SubApp for DeskCraft {
    fn id(&self) -> &'static str {
        "deskcraft"
    }

    fn monogram(&self) -> &'static str {
        "De"
    }

    fn title(&self, _locale: AppLocale) -> &'static str {
        "DeskCraft"
    }

    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }

    fn render(&mut self, ui: &mut Ui, _page: Page, _sub: usize, ctx: &mut SmbContext) {
        if self.shell.is_none() && self.init_error.is_none() {
            let db = Self::resolve_db(ctx);
            match deskcraft_app::open_embedded(&db) {
                Ok(shell) => self.shell = Some(shell),
                Err(err) => self.init_error = Some(err),
            }
        }
        if let Some(ref err) = self.init_error {
            ui.label(
                RichText::new(format!("DeskCraft failed to open: {err}")).color(ctx.pal.bad),
            );
            return;
        }
        if let Some(ref mut shell) = self.shell {
            shell.set_lang_de(ctx.locale == AppLocale::Deutsch);
            shell.set_search(&ctx.search_query);
            shell.show(ui);
        }
    }

    fn badge(&self, ctx: &SmbContext) -> usize {
        ctx.live.desk_open_tickets
    }
}
