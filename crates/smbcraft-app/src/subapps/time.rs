//! TimeCraft: log time, watch contract budgets, bill unbilled time.
//!
//! Every change goes through `Command::LogTime`, `DeleteTimeEntry` and
//! `BillTime`. Money figures (time value at the member's rate) are shown
//! only to roles that see the team or invoices; hours to everyone with
//! timesheet access.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use crate::ui::charts;
use crate::ui::widgets;
use chrono::{Datelike, NaiveDate};
use eframe::egui::{self, RichText, Ui};
use smbcraft_core::auth::Permission;
use smbcraft_core::model::format_eur;
use smbcraft_core::timesheet::{hours, parse_duration};
use smbcraft_core::Command;
use std::collections::{BTreeMap, HashMap};

const PAGES: &[SubPage] = &[
    sp(Page::Timesheet, 0, "Week"),
    sp(Page::Timesheet, 1, "Log time"),
    sp(Page::Timesheet, 2, "Budgets & billing"),
];

/// A row of the week grid: a member on a contract ("" = internal time).
type RowKey = (String, String);
/// A cell of the week grid.
type CellKey = (String, String, NaiveDate);

pub struct TimeCraft {
    pub member: String,
    pub date: String,
    pub duration: String,
    pub contract: String,
    pub project: String,
    pub note: String,
    pub billable: bool,
    pub filter_member: String,
    pub week_offset: i64,
    cells: HashMap<CellKey, String>,
    extra_rows: Vec<RowKey>,
    add_member: String,
    add_contract: String,
}

impl Default for TimeCraft {
    fn default() -> Self {
        Self {
            member: String::new(),
            date: String::new(),
            duration: "1:00".into(),
            contract: String::new(),
            project: String::new(),
            note: String::new(),
            billable: true,
            filter_member: String::new(),
            week_offset: 0,
            cells: HashMap::new(),
            extra_rows: Vec::new(),
            add_member: String::new(),
            add_contract: String::new(),
        }
    }
}

enum Act {
    SetCell(CellKey, i64),
    Log,
    Delete(String),
    Bill(String),
}

impl SubApp for TimeCraft {
    fn id(&self) -> &'static str {
        "timecraft"
    }
    fn monogram(&self) -> &'static str {
        "Ti"
    }
    fn title(&self, _locale: AppLocale) -> &'static str {
        "TimeCraft"
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn render(&mut self, ui: &mut Ui, _page: Page, sub: usize, ctx: &mut SmbContext) {
        let mut acts = Vec::new();
        match sub {
            0 => self.week_page(ui, ctx, &mut acts),
            2 => budgets_page(ui, ctx, &mut acts),
            _ => self.log_page(ui, ctx, &mut acts),
        }
        for a in acts {
            self.apply(a, ctx);
        }
    }
}

fn labelled_text(ui: &mut Ui, label: &str, value: &mut String, hint: &str, width: f32) {
    ui.horizontal(|ui| {
        let l = ui.label(label);
        ui.add(
            egui::TextEdit::singleline(value)
                .hint_text(hint)
                .desired_width(width),
        )
        .labelled_by(l.id);
    });
}

fn pick(ui: &mut Ui, id: &str, label: &str, value: &mut String, options: &[(String, String)]) {
    ui.horizontal(|ui| {
        let l = ui.label(label);
        let current = options
            .iter()
            .find(|(v, _)| v == value)
            .map(|(_, s)| s.clone())
            .unwrap_or_default();
        egui::ComboBox::from_id_salt(id)
            .selected_text(current)
            .show_ui(ui, |ui| {
                for (v, s) in options {
                    if ui.selectable_label(v == value, s).clicked() {
                        value.clone_from(v);
                    }
                }
            })
            .response
            .labelled_by(l.id);
    });
}

