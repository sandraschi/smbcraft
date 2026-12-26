//! The Overview page: key figures, what needs attention, cash flow, and one
//! tile per embedded craft. It draws the copies kept in [`SmbContext`] and
//! opens no database itself.

use crate::context::{euros, Page, SmbContext};
use crate::insights;
use crate::ui::charts::{self, Series};
use crate::ui::theme::Palette;
use crate::ui::widgets::{self, Kpi};
use eframe::egui::{Color32, RichText, Ui};
use smbcraft_core::attention::{AttentionItem, AttentionKind, Severity};
use smbcraft_core::auth::Permission;
use smbcraft_core::backup_state::ProblemKind;
use smbcraft_core::Command;

/// Rows shown before "Show all".
const ATTENTION_ROWS: usize = 6;

pub(super) fn to_f(v: &[i64]) -> Vec<f64> {
    v.iter().map(|c| euros(*c)).collect()
}

/// Page and section where an item can be dealt with.
pub fn attention_target(item: &AttentionItem) -> (Page, usize) {
    match item.kind {
        AttentionKind::UnreadableData | AttentionKind::UncountedRecords => {
            let page = match item.subject.as_str() {
                "BillCraft" => Page::Invoices,
                "BuchCraft" => Page::Bookkeeping,
                "ContractCraft" => Page::Contracts,
                "StockCraft" => Page::Catalog,
                "TaskCraft" => Page::Tasks,
                "SpendCraft" => Page::Expenses,
                "GainCraft" => Page::Clients,
                "DeskCraft" => Page::Helpdesk,
                "AssetCraft" => Page::Assets,
                "HireCraft" => Page::Hiring,
                _ => Page::Team,
            };
            (page, 0)
        }
        AttentionKind::Backup => (Page::Backup, 0),
        AttentionKind::ShortRunway => (Page::Cockpit, 0),
        AttentionKind::OverdueInvoice | AttentionKind::DraftInvoices => (Page::Invoices, 0),
        AttentionKind::ExpiredContract | AttentionKind::ContractRenewal => (Page::Contracts, 0),
        AttentionKind::LowStock => (Page::Catalog, 0),
        AttentionKind::HighPriorityTask => (Page::Tasks, 0),
        AttentionKind::WaitingRun => (Page::Workflows, 1),
        AttentionKind::AccountsAtRisk => (Page::Clients, 0),
        AttentionKind::ExpenseClaims => (Page::Expenses, 0),
        AttentionKind::WorkingTimeFindings | AttentionKind::LeaveRequests => (Page::Team, 0),
        AttentionKind::OpenTickets => (Page::Helpdesk, 0),
    }
}

/// The item in the interface language.
pub fn attention_text(item: &AttentionItem, ctx: &SmbContext) -> String {
    let days = |one: &'static str, many: &'static str| {
        let n = item.days.unwrap_or(0);
        format!("{n} {}", ctx.t(if n == 1 { one } else { many }))
    };
    let count = item.count.unwrap_or(0);
    let subject = &item.subject;
    match item.kind {
        AttentionKind::UnreadableData => format!(
            "{subject}: {}",
            ctx.t("data cannot be read, missing from all figures")
        ),
        AttentionKind::UncountedRecords => format!(
            "{subject}: {count} {}",
            ctx.t("records not in your figures (EUR and Austrian VAT only)")
        ),
        AttentionKind::Backup => match (ProblemKind::from_text(&item.message), subject.as_str()) {
            (Some(kind), "") => ctx.t(kind.text()).to_string(),
            (Some(kind), _) => format!("{}: {}", ctx.t("Backup"), ctx.t(kind.text())),
            (None, _) => item.message.clone(),
        },
        AttentionKind::ShortRunway => {
            format!("{}: {}", ctx.t("Cash runway"), days("day", "days"))
        }
        AttentionKind::OverdueInvoice => {
            format!("{subject}: {}", days("day overdue", "days overdue"))
        }
        AttentionKind::ContractRenewal => format!(
            "{subject}: {}",
            days("day until renewal", "days until renewal")
        ),
        AttentionKind::ExpiredContract => format!(
            "{subject}: {}",
            days(
                "day since the contract ended",
                "days since the contract ended"
            )
        ),
        AttentionKind::LowStock => {
            format!("{subject}: {count} {}", ctx.t("left in stock"))
        }
        AttentionKind::HighPriorityTask => {
            format!("{} {subject}", ctx.t("High-priority task:"))
        }
        AttentionKind::WaitingRun => format!("{} {subject}", ctx.t("Workflow is waiting:")),
        AttentionKind::DraftInvoices => {
            format!("{}: {count}", ctx.t("Draft invoices not sent"))
        }
        AttentionKind::AccountsAtRisk => {
            format!("{}: {count}", ctx.t("Client accounts at risk"))
        }
        AttentionKind::ExpenseClaims => {
            format!("{}: {count}", ctx.t("Expense claims to approve"))
        }
        AttentionKind::LeaveRequests => {
            format!("{}: {count}", ctx.t("Leave requests to decide"))
        }
        AttentionKind::WorkingTimeFindings => {
            format!("{}: {count}", ctx.t("Open working-time findings"))
        }
        AttentionKind::OpenTickets => {
            format!("{}: {count}", ctx.t("Open support tickets"))
        }
    }
}

