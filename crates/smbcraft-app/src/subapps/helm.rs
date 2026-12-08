//! HelmCraft: executive overview and the CEO cockpit.

use super::{sp, SubApp, SubPage};
use crate::context::{euros, AppLocale, Page, SmbContext};
use crate::insights;
use crate::ui::charts::{self, eur_short, Series};
use crate::ui::widgets::{self, Kpi};
use craft_biz_ui::app::Shell;
use eframe::egui::{self, RichText, Ui};
use helmcraft_app::HelmApp;
use smbcraft_core::model::format_money;
use smbcraft_core::Command;
use std::path::PathBuf;

const PAGES: &[SubPage] = &[
    sp(Page::Dashboard, 0, "Overview"),
    sp(Page::Dashboard, 1, "HelmCraft Studio"),
    sp(Page::Cockpit, 0, "Treasury & Runway"),
    sp(Page::Cockpit, 1, "Risk Radar"),
    sp(Page::Cockpit, 2, "Briefing & Snapshots"),
];

#[derive(Default)]
pub struct HelmCraft {
    pub snapshot_note: String,
    helm_shell: Option<Shell<HelmApp>>,
    helm_err: Option<String>,
}

impl SubApp for HelmCraft {
    fn id(&self) -> &'static str {
        "helmcraft"
    }
    fn monogram(&self) -> &'static str {
        "He"
    }
    fn title(&self, locale: AppLocale) -> &'static str {
        locale.t("HelmCraft (CEO)")
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn render(&mut self, ui: &mut Ui, page: Page, sub: usize, ctx: &mut SmbContext) {
        match (page, sub) {
            (Page::Dashboard, 1) => self.embedded_studio(ui, ctx),
            (Page::Dashboard, _) => overview(ui, ctx),
            (Page::Cockpit, 1) => risk_radar(ui, ctx),
            (Page::Cockpit, 2) => self.briefing(ui, ctx),
            _ => treasury(ui, ctx),
        }
    }
}