impl TimeCraft {
    fn apply(&mut self, act: Act, ctx: &mut SmbContext) {
        match act {
            Act::SetCell((member, contract, day), target) => {
                self.cells.remove(&(member.clone(), contract.clone(), day));
                self.set_cell(ctx, &member, &contract, day, target);
            }
            Act::Log => {
                let Some(minutes) = parse_duration(&self.duration) else {
                    ctx.status("Type the time as 1:30, 1.5 or 90m");
                    return;
                };
                let some = |s: &str| (!s.trim().is_empty()).then(|| s.trim().to_string());
                let cmd = Command::LogTime {
                    id: None,
                    member_id: self.member.clone(),
                    date: some(&self.date),
                    minutes,
                    contract_id: some(&self.contract),
                    client_id: None,
                    project: some(&self.project),
                    note: some(&self.note),
                    billable: Some(self.billable && !self.contract.is_empty()),
                };
                if ctx.run_ok(cmd, &format!("Logged {:.1} h", hours(minutes))) {
                    self.note.clear();
                }
            }
            Act::Delete(id) => {
                ctx.run_ok(Command::DeleteTimeEntry { id }, "Time entry deleted");
            }
            Act::Bill(client_id) => {
                let res = ctx.run_cmd(Command::BillTime {
                    client_id,
                    until: None,
                });
                if res["ok"] == true {
                    ctx.status(format!(
                        "Draft invoice {} created from {} h",
                        res["data"]["invoice"]["id"].as_str().unwrap_or_default(),
                        res["data"]["hours"]
                    ));
                    ctx.navigate(Page::Invoices, 0);
                }
            }
        }
    }

