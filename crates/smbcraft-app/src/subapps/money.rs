//! MoneyCraft: bank accounts and cash reserves.

use super::{sp, SubApp, SubPage};
use crate::context::{euros, parse_eur_cents, AppLocale, Page, SmbContext};
use crate::insights;
use crate::ui::charts::{self, eur_short, Series};
use crate::ui::widgets;
use eframe::egui::{self, Ui};
use smbcraft_core::model::format_eur;
use smbcraft_core::Command;

const PAGES: &[SubPage] = &[
    sp(Page::Accounts, 0, "Bank Accounts", "Bankkonten"),
    sp(Page::Accounts, 1, "Cash Reserves", "Liquiditätsreserve"),
];

pub struct MoneyCraft {
    pub name: String,
    pub bank: String,
    pub eur: String,
}

impl Default for MoneyCraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            bank: "Erste Bank".into(),
            eur: "1000.00".into(),
        }
    }
}

impl SubApp for MoneyCraft {
    fn id(&self) -> &'static str {
        "moneycraft"
    }
    fn monogram(&self) -> &'static str {
        "Mo"
    }
    fn title(&self, _locale: AppLocale) -> &'static str {
        "MoneyCraft"
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn render(&mut self, ui: &mut Ui, _page: Page, sub: usize, ctx: &mut SmbContext) {
        if sub == 1 {
            reserves(ui, ctx);
        } else {
            self.accounts(ui, ctx);
        }
    }
}

impl MoneyCraft {
    fn accounts(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        widgets::panel(
            ui,
            &pal,
            ctx.tr("Add account", "Konto anlegen"),
            None,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.name)
                            .hint_text(ctx.tr("Account name", "Kontoname")),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.bank)
                            .hint_text(ctx.tr("Institution", "Bank")),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.eur)
                            .desired_width(90.0)
                            .hint_text("EUR"),
                    );
                    if widgets::primary(ui, &pal, ctx.tr("Add Account", "Konto anlegen")).clicked()
                    {
                        let cents = parse_eur_cents(&self.eur).unwrap_or(0);
                        let cmd = Command::AddAccount {
                            id: None,
                            name: self.name.clone(),
                            institution: Some(self.bank.clone()),
                            balance_cents: cents,
                        };
                        if ctx.run_ok(cmd, "Added account and saved to DB.") {
                            self.name.clear();
                        }
                    }
                });
            },
        );
        ui.add_space(10.0);
        let q = ctx.search_query.clone();
        widgets::two_up(
            ui,
            |ui| {
                widgets::panel(ui, &pal, ctx.tr("Accounts", "Konten"), None, |ui| {
                    egui::Grid::new("accounts_grid")
                        .striped(true)
                        .min_col_width(110.0)
                        .show(ui, |ui| {
                            for h in ["ID", "Account", "Institution", "Balance"] {
                                widgets::th(ui, &pal, h);
                            }
                            ui.end_row();
                            for a in
                                ctx.engine.ws.accounts.iter().filter(|a| {
                                    widgets::matches(&q, &[&a.name, &a.institution, &a.id])
                                })
                            {
                                ui.monospace(&a.id);
                                ui.label(&a.name);
                                ui.label(&a.institution);
                                let c = if a.balance_cents < 0 {
                                    pal.bad
                                } else {
                                    pal.text
                                };
                                ui.label(egui::RichText::new(format_eur(a.balance_cents)).color(c));
                                ui.end_row();
                            }
                        });
                });
            },
            |ui| {
                widgets::panel(ui, &pal, ctx.tr("Balances", "Salden"), None, |ui| {
                    let items: Vec<_> = ctx
                        .engine
                        .ws
                        .accounts
                        .iter()
                        .enumerate()
                        .map(|(i, a)| (a.name.clone(), euros(a.balance_cents), pal.series(i)))
                        .collect();
                    charts::hbars(ui, &pal, &items, &eur_short);
                });
            },
        );
    }
}

fn reserves(ui: &mut Ui, ctx: &mut SmbContext) {
    let pal = ctx.pal;
    let s = ctx.summary.clone();
    let months = if s.total_expenses_cents > 0 {
        s.total_cash_cents as f64 / s.total_expenses_cents as f64
    } else {
        f64::INFINITY
    };
    let runway = if months.is_finite() {
        format!("{months:.1} {}", ctx.tr("months", "Monate"))
    } else {
        ctx.tr("No burn recorded", "Kein Verbrauch erfasst")
            .to_string()
    };
    let kpis = [
        widgets::Kpi {
            title: ctx.tr("Total cash", "Liquidität gesamt"),
            value: format_eur(s.total_cash_cents),
            accent: pal.accent,
            trend: None,
            hint: None,
        },
        widgets::Kpi {
            title: ctx.tr("Cover at current burn", "Reichweite"),
            value: runway,
            accent: pal.good,
            trend: None,
            hint: None,
        },
        widgets::Kpi {
            title: ctx.tr("Net cashflow", "Netto-Cashflow"),
            value: format_eur(s.net_cashflow_cents),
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
            widgets::panel(
                ui,
                &pal,
                ctx.tr("Allocation", "Verteilung"),
                Some(ctx.tr("Share of cash per account", "Anteil je Konto")),
                |ui| {
                    let items: Vec<_> = ctx
                        .engine
                        .ws
                        .accounts
                        .iter()
                        .enumerate()
                        .map(|(i, a)| {
                            (a.name.clone(), euros(a.balance_cents.max(0)), pal.series(i))
                        })
                        .collect();
                    charts::donut(
                        ui,
                        &pal,
                        &items,
                        200.0,
                        ctx.tr("in the bank", "auf der Bank"),
                        &eur_short,
                    );
                },
            );
        },
        |ui| {
            widgets::panel(
                ui,
                &pal,
                ctx.tr("Reserve trend", "Verlauf"),
                Some(ctx.tr("From executive snapshots", "Aus Snapshots")),
                |ui| {
                    let (labels, cash, _) = insights::cash_trend(
                        &ctx.engine.ws,
                        s.total_cash_cents,
                        s.total_expenses_cents,
                    );
                    let cash: Vec<f64> = cash.iter().map(|c| euros(*c)).collect();
                    charts::line(
                        ui,
                        &pal,
                        &labels,
                        &[Series {
                            name: ctx.tr("Cash", "Liquidität"),
                            color: pal.accent,
                            values: &cash,
                        }],
                        200.0,
                        &eur_short,
                    );
                },
            );
        },
    );
}