fn severity_style(severity: Severity, pal: &Palette) -> (&'static str, Color32) {
    match severity {
        Severity::Urgent => ("Urgent", pal.bad),
        Severity::Soon => ("Soon", pal.warn),
        Severity::Note => ("Note", pal.info),
    }
}

/// Buttons at the right end of the page header.
pub(super) fn header_actions(ui: &mut Ui, ctx: &mut SmbContext) {
    let pal = ctx.pal;
    // Laid out from the right.
    if ctx.can_view(Page::Invoices) && widgets::primary(ui, &pal, ctx.t("+ New Invoice")).clicked()
    {
        ctx.navigate(Page::Invoices, 0);
    }
    if ctx.can_view(Page::Expenses) && ui.button(ctx.t("+ Log Expense")).clicked() {
        ctx.navigate(Page::Expenses, 0);
    }
    if ctx.can_view(Page::Cockpit) && ui.button(ctx.t("Open CEO Cockpit")).clicked() {
        ctx.navigate(Page::Cockpit, 0);
    }
    // Restored 2026-12-22: the old Overview's only way to get invoices as CSV.
    if ctx.can_view(Page::Invoices) && ui.button(ctx.t("Copy Invoices CSV")).clicked() {
        let res = ctx.run_cmd(Command::ExportCsv {
            entity: "invoices".into(),
        });
        if let Some(csv) = res["data"]["csv"].as_str() {
            ui.ctx().copy_text(csv.to_string());
            ctx.status(ctx.t("Copied invoices CSV to clipboard."));
        }
    }
}

pub(super) fn overview(ui: &mut Ui, ctx: &mut SmbContext, show_all: &mut bool) {
    let flow = insights::monthly_flow(&ctx.view, 6, ctx.engine.today(), ctx.locale);
    let paid = to_f(&flow.paid);
    let due = to_f(&flow.due);
    let exp = to_f(&flow.expenses);

    key_figures(ui, ctx, &paid, &due, &exp);
    ui.add_space(4.0);
    let pal = ctx.pal;
    let cur = ctx.engine.ws.currency;
    let short = move |v: f64| charts::money_short(v, cur);
    {
        let mut go = None;
        let ctx: &SmbContext = ctx;
        widgets::two_up(
            ui,
            |ui| go = attention_panel(ui, ctx, show_all),
            |ui| {
                widgets::panel(
                    ui,
                    &pal,
                    ctx.t("Cash flow, last 6 months"),
                    Some(if ctx.summary.lacks(&["BillCraft", "BuchCraft"]) {
                        ctx.t("Incomplete: some data cannot be read")
                    } else {
                        ctx.t("Invoices by due month, expenses by date")
                    }),
                    |ui| {
                        let series = [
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
                        ];
                        charts::columns(ui, &pal, &flow.labels, &series, 206.0, &short);
                    },
                );
            },
        );
        go
    }
    .into_iter()
    .for_each(|(p, s)| ctx.navigate(p, s));
    ui.add_space(12.0);
    if !(ctx.live.online.is_empty() && ctx.live.unreadable.is_empty()) {
        craft_tiles(ui, ctx);
        ui.add_space(12.0);
    }
    let ctx: &SmbContext = ctx;
    widgets::two_up(
        ui,
        |ui| {
            widgets::panel(
                ui,
                &pal,
                ctx.t("Spending mix"),
                Some(ctx.t("Expenses by category")),
                |ui| {
                    let items: Vec<_> = insights::expenses_by_category(&ctx.view)
                        .into_iter()
                        .enumerate()
                        .map(|(i, (l, v))| (l, euros(v), pal.series(i)))
                        .collect();
                    if items.is_empty() {
                        ui.label(ctx.t("No expenses recorded yet."));
                    } else {
                        charts::donut(ui, &pal, &items, 190.0, ctx.t("spent"), &short);
                    }
                },
            );
        },
        |ui| {
            widgets::panel(ui, &pal, ctx.t("Receivables aging"), None, |ui| {
                let b = insights::receivables_aging(&ctx.view, ctx.engine.today());
                let colors = [pal.good, pal.warn, pal.series(5), pal.bad];
                let items: Vec<_> = insights::AGING_LABELS
                    .iter()
                    .zip(b)
                    .zip(colors)
                    .map(|((l, v), c)| (ctx.t(l).to_string(), euros(v), c))
                    .collect();
                charts::hbars(ui, &pal, &items, &short);
            });
            ui.add_space(12.0);
            delivery_panel(ui, ctx);
        },
    );
}