    fn log_page(&mut self, ui: &mut Ui, ctx: &mut SmbContext, acts: &mut Vec<Act>) {
        let pal = ctx.pal;
        let role = ctx.engine.role();
        let can_edit = role.has(Permission::EditTime);
        let money = ctx.engine.sees_time_money();
        let members: Vec<(String, String)> = ctx
            .engine
            .ws
            .members
            .iter()
            .filter(|m| m.active)
            .map(|m| (m.id.clone(), m.name.clone()))
            .collect();
        if self.member.is_empty() {
            if let Some((id, _)) = members.first() {
                self.member.clone_from(id);
            }
        }
        let mut contracts = vec![(String::new(), ctx.t("No contract (internal)").to_string())];
        if role.has(Permission::ViewContracts) {
            contracts.extend(
                ctx.engine
                    .ws
                    .contracts
                    .iter()
                    .filter(|c| c.status == smbcraft_core::model::ContractStatus::Active)
                    .map(|c| (c.id.clone(), c.title.clone())),
            );
        }
        let today = ctx.engine.today();
        let week_start = today - chrono::Duration::days(6);
        let week: Vec<(String, f64)> = members
            .iter()
            .map(|(id, name)| {
                let min: i64 = ctx
                    .engine
                    .ws
                    .time_entries
                    .iter()
                    .filter(|e| e.member_id == *id)
                    .filter(|e| {
                        chrono::NaiveDate::parse_from_str(&e.date, "%Y-%m-%d")
                            .is_ok_and(|d| d >= week_start && d <= today)
                    })
                    .map(|e| e.minutes)
                    .sum();
                (name.clone(), hours(min))
            })
            .collect();
        let mut entries: Vec<smbcraft_core::model::TimeEntry> = ctx
            .engine
            .ws
            .time_entries
            .iter()
            .filter(|e| self.filter_member.is_empty() || e.member_id == self.filter_member)
            .cloned()
            .collect();
        entries.sort_by(|a, b| b.date.cmp(&a.date).then(b.id.cmp(&a.id)));
        entries.truncate(80);
        let name_of = |id: &str| {
            members
                .iter()
                .find(|(m, _)| m == id)
                .map_or_else(|| id.to_string(), |(_, n)| n.clone())
        };
        let contract_of = |id: &str| {
            ctx.engine
                .ws
                .contracts
                .iter()
                .find(|c| c.id == id)
                .map(|c| c.title.clone())
                .unwrap_or_default()
        };
        let mut filter_options = vec![(String::new(), ctx.t("Everyone").to_string())];
        filter_options.extend(members.iter().cloned());

        let mut left = Vec::new();
        let mut right = Vec::new();
        widgets::two_up_at(
            ui,
            1100.0,
            |ui| {
                widgets::panel(
                    ui,
                    &pal,
                    ctx.t("Log time"),
                    Some(ctx.t("Time on a contract is billable to its client.")),
                    |ui| {
                        pick(ui, "time_member", ctx.t("Who"), &mut self.member, &members);
                        labelled_text(
                            ui,
                            ctx.t("Day"),
                            &mut self.date,
                            &today.format("%Y-%m-%d").to_string(),
                            120.0,
                        );
                        labelled_text(
                            ui,
                            ctx.t("Time"),
                            &mut self.duration,
                            "1:30, 1.5 or 90m",
                            120.0,
                        );
                        let parsed = parse_duration(&self.duration);
                        match parsed {
                            Some(m) => ui.label(
                                RichText::new(format!("= {:.1} h", hours(m))).color(pal.muted),
                            ),
                            None => ui.label(
                                RichText::new(ctx.t("Type the time as 1:30, 1.5 or 90m"))
                                    .color(pal.bad),
                            ),
                        };
                        pick(
                            ui,
                            "time_contract",
                            ctx.t("Contract"),
                            &mut self.contract,
                            &contracts,
                        );
                        labelled_text(ui, ctx.t("Project"), &mut self.project, "optional", 220.0);
                        labelled_text(ui, ctx.t("Note"), &mut self.note, "what was done", 320.0);
                        ui.add_enabled(
                            !self.contract.is_empty(),
                            egui::Checkbox::new(&mut self.billable, ctx.t("Billable")),
                        );
                        let ok = can_edit && parsed.is_some() && !self.member.is_empty();
                        ui.horizontal(|ui| {
                            let log = egui::Button::new(
                                RichText::new(ctx.t("Log")).color(pal.on_accent).strong(),
                            )
                            .fill(pal.accent);
                            if ui.add_enabled(ok, log).clicked() {
                                left.push(Act::Log);
                            }
                        });
                    },
                );
                ui.add_space(10.0);
                widgets::panel(
                    ui,
                    &pal,
                    ctx.t("Last 7 days"),
                    Some(ctx.t("Hours per person")),
                    |ui| {
                        let items: Vec<(String, f64, egui::Color32)> = week
                            .iter()
                            .enumerate()
                            .map(|(i, (n, h))| (n.clone(), *h, pal.series(i)))
                            .collect();
                        charts::hbars(ui, &pal, &items, &|v| format!("{v:.1} h"));
                    },
                );
            },
            |ui| {
                widgets::panel(
                    ui,
                    &pal,
                    ctx.t("Entries"),
                    Some(ctx.t("Newest first. Billed time is locked to its invoice.")),
                    |ui| {
                        pick(
                            ui,
                            "time_filter",
                            ctx.t("Show"),
                            &mut self.filter_member,
                            &filter_options,
                        );
                        if entries.is_empty() {
                            widgets::empty_state(ui, &pal, ctx.t("No time logged yet."));
                        }
                        for e in &entries {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&e.date).monospace());
                                ui.label(
                                    RichText::new(format!("{:>4.1} h", hours(e.minutes)))
                                        .monospace()
                                        .strong(),
                                );
                                ui.label(name_of(&e.member_id));
                                if !e.invoice_id.is_empty() {
                                    widgets::badge(
                                        ui,
                                        &pal,
                                        &format!("billed {}", e.invoice_id),
                                        pal.good,
                                    );
                                } else if e.billable {
                                    widgets::badge(ui, &pal, "billable", pal.warn);
                                } else {
                                    widgets::badge(ui, &pal, "internal", pal.muted);
                                }
                                if can_edit && e.invoice_id.is_empty() {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Delete").clicked() {
                                                right.push(Act::Delete(e.id.clone()));
                                            }
                                        },
                                    );
                                }
                            });
                            let what = if e.contract_id.is_empty() {
                                e.project.clone()
                            } else {
                                contract_of(&e.contract_id)
                            };
                            let mut parts: Vec<String> = Vec::new();
                            if !what.is_empty() {
                                parts.push(what);
                            }
                            if money {
                                parts.push(format_eur(ctx.engine.time_value_cents(e)));
                            }
                            if !e.note.is_empty() {
                                parts.push(e.note.clone());
                            }
                            if !parts.is_empty() {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(parts.join("  \u{b7}  "))
                                            .size(12.5)
                                            .color(pal.muted),
                                    )
                                    .wrap(),
                                );
                            }
                            ui.add_space(4.0);
                        }
                    },
                );
            },
        );
        acts.extend(left);
        acts.extend(right);
    }
}

