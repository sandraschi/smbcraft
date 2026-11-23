//! HelmCraft: executive overview and the CEO cockpit.

use super::{sp, SubApp, SubPage};
use crate::context::{euros, AppLocale, Page, SmbContext};
use crate::insights;
use crate::ui::charts::{self, eur_short, Series};
use crate::ui::widgets::{self, Kpi};
use eframe::egui::{self, RichText, Ui};
use smbcraft_core::model::format_eur;
use smbcraft_core::Command;

const PAGES: &[SubPage] = &[
    sp(Page::Dashboard, 0, "Overview", "Übersicht"),
    sp(Page::Cockpit, 0, "Treasury & Runway", "Liquidität & Runway"),
    sp(Page::Cockpit, 1, "Risk Radar", "Risiko-Radar"),
    sp(
        Page::Cockpit,
        2,
        "Briefing & Snapshots",
        "Briefing & Snapshots",
    ),
];

#[derive(Default)]
pub struct HelmCraft {
    pub snapshot_note: String,
}

impl SubApp for HelmCraft {
    fn id(&self) -> &'static str {
        "helmcraft"
    }
    fn monogram(&self) -> &'static str {
        "He"
    }
    fn title(&self, locale: AppLocale) -> &'static str {
        locale.tr("HelmCraft (CEO)", "HelmCraft (Führung)")
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn render(&mut self, ui: &mut Ui, page: Page, sub: usize, ctx: &mut SmbContext) {
        match (page, sub) {
            (Page::Dashboard, _) => overview(ui, ctx),
            (Page::Cockpit, 1) => risk_radar(ui, ctx),
            (Page::Cockpit, 2) => self.briefing(ui, ctx),
            _ => treasury(ui, ctx),
        }
    }
}

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

fn to_f(v: &[i64]) -> Vec<f64> {
    v.iter().map(|c| euros(*c)).collect()
}