fn key_figures(ui: &mut Ui, ctx: &mut SmbContext, paid: &[f64], due: &[f64], exp: &[f64]) {
    let pal = ctx.pal;
    let s = &ctx.summary;
    let net: Vec<f64> = paid.iter().zip(exp).map(|(p, e)| p - e).collect();
    let runway = ctx.runway();
    let tile = |title: &'static str, value: String, accent: Color32| Kpi {
        title: ctx.t(title),
        value,
        accent,
        trend: None,
        note: None,
        hint: None,
    };
    let tiles = [
        (
            Kpi {
                trend: (!s.lacks(&["BillCraft"])).then_some(paid),
                hint: Some(ctx.t("Open invoices").into()),
                ..tile(
                    "Paid Revenue",
                    ctx.figure(&["BillCraft"], s.paid_revenue_cents),
                    pal.good,
                )
            },
            Page::Invoices,
        ),
        (
            Kpi {
                trend: (!s.lacks(&["BillCraft"])).then_some(due),
                hint: Some(ctx.t("Open receivables").into()),
                ..tile(
                    "Outstanding",
                    ctx.figure(&["BillCraft"], s.outstanding_cents),
                    pal.warn,
                )
            },
            Page::Invoices,
        ),
        (
            Kpi {
                trend: (!s.lacks(&["BuchCraft"])).then_some(exp),
                hint: Some(ctx.t("Open expenses").into()),
                ..tile(
                    "Total Expenses",
                    ctx.figure(&["BuchCraft"], s.total_expenses_cents),
                    pal.bad,
                )
            },
            Page::Expenses,
        ),
        (
            Kpi {
                trend: (!s.lacks(&["BillCraft", "BuchCraft"])).then_some(net.as_slice()),
                hint: Some(ctx.t("Open treasury").into()),
                ..tile(
                    "Net Cashflow",
                    ctx.figure(&["BillCraft", "BuchCraft"], s.net_cashflow_cents),
                    pal.accent,
                )
            },
            Page::Cockpit,
        ),
        (
            Kpi {
                note: Some(format!("{}: {runway}", ctx.t("Runway"))),
                hint: Some(ctx.t("Open accounts").into()),
                ..tile("Bank Cash", ctx.money(s.total_cash_cents), pal.series(6))
            },
            Page::Accounts,
        ),
        (
            Kpi {
                note: Some(format!("{} {}", s.contract_count, ctx.t("contracts"))),
                hint: Some(ctx.t("Open contracts").into()),
                ..tile(
                    "Active Contracts",
                    ctx.figure(&["ContractCraft"], s.active_contract_value_cents),
                    pal.info,
                )
            },
            Page::Contracts,
        ),
        (
            Kpi {
                note: Some(format!(
                    "{} {}",
                    ctx.engine.ws.assets.len(),
                    ctx.t("assets")
                )),
                hint: Some(ctx.t("Open assets").into()),
                ..tile(
                    "Asset Value",
                    ctx.money(s.total_asset_value_cents),
                    pal.series(4),
                )
            },
            Page::Assets,
        ),
        (
            Kpi {
                note: Some(if ctx.view.tasks.is_empty() {
                    ctx.t("no tasks yet").to_string()
                } else {
                    let done = ctx.view.tasks.iter().filter(|t| t.done).count();
                    format!("{done} {}", ctx.t("done"))
                }),
                hint: Some(ctx.t("Open task board").into()),
                ..tile("Open Tasks", s.open_task_count.to_string(), pal.series(5))
            },
            Page::Tasks,
        ),
    ];
    let (visible, pages): (Vec<_>, Vec<_>) =
        tiles.into_iter().filter(|(_, p)| ctx.can_view(*p)).unzip();
    if let Some(i) = widgets::kpi_row(ui, &pal, &visible) {
        ctx.navigate(pages[i], 0);
    }
}