fn budgets_page(ui: &mut Ui, ctx: &mut SmbContext, acts: &mut Vec<Act>) {
    let pal = ctx.pal;
    let role = ctx.engine.role();
    let money = ctx.engine.sees_time_money();
    let cost_visible = ctx.engine.sees_time_cost();
    let budgets = if role.has(Permission::ViewContracts) {
        ctx.engine.contract_budgets()
    } else {
        Vec::new()
    };
    let unbilled = if role.has(Permission::ViewClients) {
        ctx.engine.unbilled_time(None)
    } else {
        Vec::new()
    };
    let can_bill = role.has(Permission::EditInvoices);
    let mut right = Vec::new();
    widgets::two_up_at(
        ui,
        1100.0,
        |ui| {
            widgets::panel(
                ui,
                &pal,
                ctx.t("Contract budgets"),
                Some(ctx.t("Value of the time logged against the contract value.")),
                |ui| {
                    if budgets.is_empty() {
                        widgets::empty_state(ui, &pal, ctx.t("No time on contracts yet."));
                    }
                    for b in &budgets {
                        let used = b["used_pct"].as_f64().unwrap_or(0.0);
                        let colour = if used >= 100.0 {
                            pal.bad
                        } else if used >= 80.0 {
                            pal.warn
                        } else {
                            pal.good
                        };
                        widgets::card(ui, &pal, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(b["title"].as_str().unwrap_or_default()).strong(),
                                );
                                widgets::badge(
                                    ui,
                                    &pal,
                                    b["client_name"].as_str().unwrap_or_default(),
                                    pal.info,
                                );
                                widgets::badge(
                                    ui,
                                    &pal,
                                    b["status"].as_str().unwrap_or_default(),
                                    pal.muted,
                                );
                            });
                            charts::meter(
                                ui,
                                &pal,
                                (used / 100.0) as f32,
                                colour,
                                ui.available_width(),
                            );
                            let detail = if money {
                                ctx.t("{hours} h, {value} of {total} ({pct}%)")
                                    .replace("{hours}", &b["hours"].to_string())
                                    .replace("{value}", b["value"].as_str().unwrap_or_default())
                                    .replace(
                                        "{total}",
                                        b["contract_value"].as_str().unwrap_or_default(),
                                    )
                                    .replace("{pct}", &format!("{used:.1}"))
                            } else {
                                ctx.t("{hours} h, {pct}% of the contract value")
                                    .replace("{hours}", &b["hours"].to_string())
                                    .replace("{pct}", &format!("{used:.1}"))
                            };
                            ui.label(RichText::new(detail).size(12.5).color(pal.muted));
                            if cost_visible {
                                let completed = b["status"] == "Completed";
                                let margin = if completed {
                                    b["margin_pct"].as_f64().unwrap_or(0.0)
                                } else {
                                    b["time_margin_pct"].as_f64().unwrap_or(0.0)
                                };
                                let colour = if margin >= 30.0 {
                                    pal.good
                                } else if margin >= 0.0 {
                                    pal.warn
                                } else {
                                    pal.bad
                                };
                                let mut line = if completed {
                                    ctx.t("Cost {cost}, profit {profit} ({pct}% of the contract)")
                                        .replace("{cost}", b["cost"].as_str().unwrap_or_default())
                                        .replace(
                                            "{profit}",
                                            b["profit"].as_str().unwrap_or_default(),
                                        )
                                        .replace("{pct}", &format!("{margin:.1}"))
                                } else {
                                    ctx.t(
                                        "Cost {cost} for time worth {value} ({pct}% margin so far)",
                                    )
                                    .replace("{cost}", b["cost"].as_str().unwrap_or_default())
                                    .replace("{value}", b["value"].as_str().unwrap_or_default())
                                    .replace("{pct}", &format!("{margin:.1}"))
                                };
                                if b["cost_estimated"] == true {
                                    line.push_str(ctx.t(" (estimated: someone has no cost rate)"));
                                }
                                ui.label(RichText::new(line).size(12.5).color(colour));
                            }
                        });
                        ui.add_space(6.0);
                    }
                },
            );
        },
        |ui| {
            widgets::panel(
                ui,
                &pal,
                ctx.t("Unbilled time"),
                Some(ctx.t("Billable time not on an invoice yet, per client.")),
                |ui| {
                    if unbilled.is_empty() {
                        widgets::empty_state(ui, &pal, ctx.t("Everything billable is billed."));
                    }
                    if money && !unbilled.is_empty() {
                        let items: Vec<(String, f64, egui::Color32)> = unbilled
                            .iter()
                            .enumerate()
                            .map(|(i, u)| {
                                (
                                    u["client_name"].as_str().unwrap_or_default().to_string(),
                                    u["value_cents"].as_f64().unwrap_or(0.0) / 100.0,
                                    pal.series(i),
                                )
                            })
                            .collect();
                        charts::hbars(ui, &pal, &items, &charts::eur_short);
                        ui.add_space(6.0);
                    }
                    for u in &unbilled {
                        widgets::card(ui, &pal, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(u["client_name"].as_str().unwrap_or_default())
                                        .strong(),
                                );
                                if money {
                                    widgets::badge(
                                        ui,
                                        &pal,
                                        u["value"].as_str().unwrap_or_default(),
                                        pal.accent,
                                    );
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add_enabled(
                                                can_bill,
                                                egui::Button::new(ctx.t("Bill now")),
                                            )
                                            .clicked()
                                        {
                                            right.push(Act::Bill(
                                                u["client_id"]
                                                    .as_str()
                                                    .unwrap_or_default()
                                                    .to_string(),
                                            ));
                                        }
                                    },
                                );
                            });
                            let detail = ctx
                                .t("{hours} h in {n} entries since {date}")
                                .replace("{hours}", &u["hours"].to_string())
                                .replace("{n}", &u["entries"].to_string())
                                .replace("{date}", u["since"].as_str().unwrap_or_default());
                            ui.label(RichText::new(detail).size(12.5).color(pal.muted));
                        });
                        ui.add_space(6.0);
                    }
                    if !can_bill && !unbilled.is_empty() {
                        ui.label(
                            RichText::new(ctx.t("Billing needs a role that edits invoices."))
                                .size(12.0)
                                .color(pal.muted),
                        );
                    }
                },
            );
        },
    );
    acts.extend(right);
}

