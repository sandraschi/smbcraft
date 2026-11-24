//! Embedded full AssetCraft (`assetcraft-app`) + StockCraft catalog.

use super::{sp, SubApp, SubPage};
use crate::context::{parse_eur_cents, AppLocale, Page, SmbContext};
use crate::ui::{charts, widgets};
use assetcraft_app::{AssetCraftApp, AssetTab};
use eframe::egui::{self, RichText, Ui};
use smbcraft_core::model::format_eur;
use smbcraft_core::Command;
use std::path::PathBuf;

const PAGES: &[SubPage] = &[
    sp(Page::Assets, 0, "Asset Registry"),
    sp(Page::Assets, 1, "AfA Depreciation"),
    sp(Page::Assets, 2, "Licenses & Seats"),
    sp(Page::Assets, 3, "Expiries"),
    sp(Page::Assets, 4, "QR Labels"),
    sp(Page::Catalog, 0, "Catalog & Stock"),
];

/// Stock at or below this is flagged.
pub const LOW_STOCK: i64 = 5;

pub struct AssetCraft {
    inner: Option<AssetCraftApp>,
    init_error: Option<String>,
    last_sub: Option<usize>,
    pub sku: String,
    pub prod_name: String,
    pub prod_eur: String,
    pub prod_qty: String,
}

impl Default for AssetCraft {
    fn default() -> Self {
        Self {
            inner: None,
            init_error: None,
            last_sub: None,
            sku: String::new(),
            prod_name: String::new(),
            prod_eur: "49.00".into(),
            prod_qty: "10".into(),
        }
    }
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
            if self.last_sub != Some(sub) {
                app.set_tab(Self::sub_to_tab(sub));
                self.last_sub = Some(sub);
            }
            app.render_embedded(ui);
        }
    }

    fn catalog(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        widgets::panel(ui, &pal, ctx.t("Add SKU"), None, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.sku)
                        .desired_width(90.0)
                        .hint_text("SKU"),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.prod_name)
                        .hint_text(ctx.t("Product name")),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.prod_eur)
                        .desired_width(80.0)
                        .hint_text("EUR"),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.prod_qty)
                        .desired_width(50.0)
                        .hint_text("Qty"),
                );
                if widgets::primary(ui, &pal, ctx.t("Add SKU")).clicked() {
                    let cmd = Command::AddProduct {
                        id: None,
                        sku: self.sku.clone(),
                        name: self.prod_name.clone(),
                        unit_price_cents: parse_eur_cents(&self.prod_eur).unwrap_or(0),
                        stock_qty: self.prod_qty.trim().parse().unwrap_or(0),
                    };
                    if ctx.run_ok(cmd, "Added product and saved to DB.") {
                        self.sku.clear();
                        self.prod_name.clear();
                    }
                }
            });
        });
        ui.add_space(10.0);
        let mut adj: Option<(String, i64)> = None;
        let q = ctx.search_query.clone();
        widgets::two_up(
            ui,
            |ui| {
                widgets::panel(ui, &pal, ctx.t("Catalog"), None, |ui| {
                    egui::Grid::new("catalog_grid")
                        .striped(true)
                        .min_col_width(80.0)
                        .show(ui, |ui| {
                            for h in ["SKU", "Name", "Unit Price", "Stock", "Adjust"] {
                                widgets::th(ui, &pal, h);
                            }
                            ui.end_row();
                            for p in ctx
                                .engine
                                .ws
                                .products
                                .iter()
                                .filter(|p| widgets::matches(&q, &[&p.sku, &p.name]))
                            {
                                ui.monospace(&p.sku);
                                ui.label(&p.name);
                                ui.label(format_eur(p.unit_price_cents));
                                if p.stock_qty <= LOW_STOCK {
                                    widgets::badge(
                                        ui,
                                        &pal,
                                        &format!("{} low", p.stock_qty),
                                        pal.bad,
                                    );
                                } else {
                                    ui.label(p.stock_qty.to_string());
                                }
                                ui.horizontal(|ui| {
                                    if ui.button("-1").clicked() {
                                        adj = Some((p.id.clone(), -1));
                                    }
                                    if ui.button("+1").clicked() {
                                        adj = Some((p.id.clone(), 1));
                                    }
                                });
                                ui.end_row();
                            }
                        });
                });
            },
            |ui| {
                widgets::panel(
                    ui,
                    &pal,
                    ctx.t("Stock levels"),
                    Some(ctx.t("Red marks items at or below the reorder level")),
                    |ui| {
                        let items: Vec<_> = ctx
                            .engine
                            .ws
                            .products
                            .iter()
                            .map(|p| {
                                let c = if p.stock_qty <= LOW_STOCK {
                                    pal.bad
                                } else {
                                    pal.good
                                };
                                (p.name.clone(), p.stock_qty as f64, c)
                            })
                            .collect();
                        charts::hbars(ui, &pal, &items, &|v| format!("{v:.0} pcs"));
                        ui.add_space(6.0);
                        let value: i64 = ctx
                            .engine
                            .ws
                            .products
                            .iter()
                            .map(|p| p.unit_price_cents * p.stock_qty.max(0))
                            .sum();
                        ui.label(format!("{}: {}", ctx.t("Stock value"), format_eur(value)));
                    },
                );
            },
        );
        if let Some((id, delta_qty)) = adj {
            ctx.run_ok(Command::AdjustStock { id, delta_qty }, "Adjusted stock.");
        }
    }
}