fn attention_panel(ui: &mut Ui, ctx: &SmbContext, show_all: &mut bool) -> Option<(Page, usize)> {
    let pal = ctx.pal;
    // The list is limited to the role when it is computed; this also covers a
    // role changed since then.
    let items: Vec<&AttentionItem> = ctx
        .attention
        .iter()
        .filter(|i| ctx.can_view(attention_target(i).0))
        .collect();
    let urgent = items
        .iter()
        .filter(|i| i.severity == Severity::Urgent)
        .count();
    let mut go = None;
    let subtitle = format!(
        "{} {}, {urgent} {}",
        items.len(),
        ctx.t("open"),
        ctx.t("urgent")
    );
    widgets::panel(ui, &pal, ctx.t("Needs attention"), Some(&subtitle), |ui| {
        if items.is_empty() {
            widgets::badge(ui, &pal, ctx.t("All clear"), pal.good);
            widgets::empty_state(ui, &pal, ctx.t("Nothing is late, low or waiting for you."));
            return;
        }
        ui.spacing_mut().item_spacing.y = 4.0;
        let shown = if *show_all {
            items.len()
        } else {
            ATTENTION_ROWS
        };
        for item in items.iter().take(shown) {
            let (tag, color) = severity_style(item.severity, &pal);
            let amount = item.amount_cents.map(|c| ctx.money(c)).unwrap_or_default();
            let row = widgets::list_row(
                ui,
                &pal,
                (ctx.t(tag), color),
                &attention_text(item, ctx),
                &amount,
            );
            if row.on_hover_text(&item.message).clicked() {
                go = Some(attention_target(item));
            }
        }
        if items.len() > ATTENTION_ROWS {
            let label = if *show_all {
                ctx.t("Show fewer").to_string()
            } else {
                format!("{} ({})", ctx.t("Show all"), items.len())
            };
            if ui.button(label).clicked() {
                *show_all = !*show_all;
            }
        }
    });
    go
}

