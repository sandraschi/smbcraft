//! AssetCraft + StockCraft: hardware register and product catalog.

use super::{sp, SubApp, SubPage};
use crate::context::{euros, parse_eur_cents, AppLocale, Page, SmbContext};
use crate::insights;
use crate::ui::charts::{self, eur_short};
use crate::ui::widgets;
use eframe::egui::{self, Ui};
use smbcraft_core::model::format_eur;
use smbcraft_core::Command;

const PAGES: &[SubPage] = &[
    sp(Page::Assets, 0, "Hardware Assets"),
    sp(Page::Catalog, 0, "Catalog & Stock"),
];

/// Stock at or below this is flagged.
pub const LOW_STOCK: i64 = 5;

pub struct AssetCraft {
    pub asset_name: String,
    pub asset_cat: String,
    pub asset_eur: String,
    pub sku: String,
    pub prod_name: String,
    pub prod_eur: String,
    pub prod_qty: String,
}

impl Default for AssetCraft {
    fn default() -> Self {
        Self {
            asset_name: String::new(),
            asset_cat: "Hardware".into(),
            asset_eur: "500.00".into(),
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
    fn render(&mut self, ui: &mut Ui, page: Page, _sub: usize, ctx: &mut SmbContext) {
        if page == Page::Catalog {
            self.catalog(ui, ctx);
        } else {
            self.hardware(ui, ctx);
        }
    }
}

impl AssetCraft {
    fn hardware(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        widgets::panel(ui, &pal, ctx.t("Register asset"), None, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.asset_name).hint_text(ctx.t("Asset name")),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.asset_cat).hint_text(ctx.t("Category")),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.asset_eur)
                        .desired_width(90.0)
                        .hint_text("EUR"),
                );
                if widgets::primary(ui, &pal, ctx.t("Add Asset")).clicked() {
                    let cmd = Command::AddAsset {
                        id: None,
                        name: self.asset_name.clone(),
                        category: Some(self.asset_cat.clone()),
                        serial: None,
                        value_cents: parse_eur_cents(&self.asset_eur).unwrap_or(0),
                        assigned_to: None,
                    };
                    if ctx.run_ok(cmd, "Added asset and saved to DB.") {
                        self.asset_name.clear();
                    }
                }
            });
        });
        ui.add_space(10.0);
        let mut del: Option<String> = None;
        let q = ctx.search_query.clone();
        widgets::two_up(
            ui,
            |ui| {
                widgets::panel(ui, &pal, ctx.t("Asset register"), None, |ui| {
                    egui::Grid::new("assets_grid")
                        .striped(true)
                        .min_col_width(90.0)
                        .show(ui, |ui| {
                            for h in ["ID", "Name", "Category", "Value", "Assigned", "Action"] {
                                widgets::th(ui, &pal, h);
                            }
                            ui.end_row();
                            for a in ctx.engine.ws.assets.iter().filter(|a| {
                                widgets::matches(
                                    &q,
                                    &[&a.name, &a.category, &a.assigned_to, &a.serial],
                                )
                            }) {
                                ui.monospace(&a.id);
                                ui.label(&a.name);
                                ui.label(&a.category);
                                ui.label(format_eur(a.value_cents));
                                if a.assigned_to.trim().is_empty() {
                                    widgets::badge(ui, &pal, "Unassigned", pal.muted);
                                } else {
                                    widgets::badge(ui, &pal, &a.assigned_to, pal.info);
                                }
                                if ui.button("Delete").clicked() {
                                    del = Some(a.id.clone());
                                }
                                ui.end_row();
                            }
                        });
                });
            },
            |ui| {
                widgets::panel(ui, &pal, ctx.t("Value by category"), None, |ui| {
                    let items: Vec<_> = insights::assets_by_category(&ctx.engine.ws)
                        .into_iter()
                        .enumerate()
                        .map(|(i, (l, v))| (l, euros(v), pal.series(i)))
                        .collect();
                    charts::donut(ui, &pal, &items, 190.0, ctx.t("asset base"), &eur_short);
                });
            },
        );
        if let Some(id) = del {
            ctx.run_ok(Command::DeleteAsset { id }, "Deleted asset.");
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