fn overview(ui: &mut Ui, ctx: &mut SmbContext) {
    let pal = ctx.pal;
    let s = ctx.summary.clone();
    let flow = insights::monthly_flow(&ctx.engine.ws, 6, today(), ctx.locale);
    let paid = to_f(&flow.paid);
    let due = to_f(&flow.due);
    let exp = to_f(&flow.expenses);
    let net: Vec<f64> = paid.iter().zip(&exp).map(|(p, e)| p - e).collect();
    let (_, cash_tr, _) =
        insights::cash_trend(&ctx.engine.ws, s.total_cash_cents, s.total_expenses_cents);
    let cash = to_f(&cash_tr);

    let tiles = [
        (
            Kpi {
                title: ctx.tr("Paid Revenue", "Bezahlter Umsatz"),
                value: format_eur(s.paid_revenue_cents),
                accent: pal.good,
                trend: Some(&paid),
                hint: Some("Open invoices".into()),
            },
            Page::Invoices,
            0,
        ),
        (
            Kpi {
                title: ctx.tr("Outstanding", "Offen"),
                value: format_eur(s.outstanding_cents),
                accent: pal.warn,
                trend: Some(&due),
                hint: Some("Open receivables".into()),
            },
            Page::Invoices,
            1,
        ),
        (
            Kpi {
                title: ctx.tr("Total Expenses", "Ausgaben gesamt"),
                value: format_eur(s.total_expenses_cents),
                accent: pal.bad,
                trend: Some(&exp),
                hint: Some("Open expenses".into()),
            },
            Page::Expenses,
            0,
        ),
        (
            Kpi {
                title: ctx.tr("Net Cashflow", "Netto-Cashflow"),
                value: format_eur(s.net_cashflow_cents),
                accent: pal.accent,
                trend: Some(&net),
                hint: Some("Open treasury".into()),
            },
            Page::Cockpit,
            0,
        ),
        (
            Kpi {
                title: ctx.tr("Active Contracts", "Aktive Verträge"),
                value: format_eur(s.active_contract_value_cents),
                accent: pal.info,
                trend: None,
                hint: Some("Open contracts".into()),
            },
            Page::Contracts,
            0,
        ),
        (
            Kpi {
                title: ctx.tr("Bank Cash", "Bankguthaben"),
                value: format_eur(s.total_cash_cents),
                accent: pal.series(6),
                trend: Some(&cash),
                hint: Some("Open accounts".into()),
            },
            Page::Accounts,
            0,
        ),
        (
            Kpi {
                title: ctx.tr("Asset Value", "Anlagewert"),
                value: format_eur(s.total_asset_value_cents),
                accent: pal.series(4),
                trend: None,
                hint: Some("Open assets".into()),
            },
            Page::Assets,
            0,
        ),
        (
            Kpi {
                title: ctx.tr("Open Tasks", "Offene Aufgaben"),
                value: s.open_task_count.to_string(),
                accent: pal.series(5),
                trend: None,
                hint: Some("Open task board".into()),
            },
            Page::Tasks,
            0,
        ),
    ];
    let visible: Vec<_> = tiles
        .into_iter()
        .filter(|(_, p, _)| ctx.can_view(*p))
        .collect();
    let kpis: Vec<Kpi<'_>> = visible
        .iter()
        .map(|(k, _, _)| Kpi {
            title: k.title,
            value: k.value.clone(),
            accent: k.accent,
            trend: k.trend,
            hint: k.hint.clone(),
        })
        .collect();
    if let Some(i) = widgets::kpi_row(ui, &pal, &kpis) {
        let (_, p, sub) = visible[i];
        ctx.navigate(p, sub);
    }

    ui.add_space(4.0);
    let labels = flow.labels.clone();
    widgets::two_up(
        ui,
        |ui| {
            widgets::panel(
                ui,
                &pal,
                ctx.tr("Cash flow, last 6 months", "Cashflow, letzte 6 Monate"),
                Some(ctx.tr(
                    "Invoices by due month, expenses by date",
                    "Rechnungen nach Fälligkeit, Ausgaben nach Datum",
                )),
                |ui| {
                    charts::columns(
                        ui,
                        &pal,
                        &labels,
                        &[
                            Series {
                                name: ctx.tr("Paid", "Bezahlt"),
                                color: pal.good,
                                values: &paid,
                            },
                            Series {
                                name: ctx.tr("Due", "Fällig"),
                                color: pal.warn,
                                values: &due,
                            },
                            Series {
                                name: ctx.tr("Expenses", "Ausgaben"),
                                color: pal.bad,
                                values: &exp,
                            },
                        ],
                        220.0,
                        &eur_short,
                    );
                },
            );
        },
        |ui| {
            widgets::panel(
                ui,
                &pal,
                ctx.tr("Spending mix", "Ausgabenmix"),
                Some(ctx.tr("Expenses by category", "Ausgaben nach Kategorie")),
                |ui| {
                    let items: Vec<_> = insights::expenses_by_category(&ctx.engine.ws)
                        .into_iter()
                        .enumerate()
                        .map(|(i, (l, v))| (l, euros(v), pal.series(i)))
                        .collect();
                    charts::donut(
                        ui,
                        &pal,
                        &items,
                        190.0,
                        ctx.tr("spent", "ausgegeben"),
                        &eur_short,
                    );
                },
            );
        },
    );
    ui.add_space(10.0);
    widgets::two_up(
        ui,
        |ui| {
            widgets::panel(
                ui,
                &pal,
                ctx.tr("Receivables aging", "Forderungsalter"),
                None,
                |ui| {
                    let b = insights::receivables_aging(&ctx.engine.ws, today());
                    let colors = [pal.good, pal.warn, pal.series(5), pal.bad];
                    let items: Vec<_> = insights::AGING_LABELS
                        .iter()
                        .zip(b)
                        .zip(colors)
                        .map(|((l, v), c)| (l.to_string(), euros(v), c))
                        .collect();
                    charts::hbars(ui, &pal, &items, &eur_short);
                },
            );
        },
        |ui| {
            widgets::panel(
                ui,
                &pal,
                ctx.tr("Delivery & people", "Umsetzung & Team"),
                None,
                |ui| {
                    ui.horizontal(|ui| {
                        charts::ring(
                            ui,
                            &pal,
                            insights::task_completion(&ctx.engine.ws),
                            pal.accent,
                            120.0,
                            ctx.tr("tasks done", "erledigt"),
                        );
                        ui.add_space(12.0);
                        charts::ring(
                            ui,
                            &pal,
                            insights::onboarding_completion(&ctx.engine.ws),
                            pal.good,
                            120.0,
                            ctx.tr("onboarding", "Onboarding"),
                        );
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    s.active_member_count,
                                    ctx.tr("active team members", "aktive Teammitglieder")
                                ))
                                .color(pal.text),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    s.client_count,
                                    ctx.tr("clients", "Kunden")
                                ))
                                .color(pal.text),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    s.product_count,
                                    ctx.tr("SKUs in catalog", "Artikel im Katalog")
                                ))
                                .color(pal.text),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    s.wiki_page_count,
                                    ctx.tr("SOPs", "SOPs")
                                ))
                                .color(pal.text),
                            );
                        });
                    });
                },
            );
        },
    );
    ui.add_space(10.0);
    widgets::panel(
        ui,
        &pal,
        ctx.tr("Quick actions", "Schnellaktionen"),
        None,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                if widgets::primary(ui, &pal, ctx.tr("+ New Invoice", "+ Neue Rechnung")).clicked()
                {
                    ctx.navigate(Page::Invoices, 0);
                }
                if ui
                    .button(ctx.tr("+ Log Expense", "+ Ausgabe erfassen"))
                    .clicked()
                {
                    ctx.navigate(Page::Expenses, 0);
                }
                if ui
                    .button(ctx.tr("Open CEO Cockpit", "CEO-Cockpit öffnen"))
                    .clicked()
                {
                    ctx.navigate(Page::Cockpit, 0);
                }
                if ui
                    .button(ctx.tr("Copy Invoices CSV", "Rechnungen als CSV kopieren"))
                    .clicked()
                {
                    let res = ctx.run_cmd(Command::ExportCsv {
                        entity: "invoices".into(),
                    });
                    if let Some(csv) = res["data"]["csv"].as_str() {
                        ui.ctx().copy_text(csv.to_string());
                        ctx.status("Copied invoices CSV to clipboard.");
                    }
                }
            });
        },
    );
}