impl HelmCraft {
    fn resolve_db(ctx: &SmbContext) -> PathBuf {
        match &ctx.db_path {
            None => {
                std::env::temp_dir().join(format!("smbcraft_helm_test_{}.db", uuid::Uuid::new_v4()))
            }
            Some(smb_db) => {
                let default_smb_dir = std::env::var("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("smbcraft");
                if smb_db.parent() == Some(default_smb_dir.as_path()) {
                    helmcraft_app::default_db()
                } else {
                    smb_db
                        .parent()
                        .map(|p| p.join("helmcraft.db"))
                        .unwrap_or_else(helmcraft_app::default_db)
                }
            }
        }
    }

    fn embedded_studio(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        if self.helm_shell.is_none() && self.helm_err.is_none() {
            let db = Self::resolve_db(ctx);
            match helmcraft_app::open_embedded(&db) {
                Ok(shell) => self.helm_shell = Some(shell),
                Err(err) => self.helm_err = Some(err),
            }
        }
        if let Some(ref err) = self.helm_err {
            ui.label(
                RichText::new(format!("HelmCraft Studio failed to open: {err}")).color(ctx.pal.bad),
            );
            return;
        }
        if let Some(ref mut shell) = self.helm_shell {
            shell.set_lang_de(ctx.locale == AppLocale::Deutsch);
            shell.set_search(&ctx.search_query);
            shell.show(ui);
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
    let cur = ctx.engine.ws.currency;
    if ctx.live.sources_online > 0 {
        let live = ctx.live.clone();
        let mut refresh_now = false;
        let mut sync_bus_now = false;
        let mut jump: Option<(Page, usize)> = None;
        widgets::panel(
            ui,
            &pal,
            ctx.t("Live Craft Fleet Pulse"),
            Some(&format!(
                "{} embedded craft databases online (auto-refreshed)",
                live.sources_online
            )),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    let chips: &[(&str, String, egui::Color32, Page, usize)] = &[
                        (
                            "BillCraft Receivables",
                            format!(
                                "{} ({} open, {} overdue)",
                                format_money(live.bill_receivables_cents, cur),
                                live.bill_open_invoices,
                                live.bill_overdue_invoices
                            ),
                            if live.bill_overdue_invoices > 0 {
                                pal.bad
                            } else {
                                pal.good
                            },
                            Page::Invoices,
                            0,
                        ),
                        (
                            "GainCraft ARR",
                            format!(
                                "{} ({} accounts, {} at risk)",
                                format_money(live.gain_arr_cents, cur),
                                live.gain_active_accounts,
                                live.gain_at_risk
                            ),
                            if live.gain_at_risk > 0 {
                                pal.warn
                            } else {
                                pal.accent
                            },
                            Page::Clients,
                            0,
                        ),
                        (
                            "SpendCraft Claims",
                            format!(
                                "{} pending ({})",
                                live.spend_pending_claims,
                                format_money(live.spend_total_cents, cur)
                            ),
                            if live.spend_pending_claims > 0 {
                                pal.warn
                            } else {
                                pal.info
                            },
                            Page::Expenses,
                            0,
                        ),
                        (
                            "TaskCraft Open",
                            format!("{} issues", live.task_open_issues),
                            pal.accent,
                            Page::Tasks,
                            0,
                        ),
                        (
                            "DeskCraft Tickets",
                            format!("{} open", live.desk_open_tickets),
                            if live.desk_open_tickets > 0 {
                                pal.warn
                            } else {
                                pal.good
                            },
                            Page::Helpdesk,
                            0,
                        ),
                        (
                            "StockCraft Low SKU",
                            format!(
                                "{} alerts ({} assets)",
                                live.stock_low_items, live.asset_total
                            ),
                            if live.stock_low_items > 0 {
                                pal.bad
                            } else {
                                pal.good
                            },
                            Page::Catalog,
                            0,
                        ),
                        (
                            "TeamCraft",
                            format!(
                                "{} staff, {} leave, {} AZG",
                                live.team_employees,
                                live.team_pending_leave,
                                live.team_azg_violations
                            ),
                            if live.team_azg_violations > 0 {
                                pal.bad
                            } else {
                                pal.info
                            },
                            Page::Team,
                            0,
                        ),
                    ];
                    for (label, val, col, page, sub) in chips {
                        let resp = ui.button(RichText::new(format!("{label}: {val}")).color(*col));
                        if resp.clicked() {
                            jump = Some((*page, *sub));
                        }
                    }
                    if ui.button(ctx.t("Refresh Live Fleet")).clicked() {
                        refresh_now = true;
                    }
                    if ui
                        .button(ctx.t("Sync Craft Bus"))
                        .on_hover_text(ctx.t("Import waiting craft-biz / ShopCraft bus events and refresh live fleet telemetry"))
                        .clicked()
                    {
                        sync_bus_now = true;
                    }
                });
            },
        );
        ui.add_space(10.0);
        if sync_bus_now {
            let res = ctx.run_cmd(Command::WatchBus {
                root: None,
                dry_run: false,
            });
            ctx.refresh_live_metrics();
            if res["ok"] == true {
                let events = res["data"]["events"].as_array().map_or(0, Vec::len);
                ctx.status(format!(
                    "Craft Bus synced ({events} new events processed) & {} live craft DBs refreshed.",
                    ctx.live.sources_online
                ));
            }
        }
        if refresh_now {
            ctx.refresh_live_metrics();
        }
        if let Some((p, s)) = jump {
            ctx.navigate(p, s);
        }
    }
    let s = ctx.summary.clone();
    let flow = insights::monthly_flow(&ctx.engine.workspace_view(), 6, today(), ctx.locale);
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
                title: ctx.t("Paid Revenue"),
                value: format_money(s.paid_revenue_cents, cur),
                accent: pal.good,
                trend: Some(&paid),
                hint: Some("Open invoices".into()),
            },
            Page::Invoices,
            0,
        ),
        (
            Kpi {
                title: ctx.t("Outstanding"),
                value: format_money(s.outstanding_cents, cur),
                accent: pal.warn,
                trend: Some(&due),
                hint: Some("Open receivables".into()),
            },
            Page::Invoices,
            1,
        ),
        (
            Kpi {
                title: ctx.t("Total Expenses"),
                value: format_money(s.total_expenses_cents, cur),
                accent: pal.bad,
                trend: Some(&exp),
                hint: Some("Open expenses".into()),
            },
            Page::Expenses,
            0,
        ),
        (
            Kpi {
                title: ctx.t("Net Cashflow"),
                value: format_money(s.net_cashflow_cents, cur),
                accent: pal.accent,
                trend: Some(&net),
                hint: Some("Open treasury".into()),
            },
            Page::Cockpit,
            0,
        ),
        (
            Kpi {
                title: ctx.t("Active Contracts"),
                value: format_money(s.active_contract_value_cents, cur),
                accent: pal.info,
                trend: None,
                hint: Some("Open contracts".into()),
            },
            Page::Contracts,
            0,
        ),
        (
            Kpi {
                title: ctx.t("Bank Cash"),
                value: format_money(s.total_cash_cents, cur),
                accent: pal.series(6),
                trend: Some(&cash),
                hint: Some("Open accounts".into()),
            },
            Page::Accounts,
            0,
        ),
        (
            Kpi {
                title: ctx.t("Asset Value"),
                value: format_money(s.total_asset_value_cents, cur),
                accent: pal.series(4),
                trend: None,
                hint: Some("Open assets".into()),
            },
            Page::Assets,
            0,
        ),
        (
            Kpi {
                title: ctx.t("Open Tasks"),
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
                ctx.t("Cash flow, last 6 months"),
                Some(ctx.t("Invoices by due month, expenses by date")),
                |ui| {
                    charts::columns(
                        ui,
                        &pal,
                        &labels,
                        &[
                            Series {
                                name: ctx.t("Paid"),
                                color: pal.good,
                                values: &paid,
                            },
                            Series {
                                name: ctx.t("Due"),
                                color: pal.warn,
                                values: &due,
                            },
                            Series {
                                name: ctx.t("Expenses"),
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
                ctx.t("Spending mix"),
                Some(ctx.t("Expenses by category")),
                |ui| {
                    let items: Vec<_> = insights::expenses_by_category(&ctx.engine.ws)
                        .into_iter()
                        .enumerate()
                        .map(|(i, (l, v))| (l, euros(v), pal.series(i)))
                        .collect();
                    charts::donut(ui, &pal, &items, 190.0, ctx.t("spent"), &eur_short);
                },
            );
        },
    );
    ui.add_space(10.0);
    widgets::two_up(
        ui,
        |ui| {
            widgets::panel(ui, &pal, ctx.t("Receivables aging"), None, |ui| {
                let b = insights::receivables_aging(&ctx.engine.workspace_view(), today());
                let colors = [pal.good, pal.warn, pal.series(5), pal.bad];
                let items: Vec<_> = insights::AGING_LABELS
                    .iter()
                    .zip(b)
                    .zip(colors)
                    .map(|((l, v), c)| (l.to_string(), euros(v), c))
                    .collect();
                charts::hbars(ui, &pal, &items, &eur_short);
            });
        },
        |ui| {
            widgets::panel(ui, &pal, ctx.t("Delivery & people"), None, |ui| {
                ui.horizontal(|ui| {
                    charts::ring(
                        ui,
                        &pal,
                        insights::task_completion(&ctx.engine.workspace_view()),
                        pal.accent,
                        120.0,
                        ctx.t("tasks done"),
                    );
                    ui.add_space(12.0);
                    charts::ring(
                        ui,
                        &pal,
                        insights::onboarding_completion(&ctx.engine.ws),
                        pal.good,
                        120.0,
                        ctx.t("onboarding"),
                    );
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} {}",
                                s.active_member_count,
                                ctx.t("active team members")
                            ))
                            .color(pal.text),
                        );
                        ui.label(
                            RichText::new(format!("{} {}", s.client_count, ctx.t("clients")))
                                .color(pal.text),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} {}",
                                s.product_count,
                                ctx.t("SKUs in catalog")
                            ))
                            .color(pal.text),
                        );
                        ui.label(
                            RichText::new(format!("{} {}", s.wiki_page_count, ctx.t("SOPs")))
                                .color(pal.text),
                        );
                    });
                });
            });
        },
    );
    ui.add_space(10.0);
    widgets::panel(ui, &pal, ctx.t("Quick actions"), None, |ui| {
        ui.horizontal_wrapped(|ui| {
            if widgets::primary(ui, &pal, ctx.t("+ New Invoice")).clicked() {
                ctx.navigate(Page::Invoices, 0);
            }
            if ui.button(ctx.t("+ Log Expense")).clicked() {
                ctx.navigate(Page::Expenses, 0);
            }
            if ui.button(ctx.t("Open CEO Cockpit")).clicked() {
                ctx.navigate(Page::Cockpit, 0);
            }
            if ui.button(ctx.t("Copy Invoices CSV")).clicked() {
                let res = ctx.run_cmd(Command::ExportCsv {
                    entity: "invoices".into(),
                });
                if let Some(csv) = res["data"]["csv"].as_str() {
                    ui.ctx().copy_text(csv.to_string());
                    ctx.status("Copied invoices CSV to clipboard.");
                }
            }
        });
    });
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
    let cur = ctx.engine.ws.currency;
    let kpis = [
        Kpi {
            title: ctx.t("Treasury Cash"),
            value: format_money(s.total_cash_cents, cur),
            accent: pal.accent,
            trend: Some(&cash),
            hint: None,
        },
        Kpi {
            title: ctx.t("Monthly Burn"),
            value: format_money(s.total_expenses_cents, cur),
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
            title: ctx.t("Open Risks"),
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
                ctx.t("Cash vs. burn"),
                Some(ctx.t("Saved snapshots and the live position")),
                |ui| {
                    charts::line(
                        ui,
                        &pal,
                        &labels,
                        &[
                            Series {
                                name: ctx.t("Cash"),
                                color: pal.accent,
                                values: &cash,
                            },
                            Series {
                                name: ctx.t("Burn"),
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
            widgets::panel(ui, &pal, ctx.t("Cash by account"), None, |ui| {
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
        ctx.t("Executive risk radar"),
        Some(ctx.t("Computed from receivables, tasks and cash")),
        |ui| {
            ui.horizontal(|ui| {
                let (txt, col) = if risks.is_empty() {
                    (ctx.t("All clear"), pal.good)
                } else {
                    (ctx.t("Attention needed"), pal.warn)
                };
                widgets::badge(ui, &pal, &format!("{txt}: {}", risks.len()), col);
            });
            ui.add_space(6.0);
            if risks.is_empty() {
                widgets::empty_state(ui, &pal, ctx.t("No open executive risks detected."));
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
                            widgets::badge(ui, &pal, ctx.t("Risk"), pal.warn);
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
        widgets::panel(ui, &pal, ctx.t("Board briefing"), None, |ui| {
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
                        .hint_text(ctx.t("Optional CEO note for snapshot...")),
                );
                if widgets::primary(ui, &pal, ctx.t("Save Executive Snapshot")).clicked() {
                    let note =
                        Some(self.snapshot_note.trim().to_string()).filter(|n| !n.is_empty());
                    if ctx.run_ok(
                        Command::SaveSnapshot { note },
                        "Saved executive snapshot to SQLite.",
                    ) {
                        self.snapshot_note.clear();
                    }
                }
                if ui.button(ctx.t("Copy Briefing")).clicked() {
                    ui.ctx().copy_text(briefing.clone());
                    ctx.status("Copied board briefing to clipboard.");
                }
            });
        });
        ui.add_space(10.0);
        widgets::panel(ui, &pal, ctx.t("Snapshot history"), None, |ui| {
            if ctx.engine.ws.snapshots.is_empty() {
                widgets::empty_state(ui, &pal, ctx.t("No snapshots saved yet."));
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
                    let cur = ctx.engine.ws.currency;
                    for snp in ctx.engine.ws.snapshots.iter().rev() {
                        ui.monospace(&snp.id);
                        ui.label(&snp.created_at);
                        ui.label(format_money(snp.cash_cents, cur));
                        ui.label(format_money(snp.burn_cents, cur));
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
        });
    }
}