/// One tile per embedded craft with live data the role may see.
fn craft_tiles(ui: &mut Ui, ctx: &mut SmbContext) {
    let pal = ctx.pal;
    let live = &ctx.live;
    let flag = |n: usize, color: Color32| if n > 0 { color } else { pal.good };
    let tiles: Vec<(widgets::Stat, Page)> = [
        (
            "BillCraft",
            ctx.euros(live.bill_receivables_cents),
            format!(
                "{} {}, {} {}",
                live.bill_open_invoices,
                ctx.t("open"),
                live.bill_overdue_invoices,
                ctx.t("overdue")
            ),
            flag(live.bill_overdue_invoices, pal.bad),
            Page::Invoices,
        ),
        (
            "GainCraft",
            format!("{} ARR", ctx.money(live.gain_arr_cents)),
            format!(
                "{} {}, {} {}",
                live.gain_active_accounts,
                ctx.t("accounts"),
                live.gain_at_risk,
                ctx.t("at risk")
            ),
            flag(live.gain_at_risk, pal.warn),
            Page::Clients,
        ),
        (
            "SpendCraft",
            format!("{} {}", live.spend_pending_claims, ctx.t("claims")),
            format!(
                "{} {}",
                ctx.money(live.spend_total_cents),
                ctx.t("logged in total")
            ),
            flag(live.spend_pending_claims, pal.warn),
            Page::Expenses,
        ),
        (
            "TaskCraft",
            format!("{} {}", live.task_open_issues, ctx.t("open")),
            ctx.t("issues").to_string(),
            pal.accent,
            Page::Tasks,
        ),
        (
            "DeskCraft",
            format!("{} {}", live.desk_open_tickets, ctx.t("open")),
            ctx.t("support tickets").to_string(),
            flag(live.desk_open_tickets, pal.warn),
            Page::Helpdesk,
        ),
        (
            "StockCraft",
            format!("{} {}", live.stock_low_items, ctx.t("low")),
            ctx.t("items at or below minimum").to_string(),
            flag(live.stock_low_items, pal.bad),
            Page::Catalog,
        ),
        (
            "TeamCraft",
            format!("{} {}", live.team_employees, ctx.t("people")),
            format!(
                "{} {}, {} {}",
                live.team_pending_leave,
                ctx.t("leave requests"),
                live.team_azg_violations,
                ctx.t("AZG findings")
            ),
            flag(live.team_azg_violations, pal.bad),
            Page::Team,
        ),
        (
            "HireCraft",
            format!("{} {}", live.hire_open_reqs, ctx.t("open")),
            ctx.t("positions").to_string(),
            pal.info,
            Page::Hiring,
        ),
    ]
    .into_iter()
    .filter(|t| ctx.can_view(t.4))
    .map(|(title, value, detail, color, page)| {
        let (value, detail, color) = if live.can_read(title) {
            (value, detail, color)
        } else {
            (
                ctx.t("Unreadable").to_string(),
                ctx.t("its data cannot be read").to_string(),
                pal.bad,
            )
        };
        (
            widgets::Stat {
                title,
                value,
                detail,
                color,
            },
            page,
        )
    })
    .collect();
    if tiles.is_empty() {
        return;
    }
    let subtitle = format!("{} {}", live.online.len(), ctx.t("databases online"));
    let (mut refresh, mut sync, mut go) = (false, false, None);
    let may_sync = ctx.engine.role().has(Permission::EditWorkflows);
    widgets::panel_with(
        ui,
        &pal,
        ctx.t("Embedded crafts"),
        Some(&subtitle),
        |ui| {
            sync = may_sync
                && ui
                .button(ctx.t("Sync Craft Bus"))
                .on_hover_text(ctx.t("Import waiting craft-biz / ShopCraft bus events and refresh live fleet telemetry"))
                .clicked();
            refresh = ui.button(ctx.t("Refresh Live Fleet")).clicked();
        },
        |ui| {
            let (stats, pages): (Vec<_>, Vec<_>) = tiles.into_iter().unzip();
            go = widgets::stat_grid(ui, &pal, &stats).map(|i| pages[i]);
        },
    );
    if sync {
        sync_bus(ctx);
    } else if refresh {
        ctx.refresh_live_metrics();
        ctx.status(ctx.t("Live figures refreshed."));
    }
    if let Some(page) = go {
        ctx.navigate(page, 0);
    }
}

/// Take in what the embedded crafts put on the bus and refresh the figures.
pub fn sync_bus(ctx: &mut SmbContext) {
    let res = ctx.run_cmd(Command::WatchBus {
        root: None,
        dry_run: false,
    });
    ctx.refresh_live_metrics();
    if res["ok"] == true {
        let events = res["data"]["events"].as_array().map_or(0, Vec::len);
        ctx.status(format!(
            "{} {events}",
            ctx.t("Craft bus synced. New events:")
        ));
    }
}

fn delivery_panel(ui: &mut Ui, ctx: &SmbContext) {
    let pal = ctx.pal;
    let s = &ctx.summary;
    widgets::panel(ui, &pal, ctx.t("Delivery & people"), None, |ui| {
        ui.horizontal_wrapped(|ui| {
            // Without tasks or onboarding steps there is no share to show.
            if !ctx.view.tasks.is_empty() {
                charts::ring(
                    ui,
                    &pal,
                    insights::task_completion(&ctx.view),
                    pal.accent,
                    124.0,
                    ctx.t("tasks done"),
                );
                ui.add_space(8.0);
            }
            let onboarding = ctx
                .engine
                .ws
                .members
                .iter()
                .any(|m| m.active && !m.onboarding_steps.is_empty());
            if onboarding {
                charts::ring(
                    ui,
                    &pal,
                    insights::onboarding_completion(&ctx.engine.ws),
                    pal.good,
                    124.0,
                    ctx.t("onboarding"),
                );
                ui.add_space(8.0);
            }
            ui.vertical(|ui| {
                for (n, what) in [
                    (s.active_member_count, ctx.t("active team members")),
                    (s.client_count, ctx.t("clients")),
                    (s.product_count, ctx.t("SKUs in catalog")),
                    (s.wiki_page_count, ctx.t("SOPs")),
                ] {
                    ui.label(RichText::new(format!("{n} {what}")).color(pal.text));
                }
            });
        });
    });
}
