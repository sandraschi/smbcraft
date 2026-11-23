//! SpendCraft: expenses and their tax/category breakdown.

use super::{sp, SubApp, SubPage};
use crate::context::{euros, parse_eur_cents, AppLocale, Page, SmbContext};
use crate::insights;
use crate::ui::charts::{self, eur_short, Series};
use crate::ui::widgets;
use eframe::egui::{self, Ui};
use smbcraft_core::model::format_eur;
use smbcraft_core::Command;

const PAGES: &[SubPage] = &[
    sp(Page::Expenses, 0, "Expenses"),
    sp(Page::Expenses, 1, "Deductibles & Categories"),
];

pub struct SpendCraft {
    pub vendor: String,
    pub category: String,
    pub eur: String,
    pub deductible: bool,
}

impl Default for SpendCraft {
    fn default() -> Self {
        Self {
            vendor: String::new(),
            category: "Operations".into(),
            eur: "49.00".into(),
            deductible: true,
        }
    }
}

impl SubApp for SpendCraft {
    fn id(&self) -> &'static str {
        "spendcraft"
    }
    fn monogram(&self) -> &'static str {
        "Sp"
    }
    fn title(&self, _locale: AppLocale) -> &'static str {
        "SpendCraft"
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn render(&mut self, ui: &mut Ui, _page: Page, sub: usize, ctx: &mut SmbContext) {
        if sub == 1 {
            breakdown(ui, ctx);
        } else {
            self.expenses(ui, ctx);
        }
    }
}

impl SpendCraft {
    fn expenses(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        widgets::panel(ui, &pal, ctx.t("Log expense"), None, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.vendor).hint_text(ctx.t("Vendor")));
                ui.add(egui::TextEdit::singleline(&mut self.category).hint_text(ctx.t("Category")));
                ui.add(
                    egui::TextEdit::singleline(&mut self.eur)
                        .desired_width(90.0)
                        .hint_text("EUR"),
                );
                ui.checkbox(&mut self.deductible, ctx.t("Deductible"));
                if widgets::primary(ui, &pal, ctx.t("Log Expense")).clicked() {
                    match parse_eur_cents(&self.eur) {
                        Some(cents) => {
                            let cmd = Command::AddExpense {
                                id: None,
                                vendor: self.vendor.clone(),
                                category: self.category.clone(),
                                amount_cents: cents,
                                date: None,
                                deductible: Some(self.deductible),
                                notes: None,
                            };
                            if ctx.run_ok(cmd, "Logged expense and saved to DB.") {
                                self.vendor.clear();
                            }
                        }
                        None => ctx.status("Enter a valid positive EUR amount."),
                    }
                }
            });
        });
        ui.add_space(10.0);
        let mut del: Option<String> = None;
        let q = ctx.search_query.clone();
        widgets::panel(ui, &pal, ctx.t("All expenses"), None, |ui| {
            let rows: Vec<_> = ctx
                .engine
                .ws
                .expenses
                .iter()
                .filter(|e| widgets::matches(&q, &[&e.vendor, &e.category, &e.id, &e.notes]))
                .collect();
            if rows.is_empty() {
                widgets::empty_state(ui, &pal, ctx.t("No expenses match."));
                return;
            }
            egui::Grid::new("expenses_grid")
                .striped(true)
                .min_col_width(100.0)
                .show(ui, |ui| {
                    for h in [
                        "ID", "Date", "Vendor", "Category", "Amount", "Tax", "Action",
                    ] {
                        widgets::th(ui, &pal, h);
                    }
                    ui.end_row();
                    for e in rows {
                        ui.monospace(&e.id);
                        ui.label(&e.date);
                        ui.label(&e.vendor);
                        ui.label(&e.category);
                        ui.label(format_eur(e.amount_cents));
                        if e.deductible {
                            widgets::badge(ui, &pal, "Deductible", pal.good);
                        } else {
                            widgets::badge(ui, &pal, "Not deductible", pal.muted);
                        }
                        if ui.button("Delete").clicked() {
                            del = Some(e.id.clone());
                        }
                        ui.end_row();
                    }
                });
        });
        if let Some(id) = del {
            ctx.run_ok(Command::DeleteExpense { id }, "Deleted expense.");
        }
    }
}

fn breakdown(ui: &mut Ui, ctx: &mut SmbContext) {
    let pal = ctx.pal;
    let (ded, non) = insights::deductible_split(&ctx.engine.ws);
    let kpis = [
        widgets::Kpi {
            title: ctx.t("Deductible"),
            value: format_eur(ded),
            accent: pal.good,
            trend: None,
            hint: None,
        },
        widgets::Kpi {
            title: ctx.t("Not deductible"),
            value: format_eur(non),
            accent: pal.muted,
            trend: None,
            hint: None,
        },
        widgets::Kpi {
            title: ctx.t("Expense count"),
            value: ctx.summary.expense_count.to_string(),
            accent: pal.info,
            trend: None,
            hint: None,
        },
    ];
    widgets::kpi_row(ui, &pal, &kpis);
    ui.add_space(4.0);
    widgets::two_up(
        ui,
        |ui| {
            widgets::panel(ui, &pal, ctx.t("By category"), None, |ui| {
                let items: Vec<_> = insights::expenses_by_category(&ctx.engine.ws)
                    .into_iter()
                    .enumerate()
                    .map(|(i, (l, v))| (l, euros(v), pal.series(i)))
                    .collect();
                charts::donut(ui, &pal, &items, 200.0, ctx.t("total"), &eur_short);
            });
        },
        |ui| {
            widgets::panel(ui, &pal, ctx.t("Tax treatment"), None, |ui| {
                let items = vec![
                    (ctx.t("Deductible").to_string(), euros(ded), pal.good),
                    (
                        ctx.t("Not deductible").to_string(),
                        euros(non),
                        pal.series(5),
                    ),
                ];
                charts::donut(ui, &pal, &items, 200.0, ctx.t("total"), &eur_short);
            });
        },
    );
    ui.add_space(10.0);
    widgets::panel(ui, &pal, ctx.t("Monthly spend"), None, |ui| {
        let flow = insights::monthly_flow(
            &ctx.engine.ws,
            6,
            chrono::Local::now().date_naive(),
            ctx.locale,
        );
        let exp: Vec<f64> = flow.expenses.iter().map(|c| euros(*c)).collect();
        charts::columns(
            ui,
            &pal,
            &flow.labels,
            &[Series {
                name: ctx.t("Expenses"),
                color: pal.bad,
                values: &exp,
            }],
            200.0,
            &eur_short,
        );
    });
}
