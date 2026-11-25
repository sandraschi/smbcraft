//! Embedded full FormCraft (`formcraft-app` + `formcraft-core` + `formcraft-store`).
//!
//! Survey & intake forms, live responses, NPS/sentiment analytics, and bus signals
//! directly inside SMBCraft.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use eframe::egui::{RichText, Ui};
use formcraft_app::{FormCraftApp, FormView};
use std::path::PathBuf;

const PAGES: &[SubPage] = &[
    sp(Page::Forms, 0, "Forms"),
    sp(Page::Forms, 1, "Responses"),
    sp(Page::Forms, 2, "NPS Analytics"),
    sp(Page::Forms, 3, "Bus Signals"),
];

#[derive(Default)]
pub struct FormCraft {
    inner: Option<FormCraftApp>,
    init_error: Option<String>,
    last_sub: Option<usize>,
}

impl FormCraft {
    fn resolve_db(ctx: &SmbContext) -> PathBuf {
        match &ctx.db_path {
            None => std::env::temp_dir()
                .join(format!("smbcraft_form_test_{}.db", uuid::Uuid::new_v4())),
            Some(smb_db) => {
                let default_smb_dir = std::env::var("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("smbcraft");
                if smb_db.parent() == Some(default_smb_dir.as_path()) {
                    formcraft_app::default_db()
                } else {
                    smb_db
                        .parent()
                        .map(|p| p.join("formcraft.db"))
                        .unwrap_or_else(formcraft_app::default_db)
                }
            }
        }
    }

    fn sub_to_view(sub: usize) -> FormView {
        match sub {
            1 => FormView::Responses,
            2 => FormView::NpsAnalytics,
            3 => FormView::BusSignals,
            _ => FormView::Forms,
        }
    }
}

impl SubApp for FormCraft {
    fn id(&self) -> &'static str {
        "formcraft"
    }

    fn monogram(&self) -> &'static str {
        "Fo"
    }

    fn title(&self, _locale: AppLocale) -> &'static str {
        "FormCraft"
    }

    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }

    fn render(&mut self, ui: &mut Ui, _page: Page, sub: usize, ctx: &mut SmbContext) {
        if self.inner.is_none() && self.init_error.is_none() {
            let db = Self::resolve_db(ctx);
            match FormCraftApp::open(db) {
                Ok(app) => self.inner = Some(app),
                Err(err) => self.init_error = Some(err),
            }
        }
        if let Some(ref err) = self.init_error {
            ui.label(
                RichText::new(format!("FormCraft failed to open: {err}")).color(ctx.pal.bad),
            );
            return;
        }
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
