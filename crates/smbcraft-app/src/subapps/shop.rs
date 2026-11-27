//! Embedded full ShopCraft (`shopcraft-app` + `shopcraft-core`).
//!
//! Omnichannel POS & storefront suite (Retail POS, Webshop, Amazon, Subscriptions,
//! Digital Vault, Wholesale, Box Office, and Rental Fleet) mounted directly inside SMBCraft.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use craft_biz_ui::app::Shell;
use eframe::egui::{RichText, Ui};
use shopcraft_app::ShopApp;
use std::path::PathBuf;

const PAGES: &[SubPage] = &[
    sp(Page::Shop, 0, "Retail POS"),
    sp(Page::Shop, 1, "Webshop"),
    sp(Page::Shop, 2, "Amazon"),
    sp(Page::Shop, 3, "Subscriptions"),
    sp(Page::Shop, 4, "Digital Vault"),
    sp(Page::Shop, 5, "Wholesale"),
    sp(Page::Shop, 6, "Box Office"),
    sp(Page::Shop, 7, "Rental Fleet"),
];

#[derive(Default)]
pub struct ShopCraft {
    shell: Option<Shell<ShopApp>>,
    last_sub: Option<usize>,
    init_error: Option<String>,
}

impl ShopCraft {
    fn resolve_db(ctx: &SmbContext) -> PathBuf {
        match &ctx.db_path {
            None => {
                std::env::temp_dir().join(format!("smbcraft_shop_test_{}", uuid::Uuid::new_v4()))
            }
            Some(smb_db) => {
                let default_smb_dir = std::env::var("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("smbcraft");
                if smb_db.parent() == Some(default_smb_dir.as_path()) {
                    shopcraft_app::default_db()
                } else {
                    smb_db
                        .parent()
                        .map(|p| p.join("shopcraft"))
                        .unwrap_or_else(shopcraft_app::default_db)
                }
            }
        }
    }
}

impl SubApp for ShopCraft {
    fn id(&self) -> &'static str {
        "shopcraft"
    }

    fn monogram(&self) -> &'static str {
        "Sh"
    }

    fn title(&self, _locale: AppLocale) -> &'static str {
        "ShopCraft"
    }

    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }

    fn render(&mut self, ui: &mut Ui, _page: Page, sub: usize, ctx: &mut SmbContext) {
        if self.shell.is_none() && self.init_error.is_none() {
            let db = Self::resolve_db(ctx);
            match shopcraft_app::open_embedded(&db) {
                Ok(shell) => self.shell = Some(shell),
                Err(err) => self.init_error = Some(err),
            }
        }
        if let Some(ref err) = self.init_error {
            ui.label(RichText::new(format!("ShopCraft failed to open: {err}")).color(ctx.pal.bad));
            return;
        }
        if let Some(ref mut shell) = self.shell {
            shell.set_lang_de(ctx.locale == AppLocale::Deutsch);
            shell.set_search(&ctx.search_query);
            if self.last_sub != Some(sub) {
                shell.app.set_mode(sub);
                shell.set_view(0);
                self.last_sub = Some(sub);
            }
            shell.show(ui);
        }
    }
}