fn treasury(ui: &mut Ui, ctx: &mut SmbContext) {
    let pal = ctx.pal;
    let s = ctx.summary.clone();
    let cockpit = ctx.engine.compute_cockpit();
    let runway = cockpit["runway_label"]
        .as_str()
        .unwrap_or("n/a")
        .to_string();
    let risks = cockpit["open_risks"].as_u64().unwrap_or(0);
    let (labels, cash, burn) =
        insights::cash_trend(&ctx.engine.ws, s.total_cash_cents, s.total_expenses_cents);
    let (cash, burn) = (to_f(&cash), to_f(&burn));
    let kpis = [
        Kpi {
            title: ctx.tr("Treasury Cash", "Liquidität"),
            value: format_eur(s.total_cash_cents),
            accent: pal.accent,
            trend: Some(&cash),
            hint: None,
        },
        Kpi {
            title: ctx.tr("Monthly Burn", "Monatlicher Verbrauch"),
            value: format_eur(s.total_expenses_cents),
            accent: pal.bad,
            trend: Some(&burn),
            hint: None,
        },
        Kpi {
            title: "Runway",
            value: runway,
            accent: pal.good,
            trend: None,
            hint: None,
        },
        Kpi {
            title: ctx.tr("Open Risks", "Offene Risiken"),
            value: risks.to_string(),
            accent: pal.warn,
            trend: None,
            hint: Some("Open risk radar".into()),
        },
        Kpi {
            title: "Snapshots",
            value: ctx.engine.ws.snapshots.len().to_string(),
            accent: pal.info,
            trend: None,
            hint: Some("Open briefing".into()),
        },
    ];
    match widgets::kpi_row(ui, &pal, &kpis) {
        Some(3) => ctx.navigate(Page::Cockpit, 1),
        Some(4) => ctx.navigate(Page::Cockpit, 2),
        _ => {}
    }
    ui.add_space(4.0);
    widgets::two_up(
        ui,
        |ui| {
            widgets::panel(
                ui,
                &pal,
                ctx.tr("Cash vs. burn", "Liquidität vs. Verbrauch"),
                Some(ctx.tr(
                    "Saved snapshots and the live position",
                    "Gespeicherte Snapshots und aktueller Stand",
                )),
                |ui| {
                    charts::line(
                        ui,
                        &pal,
                        &labels,
                        &[
                            Series {
                                name: ctx.tr("Cash", "Liquidität"),
                                color: pal.accent,
                                values: &cash,
                            },
                            Series {
                                name: ctx.tr("Burn", "Verbrauch"),
                                color: pal.bad,
                                values: &burn,
                            },
                        ],
                        220.0,
                        &eur_short,
                    );
                },
            );
        },
        |ui| {
            widgets::panel(
                ui,
                &pal,
                ctx.tr("Cash by account", "Liquidität nach Konto"),
                None,
                |ui| {
                    let items: Vec<_> = ctx
                        .engine
                        .ws
                        .accounts
                        .iter()
                        .enumerate()
                        .map(|(i, a)| (a.name.clone(), euros(a.balance_cents), pal.series(i)))
                        .collect();
                    charts::hbars(ui, &pal, &items, &eur_short);
                },
            );
        },
    );
}