fn day_label(ctx: &SmbContext, d: NaiveDate) -> String {
    const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    format!(
        "{} {}",
        ctx.t(DAYS[d.weekday().num_days_from_monday() as usize]),
        d.day()
    )
}

fn hours_text(minutes: i64) -> String {
    if minutes == 0 {
        String::new()
    } else if minutes % 60 == 0 {
        format!("{}", minutes / 60)
    } else {
        format!("{:.2}", minutes as f64 / 60.0)
            .trim_end_matches('0')
            .to_string()
    }
}

impl TimeCraft {
    #[cfg(test)]
    pub fn set_cell_for_test(
        &mut self,
        ctx: &mut SmbContext,
        member: &str,
        contract: &str,
        day: NaiveDate,
        target: i64,
    ) {
        self.set_cell(ctx, member, contract, day, target);
    }

    /// Make a cell hold `target` minutes: log the difference, or remove the
    /// newest unbilled entries of the cell (logging back any excess).
    fn set_cell(
        &mut self,
        ctx: &mut SmbContext,
        member: &str,
        contract: &str,
        day: NaiveDate,
        target: i64,
    ) {
        let date = day.format("%Y-%m-%d").to_string();
        let cell: Vec<smbcraft_core::model::TimeEntry> = ctx
            .engine
            .ws
            .time_entries
            .iter()
            .filter(|e| e.member_id == member && e.contract_id == contract && e.date == date)
            .cloned()
            .collect();
        let current: i64 = cell.iter().map(|e| e.minutes).sum();
        let billed: i64 = cell
            .iter()
            .filter(|e| !e.invoice_id.is_empty())
            .map(|e| e.minutes)
            .sum();
        if target == current {
            return;
        }
        if target < billed {
            ctx.status(format!(
                "{:.1} h of that day are billed and stay",
                hours(billed)
            ));
            return;
        }
        let log = |ctx: &mut SmbContext, minutes: i64| {
            ctx.run_cmd(Command::LogTime {
                id: None,
                member_id: member.to_string(),
                date: Some(date.clone()),
                minutes,
                contract_id: (!contract.is_empty()).then(|| contract.to_string()),
                client_id: None,
                project: None,
                note: Some("Week grid".into()),
                billable: None,
            })["ok"]
                == true
        };
        if target > current {
            if log(ctx, target - current) {
                ctx.status(format!("{} {:.1} h", day_label(ctx, day), hours(target)));
            }
            return;
        }
        let mut to_remove = current - target;
        let mut removed = 0;
        for e in cell.iter().rev().filter(|e| e.invoice_id.is_empty()) {
            if to_remove <= 0 {
                break;
            }
            if ctx.run_cmd(Command::DeleteTimeEntry { id: e.id.clone() })["ok"] != true {
                return;
            }
            to_remove -= e.minutes;
            removed += e.minutes;
        }
        let excess = removed - (current - target);
        if excess > 0 {
            log(ctx, excess);
        }
        ctx.status(format!("{} {:.1} h", day_label(ctx, day), hours(target)));
    }

