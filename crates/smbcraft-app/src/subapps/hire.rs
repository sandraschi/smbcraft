//! Embedded full HireCraft (`hirecraft-app` + `hirecraft-core` + `hirecraft-store`).
//!
//! Recruiting pipeline, job requisitions, candidates, interview scorecards,
//! and hire-to-bus events directly inside SMBCraft.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use eframe::egui::{RichText, Ui};
use hirecraft_app::HireCraftApp;
use std::path::PathBuf;

const PAGES: &[SubPage] = &[sp(Page::Hiring, 0, "Hiring Desk")];

#[derive(Default)]
pub struct HireCraft {
    inner: Option<HireCraftApp>,
    init_error: Option<String>,
}

impl HireCraft {
    fn resolve_db(ctx: &SmbContext) -> PathBuf {
        match &ctx.db_path {
            None => std::env::temp_dir()
                .join(format!("smbcraft_hire_test_{}.db", uuid::Uuid::new_v4())),
            Some(smb_db) => {
                let default_smb_dir = std::env::var("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("smbcraft");
                if smb_db.parent() == Some(default_smb_dir.as_path()) {
                    hirecraft_app::default_db()
                } else {
                    smb_db
                        .parent()
                        .map(|p| p.join("hirecraft.db"))
                        .unwrap_or_else(hirecraft_app::default_db)
                }
            }
        }
    }
}

impl SubApp for HireCraft {
    fn id(&self) -> &'static str {
        "hirecraft"
    }

    fn monogram(&self) -> &'static str {
        "Hi"
    }

    fn title(&self, _locale: AppLocale) -> &'static str {
        "HireCraft"
    }

    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }

    fn render(&mut self, ui: &mut Ui, _page: Page, _sub: usize, ctx: &mut SmbContext) {
        if self.inner.is_none() && self.init_error.is_none() {
            let db = Self::resolve_db(ctx);
            match HireCraftApp::open(db) {
                Ok(app) => self.inner = Some(app),
                Err(err) => self.init_error = Some(err),
            }
        }
        if let Some(ref err) = self.init_error {
            ui.label(
                RichText::new(format!("HireCraft failed to open: {err}")).color(ctx.pal.bad),
            );
            return;
        }
        if let Some(ref mut app) = self.inner {
            app.set_lang_de(ctx.locale == AppLocale::Deutsch);
            app.render_embedded(ui);
        }
    }

    fn badge(&self, ctx: &SmbContext) -> usize {
        ctx.live.hire_open_reqs
    }
}