fn risk_radar(ui: &mut Ui, ctx: &mut SmbContext) {
    let pal = ctx.pal;
    let cockpit = ctx.engine.compute_cockpit();
    let risks: Vec<String> = cockpit["risks"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|r| r.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    widgets::panel(
        ui,
        &pal,
        ctx.tr("Executive risk radar", "Risiko-Radar"),
        Some(ctx.tr(
            "Computed from receivables, tasks and cash",
            "Berechnet aus Forderungen, Aufgaben und Liquidität",
        )),
        |ui| {
            ui.horizontal(|ui| {
                let (txt, col) = if risks.is_empty() {
                    (ctx.tr("All clear", "Alles im grünen Bereich"), pal.good)
                } else {
                    (ctx.tr("Attention needed", "Handlungsbedarf"), pal.warn)
                };
                widgets::badge(ui, &pal, &format!("{txt}: {}", risks.len()), col);
            });
            ui.add_space(6.0);
            if risks.is_empty() {
                widgets::empty_state(
                    ui,
                    &pal,
                    ctx.tr(
                        "No open executive risks detected.",
                        "Keine offenen Risiken erkannt.",
                    ),
                );
            }
            for r in &risks {
                egui::Frame::new()
                    .fill(pal.tint(pal.warn, 0.10))
                    .stroke(egui::Stroke::new(1.0, pal.warn))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            widgets::badge(ui, &pal, ctx.tr("Risk", "Risiko"), pal.warn);
                            ui.label(RichText::new(r).color(pal.text));
                        });
                    });
                ui.add_space(4.0);
            }
        },
    );
}

impl HelmCraft {
    fn briefing(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        let cockpit = ctx.engine.compute_cockpit();
        let briefing = cockpit["briefing"].as_str().unwrap_or("").to_string();
        widgets::panel(
            ui,
            &pal,
            ctx.tr("Board briefing", "Vorstandsbriefing"),
            None,
            |ui| {
                egui::Frame::new()
                    .fill(ui.visuals().code_bg_color)
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.monospace(&briefing);
                    });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.snapshot_note)
                            .desired_width(320.0)
                            .hint_text(ctx.tr(
                                "Optional CEO note for snapshot...",
                                "Optionale Notiz zum Snapshot...",
                            )),
                    );
                    if widgets::primary(
                        ui,
                        &pal,
                        ctx.tr("Save Executive Snapshot", "Snapshot speichern"),
                    )
                    .clicked()
                    {
                        let note =
                            Some(self.snapshot_note.trim().to_string()).filter(|n| !n.is_empty());
                        if ctx.run_ok(
                            Command::SaveSnapshot { note },
                            "Saved executive snapshot to SQLite.",
                        ) {
                            self.snapshot_note.clear();
                        }
                    }
                    if ui
                        .button(ctx.tr("Copy Briefing", "Briefing kopieren"))
                        .clicked()
                    {
                        ui.ctx().copy_text(briefing.clone());
                        ctx.status("Copied board briefing to clipboard.");
                    }
                });
            },
        );
        ui.add_space(10.0);
        widgets::panel(
            ui,
            &pal,
            ctx.tr("Snapshot history", "Snapshot-Verlauf"),
            None,
            |ui| {
                if ctx.engine.ws.snapshots.is_empty() {
                    widgets::empty_state(
                        ui,
                        &pal,
                        ctx.tr(
                            "No snapshots saved yet.",
                            "Noch keine Snapshots gespeichert.",
                        ),
                    );
                    return;
                }
                egui::Grid::new("snapshots_grid")
                    .striped(true)
                    .min_col_width(90.0)
                    .show(ui, |ui| {
                        for h in ["ID", "Date", "Cash", "Burn", "Runway", "Risks"] {
                            widgets::th(ui, &pal, h);
                        }
                        ui.end_row();
                        for snp in ctx.engine.ws.snapshots.iter().rev() {
                            ui.monospace(&snp.id);
                            ui.label(&snp.created_at);
                            ui.label(format_eur(snp.cash_cents));
                            ui.label(format_eur(snp.burn_cents));
                            ui.label(&snp.runway_label);
                            let c = if snp.open_risks == 0 {
                                pal.good
                            } else {
                                pal.warn
                            };
                            widgets::badge(ui, &pal, &snp.open_risks.to_string(), c);
                            ui.end_row();
                        }
                    });
            },
        );
    }
}