    fn week_page(&mut self, ui: &mut Ui, ctx: &mut SmbContext, acts: &mut Vec<Act>) {
        let pal = ctx.pal;
        let role = ctx.engine.role();
        let can_edit = role.has(Permission::EditTime);
        let today = ctx.engine.today();
        let monday = today
            - chrono::Duration::days(i64::from(today.weekday().num_days_from_monday()))
            + chrono::Duration::weeks(self.week_offset);
        let days: Vec<NaiveDate> = (0..7).map(|i| monday + chrono::Duration::days(i)).collect();
        let sunday = days[6];
        let members: Vec<(String, String)> = ctx
            .engine
            .ws
            .members
            .iter()
            .filter(|m| m.active)
            .map(|m| (m.id.clone(), m.name.clone()))
            .collect();
        let contracts: Vec<(String, String)> = if role.has(Permission::ViewContracts) {
            ctx.engine
                .ws
                .contracts
                .iter()
                .filter(|c| c.status == smbcraft_core::model::ContractStatus::Active)
                .map(|c| (c.id.clone(), c.title.clone()))
                .collect()
        } else {
            Vec::new()
        };
        // minutes per row and day, and whether any of it is billed
        let mut grid: BTreeMap<RowKey, [(i64, bool); 7]> = BTreeMap::new();
        for e in &ctx.engine.ws.time_entries {
            let Ok(d) = NaiveDate::parse_from_str(&e.date, "%Y-%m-%d") else {
                continue;
            };
            if d < monday || d > sunday {
                continue;
            }
            let i = (d - monday).num_days() as usize;
            let row = grid
                .entry((e.member_id.clone(), e.contract_id.clone()))
                .or_insert([(0, false); 7]);
            row[i].0 += e.minutes;
            row[i].1 |= !e.invoice_id.is_empty();
        }
        for r in &self.extra_rows {
            grid.entry(r.clone()).or_insert([(0, false); 7]);
        }
        let name_of = |id: &str| {
            members
                .iter()
                .find(|(m, _)| m == id)
                .map_or_else(|| id.to_string(), |(_, n)| n.clone())
        };
        let what_of = |id: &str| {
            if id.is_empty() {
                ctx.t("Internal").to_string()
            } else {
                ctx.engine
                    .ws
                    .contracts
                    .iter()
                    .find(|c| c.id == id)
                    .map_or_else(|| id.to_string(), |c| c.title.clone())
            }
        };

        widgets::panel(
            ui,
            &pal,
            &format!(
                "{} {}: {} {} {}",
                ctx.t("Week"),
                monday.iso_week().week(),
                monday.format("%d.%m."),
                ctx.t("to"),
                sunday.format("%d.%m.%Y")
            ),
            Some(ctx.t("Type hours into a cell (1.5, 1:30, 90m). Raising a cell logs the difference; lowering it removes the newest unbilled time of that cell.")),
            |ui| {
                ui.horizontal(|ui| {
                    if ui.button(ctx.t("Previous week")).clicked() {
                        self.week_offset -= 1;
                        self.cells.clear();
                    }
                    if ui.add_enabled(self.week_offset != 0, egui::Button::new(ctx.t("This week"))).clicked() {
                        self.week_offset = 0;
                        self.cells.clear();
                    }
                    if ui.add_enabled(self.week_offset < 0, egui::Button::new(ctx.t("Next week"))).clicked() {
                        self.week_offset += 1;
                        self.cells.clear();
                    }
                });
                ui.add_space(6.0);
                let mut day_ids = Vec::new();
                let mut col_totals = [0i64; 7];
                egui::Grid::new(("week_grid", monday))
                    .striped(true)
                    .spacing(egui::vec2(10.0, 6.0))
                    .min_col_width(56.0)
                    .show(ui, |ui| {
                        ui.scope(|ui| {
                            ui.set_min_width(250.0);
                            ui.label(RichText::new(ctx.t("Who and what")).strong());
                        });
                        for d in &days {
                            let weekend = d.weekday().num_days_from_monday() >= 5;
                            let colour = if *d == today {
                                pal.accent
                            } else if weekend {
                                pal.muted
                            } else {
                                pal.text
                            };
                            day_ids.push(ui.label(RichText::new(day_label(ctx, *d)).strong().color(colour)).id);
                        }
                        ui.label(RichText::new(ctx.t("Total")).strong());
                        ui.end_row();
                        if grid.is_empty() {
                            ui.label(RichText::new(ctx.t("No time this week. Add a row below.")).color(pal.muted));
                            ui.end_row();
                        }
                        for ((member, contract), cells) in &grid {
                            ui.vertical(|ui| {
                                ui.set_min_width(250.0);
                                ui.label(RichText::new(name_of(member)).strong());
                                ui.label(RichText::new(what_of(contract)).size(12.0).color(pal.muted));
                            });
                            let mut row_total = 0;
                            for (i, d) in days.iter().enumerate() {
                                let (minutes, billed) = cells[i];
                                row_total += minutes;
                                col_totals[i] += minutes;
                                let key = (member.clone(), contract.clone(), *d);
                                let future = *d > today;
                                if !can_edit || future {
                                    let t = if minutes > 0 { format!("{:.1}", hours(minutes)) } else { String::new() };
                                    ui.label(RichText::new(t).monospace().color(if billed { pal.good } else { pal.text }));
                                    continue;
                                }
                                let buf = self.cells.entry(key.clone()).or_insert_with(|| hours_text(minutes));
                                let mut edit = egui::TextEdit::singleline(buf).desired_width(48.0).align(egui::Align2::CENTER_CENTER);
                                if billed {
                                    edit = edit.text_color(pal.good);
                                }
                                let resp = ui.add(edit).labelled_by(day_ids[i]);
                                if resp.lost_focus() {
                                    let raw = buf.trim().to_string();
                                    let target = if raw.is_empty() || raw == "0" { Some(0) } else { parse_duration(&raw) };
                                    match target {
                                        Some(t) if t != minutes => acts.push(Act::SetCell(key, t)),
                                        Some(_) => {}
                                        None => *buf = hours_text(minutes),
                                    }
                                } else if !resp.has_focus() && hours_text(minutes) != *buf && parse_duration(buf).is_none_or(|m| m == minutes) {
                                    *buf = hours_text(minutes);
                                }
                            }
                            ui.label(RichText::new(format!("{:.1}", hours(row_total))).monospace().strong());
                            ui.end_row();
                        }
                        ui.label(RichText::new(ctx.t("Per day")).strong());
                        for t in col_totals {
                            ui.label(RichText::new(if t > 0 { format!("{:.1}", hours(t)) } else { String::new() }).monospace().strong());
                        }
                        ui.label(
                            RichText::new(format!("{:.1} h", hours(col_totals.iter().sum())))
                                .monospace()
                                .strong()
                                .color(pal.accent),
                        );
                        ui.end_row();
                    });
                if can_edit {
                    ui.add_space(8.0);
                    if self.add_member.is_empty() {
                        if let Some((id, _)) = members.first() {
                            self.add_member.clone_from(id);
                        }
                    }
                    let mut row_contracts = vec![(String::new(), ctx.t("Internal").to_string())];
                    row_contracts.extend(contracts.iter().cloned());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(ctx.t("Add row:"));
                        pick(ui, "week_add_member", ctx.t("Who"), &mut self.add_member, &members);
                        pick(ui, "week_add_contract", ctx.t("On"), &mut self.add_contract, &row_contracts);
                        if ui.button(ctx.t("Add row")).clicked() && !self.add_member.is_empty() {
                            let key = (self.add_member.clone(), self.add_contract.clone());
                            if !self.extra_rows.contains(&key) {
                                self.extra_rows.push(key);
                            }
                        }
                    });
                }
            },
        );
    }
}
