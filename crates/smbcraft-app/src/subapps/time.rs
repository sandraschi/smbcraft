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
use eframe::egui::{self, RichText, Ui};
use smbcraft_core::auth::Permission;
use smbcraft_core::model::format_eur;
use smbcraft_core::timesheet::{hours, parse_duration};
use smbcraft_core::Command;

const PAGES: &[SubPage] = &[
    sp(Page::Timesheet, 0, "Log time"),
    sp(Page::Timesheet, 1, "Budgets & billing"),
];

pub struct TimeCraft {
    pub member: String,
    pub date: String,
    pub duration: String,
    pub contract: String,
    pub project: String,
    pub note: String,
    pub billable: bool,
    pub filter_member: String,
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
        }
    }
}

enum Act {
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
        if sub == 1 {
            budgets_page(ui, ctx, &mut acts);
        } else {
            self.log_page(ui, ctx, &mut acts);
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
