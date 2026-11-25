//! Embedded full AssetCraft (`assetcraft-app`) + full StockCraft (`stockcraft-app`).

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use assetcraft_app::{AssetCraftApp, AssetTab};
use craft_biz_ui::app::Shell;
use eframe::egui::{RichText, Ui};
use std::path::PathBuf;
use stockcraft_app::StockApp;

const PAGES: &[SubPage] = &[
    sp(Page::Assets, 0, "Asset Registry"),
    sp(Page::Assets, 1, "AfA Depreciation"),
    sp(Page::Assets, 2, "Licenses & Seats"),
    sp(Page::Assets, 3, "Expiries"),
    sp(Page::Assets, 4, "QR Labels"),
    sp(Page::Catalog, 0, "Catalog & Stock"),
];

#[derive(Default)]
pub struct AssetCraft {
    inner: Option<AssetCraftApp>,
    init_error: Option<String>,
    last_sub: Option<usize>,
    stock: Option<Shell<StockApp>>,
    stock_error: Option<String>,
}

impl SubApp for AssetCraft {
    fn id(&self) -> &'static str {
        "assetcraft"
    }
    fn monogram(&self) -> &'static str {
        "As"
    }
    fn title(&self, _locale: AppLocale) -> &'static str {
        "AssetCraft + StockCraft"
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn render(&mut self, ui: &mut Ui, page: Page, sub: usize, ctx: &mut SmbContext) {
        if page == Page::Catalog {
            self.catalog(ui, ctx);
        } else {
            self.hardware(ui, sub, ctx);
        }
    }
    fn badge(&self, ctx: &SmbContext) -> usize {
        ctx.live.stock_low_items
    }
}

impl AssetCraft {
    fn resolve_db_path(ctx: &SmbContext) -> PathBuf {
        match &ctx.db_path {
            None => std::env::temp_dir()
                .join(format!("smbcraft_asset_test_{}.db", uuid::Uuid::new_v4())),
            Some(smb_db) => {
                let default_smb_dir = std::env::var("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("smbcraft");
                if smb_db.parent() == Some(default_smb_dir.as_path()) {
                    assetcraft_app::default_db()
                } else {
                    smb_db
                        .parent()
                        .map(|p| p.join("assetcraft.db"))
                        .unwrap_or_else(assetcraft_app::default_db)
                }
            }
        }
    }

    fn resolve_stock_db_path(ctx: &SmbContext) -> PathBuf {
        match &ctx.db_path {
            None => std::env::temp_dir()
                .join(format!("smbcraft_stock_test_{}.db", uuid::Uuid::new_v4())),
            Some(smb_db) => {
                let default_smb_dir = std::env::var("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("smbcraft");
                if smb_db.parent() == Some(default_smb_dir.as_path()) {
                    stockcraft_app::default_db()
                } else {
                    smb_db
                        .parent()
                        .map(|p| p.join("stockcraft.db"))
                        .unwrap_or_else(stockcraft_app::default_db)
                }
            }
        }
    }

    fn ensure_open(&mut self, ctx: &SmbContext) {
        if self.inner.is_some() || self.init_error.is_some() {
            return;
        }
        let db_path = Self::resolve_db_path(ctx);
        match AssetCraftApp::open(db_path) {
            Ok(app) => self.inner = Some(app),
            Err(err) => self.init_error = Some(err),
        }
    }

    fn ensure_stock_open(&mut self, ctx: &SmbContext) {
        if self.stock.is_some() || self.stock_error.is_some() {
            return;
        }
        let db_path = Self::resolve_stock_db_path(ctx);
        match stockcraft_app::open_embedded(&db_path) {
            Ok(shell) => self.stock = Some(shell),
            Err(err) => self.stock_error = Some(err),
        }
    }

    fn sub_to_tab(sub: usize) -> AssetTab {
        match sub {
            1 => AssetTab::AfaDepreciation,
            2 => AssetTab::Licenses,
            3 => AssetTab::Expiries,
            4 => AssetTab::Labels,
            _ => AssetTab::Assets,
        }
    }

    fn hardware(&mut self, ui: &mut Ui, sub: usize, ctx: &mut SmbContext) {
        self.ensure_open(ctx);
        if let Some(ref err) = self.init_error {
            ui.label(
                RichText::new(format!("AssetCraft failed to open: {err}")).color(ctx.pal.bad),
            );
            return;
        }
        if let Some(ref mut app) = self.inner {
            app.set_lang_de(ctx.locale == AppLocale::Deutsch);
            app.set_search(&ctx.search_query);
            if self.last_sub != Some(sub) {
                app.set_tab(Self::sub_to_tab(sub));
                self.last_sub = Some(sub);
            }
            app.render_embedded(ui);
        }
    }

    fn catalog(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        self.ensure_stock_open(ctx);
        if let Some(ref err) = self.stock_error {
            ui.label(
                RichText::new(format!("StockCraft failed to open: {err}")).color(ctx.pal.bad),
            );
            return;
        }
        if let Some(ref mut shell) = self.stock {
            shell.set_lang_de(ctx.locale == AppLocale::Deutsch);
            shell.set_search(&ctx.search_query);
            shell.show(ui);
        }
    }
}
