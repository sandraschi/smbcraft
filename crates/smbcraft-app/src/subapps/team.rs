//! TeamCraft + HireCraft: directory, onboarding and the employee card.

use super::{sp, SubApp, SubPage};
use crate::context::{parse_eur_cents, AppLocale, Page, SmbContext};
use crate::ui::charts;
use crate::ui::widgets;
use eframe::egui::{self, RichText, Ui};
use smbcraft_core::auth::Role;
use smbcraft_core::model::{format_eur, TeamMember};
use smbcraft_core::Command;

const PAGES: &[SubPage] = &[
    sp(Page::Team, 0, "Directory"),
    sp(Page::Team, 1, "Onboard Employee"),
    sp(Page::Team, 2, "Employee Card"),
];

pub struct TeamCraft {
    pub new_name: String,
    pub new_role: String,
    pub new_rate: String,
    pub dept: String,
    pub email: String,
    pub rbac: Role,
    pub asset_idx: usize,
    pub selected_member_id: Option<String>,
    pub notes: String,
    notes_for: Option<String>,
    pub rate_edit: String,
    pub cost_edit: String,
}

impl Default for TeamCraft {
    fn default() -> Self {
        Self {
            new_name: String::new(),
            new_role: "Warehouse Specialist".into(),
            new_rate: "45.00".into(),
            dept: "Operations".into(),
            email: String::new(),
            rbac: Role::Stockroom,
            asset_idx: 0,
            selected_member_id: Some("mem_sandra".into()),
            notes: String::new(),
            notes_for: None,
            rate_edit: String::new(),
            cost_edit: String::new(),
        }
    }
}

#[derive(Default)]
struct CardActions {
    toggle_step: Option<(String, usize)>,
    assign_asset: Option<(String, String)>,
    save_notes: Option<(String, String)>,
    save_rates: Option<(String, Option<i64>, Option<i64>)>,
    copied_launch: bool,
}

impl SubApp for TeamCraft {
    fn id(&self) -> &'static str {
        "teamcraft"
    }
    fn monogram(&self) -> &'static str {
        "Te"
    }
    fn title(&self, _locale: AppLocale) -> &'static str {
        "TeamCraft + HireCraft"
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn render(&mut self, ui: &mut Ui, _page: Page, sub: usize, ctx: &mut SmbContext) {
        match sub {
            1 => self.onboard(ui, ctx),
            2 => self.card_page(ui, ctx),
            _ => self.directory(ui, ctx),
        }
    }
}

impl TeamCraft {
    fn selected(&self, ctx: &SmbContext) -> Option<TeamMember> {
        self.selected_member_id
            .as_deref()
            .and_then(|id| ctx.engine.ws.members.iter().find(|m| m.id == id))
            .cloned()
    }

    /// Keep the notes buffer in step with the selected member.
    fn sync_notes(&mut self, member: &TeamMember) {
        if self.notes_for.as_deref() != Some(member.id.as_str()) {
            self.notes = member.notes.clone();
            self.rate_edit = format!("{:.2}", member.hourly_rate_cents as f64 / 100.0);
            self.cost_edit = if member.cost_rate_cents > 0 {
                format!("{:.2}", member.cost_rate_cents as f64 / 100.0)
            } else {
                String::new()
            };
            self.notes_for = Some(member.id.clone());
        }
    }

    fn directory(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        let mut toggle_id: Option<String> = None;
        let mut select_id: Option<String> = None;
        let mut open_card = false;
        let q = ctx.search_query.clone();
        let sel = self.selected_member_id.clone();
        let mut actions = CardActions::default();
        let member = self.selected(ctx);
        let ro: &SmbContext = ctx;
        widgets::two_up_at(
            ui,
            1280.0,
            |ui| {
                widgets::panel(
                    ui,
                    &pal,
                    ro.t("Team directory"),
                    Some(ro.t("Select a row to open the employee card")),
                    |ui| {
                        egui::Grid::new("team_grid")
                            .striped(true)
                            .min_col_width(80.0)
                            .show(ui, |ui| {
                                for h in ["Name", "Title", "Access", "Onboarding", "Status"] {
                                    widgets::th(ui, &pal, h);
                                }
                                ui.end_row();
                                for m in ro.engine.ws.members.iter().filter(|m| {
                                    widgets::matches(
                                        &q,
                                        &[&m.name, &m.role, &m.department, &m.email],
                                    )
                                }) {
                                    let is_sel = sel.as_deref() == Some(&m.id);
                                    let resp = ui.selectable_label(is_sel, &m.name);
                                    if resp.clicked() {
                                        select_id = Some(m.id.clone());
                                    }
                                    if resp.double_clicked() {
                                        open_card = true;
                                    }
                                    ui.label(&m.role);
                                    ui.monospace(m.rbac_role.label());
                                    let done = m.onboarding_steps.iter().filter(|s| s.done).count();
                                    let total = m.onboarding_steps.len().max(1);
                                    ui.horizontal(|ui| {
                                        charts::meter(
                                            ui,
                                            &pal,
                                            done as f32 / total as f32,
                                            pal.good,
                                            70.0,
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{done}/{}",
                                                m.onboarding_steps.len()
                                            ))
                                            .size(12.0),
                                        );
                                    });
                                    let (lbl, col) = if m.active {
                                        ("Active", pal.good)
                                    } else {
                                        ("Inactive", pal.muted)
                                    };
                                    if widgets::badge(ui, &pal, lbl, col)
                                        .interact(egui::Sense::click())
                                        .on_hover_text("Toggle active")
                                        .clicked()
                                    {
                                        toggle_id = Some(m.id.clone());
                                    }
                                    ui.end_row();
                                }
                            });
                    },
                );
            },
            |ui| match &member {
                Some(m) => {
                    self.sync_notes(m);
                    actions = self.card(ui, ro, m);
                }
                None => {
                    widgets::panel(ui, &pal, ro.t("Employee card"), None, |ui| {
                        widgets::empty_state(
                            ui,
                            &pal,
                            ro.t("Select a team member to view their card."),
                        );
                    });
                }
            },
        );
        if let Some(id) = select_id {
            self.selected_member_id = Some(id);
        }
        if open_card {
            ctx.navigate(Page::Team, 2);
        }
        if let Some(id) = toggle_id {
            ctx.run_ok(Command::ToggleMemberActive { id }, "Updated member status.");
        }
        self.apply(ctx, actions);
    }

    fn card_page(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        let names: Vec<(String, String)> = ctx
            .engine
            .ws
            .members
            .iter()
            .map(|m| (m.id.clone(), m.name.clone()))
            .collect();
        ui.horizontal(|ui| {
            let current = self
                .selected_member_id
                .as_deref()
                .and_then(|id| names.iter().find(|n| n.0 == id))
                .map_or_else(|| ctx.t("Choose...").to_string(), |n| n.1.clone());
            egui::ComboBox::from_label(ctx.t("Team member"))
                .selected_text(current)
                .show_ui(ui, |ui| {
                    for (id, name) in &names {
                        ui.selectable_value(&mut self.selected_member_id, Some(id.clone()), name);
                    }
                });
        });
        ui.add_space(8.0);
        match self.selected(ctx) {
            Some(m) => {
                self.sync_notes(&m);
                let actions = self.card(ui, ctx, &m);
                self.apply(ctx, actions);
            }
            None => widgets::panel(ui, &pal, ctx.t("Employee card"), None, |ui| {
                widgets::empty_state(ui, &pal, ctx.t("No team member selected."));
            }),
        }
    }

    fn card(&mut self, ui: &mut Ui, ctx: &SmbContext, m: &TeamMember) -> CardActions {
        let pal = ctx.pal;
        let mut a = CardActions::default();
        widgets::card(ui, &pal, |ui| {
            ui.horizontal(|ui| {
                let initials: String = m
                    .name
                    .split_whitespace()
                    .filter_map(|w| w.chars().next())
                    .take(2)
                    .collect();
                let (r, _) = ui.allocate_exact_size(egui::vec2(52.0, 52.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 26.0, pal.accent);
                ui.painter().text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    initials,
                    egui::FontId::proportional(20.0),
                    pal.on_accent,
                );
                ui.vertical(|ui| {
                    ui.label(RichText::new(&m.name).size(20.0).strong().color(pal.text));
                    ui.label(
                        RichText::new(format!(
                            "{} · {} · {} {}",
                            m.role,
                            m.department,
                            ctx.t("since"),
                            m.start_date
                        ))
                        .color(pal.muted),
                    );
                    if !m.email.is_empty() {
                        ui.label(RichText::new(&m.email).size(12.5).color(pal.muted));
                    }
                });
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                widgets::badge(
                    ui,
                    &pal,
                    if m.active { "Active" } else { "Inactive" },
                    if m.active { pal.good } else { pal.muted },
                );
                widgets::badge(
                    ui,
                    &pal,
                    &format!("Access: {}", m.rbac_role.label()),
                    pal.info,
                );
                widgets::badge(
                    ui,
                    &pal,
                    &format!("{}/h", format_eur(m.hourly_rate_cents)),
                    pal.accent,
                );
            });
            let role_flag = m.rbac_role.label().to_ascii_lowercase();
            ui.horizontal(|ui| {
                ui.monospace(format!("smbcraft-app --role {role_flag}"));
                if ui.small_button(ctx.t("Copy Launch Cmd")).clicked() {
                    ui.ctx()
                        .copy_text(format!("smbcraft-app --role {role_flag}"));
                    a.copied_launch = true;
                }
            });

            ui.separator();
            ui.label(RichText::new(ctx.t("Rates")).strong());
            ui.horizontal_wrapped(|ui| {
                let l = ui.label(ctx.t("Billing (EUR/h)"));
                ui.add(egui::TextEdit::singleline(&mut self.rate_edit).desired_width(80.0))
                    .labelled_by(l.id);
                let l = ui.label(ctx.t("Cost (EUR/h)"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.cost_edit)
                        .hint_text("not set")
                        .desired_width(80.0),
                )
                .labelled_by(l.id);
                if ui.button(ctx.t("Save rates")).clicked() {
                    let cost = if self.cost_edit.trim().is_empty() || self.cost_edit.trim() == "0" {
                        Some(0)
                    } else {
                        parse_eur_cents(&self.cost_edit)
                    };
                    a.save_rates = Some((m.id.clone(), parse_eur_cents(&self.rate_edit), cost));
                }
            });
            let hint = if m.cost_rate_cents > 0 && m.hourly_rate_cents > 0 {
                let margin = m.hourly_rate_cents - m.cost_rate_cents;
                format!(
                    "{} {} ({}%)",
                    ctx.t("Margin per hour:"),
                    format_eur(margin),
                    margin * 100 / m.hourly_rate_cents
                )
            } else {
                ctx.t("No cost rate yet: profit per contract uses the billing rate.")
                    .to_string()
            };
            ui.label(RichText::new(hint).size(12.0).color(pal.muted));

            ui.separator();
            let done = m.onboarding_steps.iter().filter(|s| s.done).count();
            let total = m.onboarding_steps.len();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} ({done}/{total})",
                        ctx.t("Onboarding checklist")
                    ))
                    .strong(),
                );
                charts::meter(
                    ui,
                    &pal,
                    if total == 0 {
                        1.0
                    } else {
                        done as f32 / total as f32
                    },
                    pal.good,
                    120.0,
                );
            });
            for (idx, step) in m.onboarding_steps.iter().enumerate() {
                let mut checked = step.done;
                if ui.checkbox(&mut checked, &step.label).clicked() {
                    a.toggle_step = Some((m.id.clone(), idx));
                }
            }

            ui.separator();
            ui.label(RichText::new(ctx.t("Assigned hardware")).strong());
            let ws = &ctx.engine.ws;
            let owned: Vec<_> = ws
                .assets
                .iter()
                .filter(|x| x.assigned_to.eq_ignore_ascii_case(&m.name))
                .collect();
            if owned.is_empty() {
                widgets::empty_state(ui, &pal, ctx.t("No hardware assigned yet."));
            }
            for x in owned {
                ui.label(format!(
                    "- {} ({}) [{}]",
                    x.name,
                    x.serial,
                    format_eur(x.value_cents)
                ));
            }
            if let Some(free) = ws
                .assets
                .iter()
                .find(|x| !x.assigned_to.eq_ignore_ascii_case(&m.name))
            {
                if ui
                    .small_button(format!("Assign '{}' to {}", free.name, m.name))
                    .clicked()
                {
                    a.assign_asset = Some((free.id.clone(), m.name.clone()));
                }
            }

            ui.separator();
            ui.label(RichText::new(ctx.t("Linked tasks")).strong());
            let low = m.name.to_ascii_lowercase();
            let linked: Vec<_> = ws
                .tasks
                .iter()
                .filter(|t| t.title.to_ascii_lowercase().contains(&low))
                .collect();
            if linked.is_empty() {
                widgets::empty_state(ui, &pal, ctx.t("No linked tasks."));
            }
            for t in linked {
                let mark = if t.done { "[x]" } else { "[ ]" };
                ui.label(format!("{mark} {} ({})", t.title, t.priority.label()));
            }

            ui.separator();
            ui.label(RichText::new(ctx.t("Notes")).strong());
            ui.add(
                egui::TextEdit::multiline(&mut self.notes)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text(ctx.t("Employee notes...")),
            );
            if ui.button(ctx.t("Save Notes")).clicked() {
                a.save_notes = Some((m.id.clone(), self.notes.clone()));
            }
        });
        a
    }

    fn apply(&mut self, ctx: &mut SmbContext, a: CardActions) {
        if a.copied_launch {
            ctx.status("Copied employee launch command.");
        }
        if let Some((member_id, step_index)) = a.toggle_step {
            ctx.run_ok(
                Command::ToggleOnboardingStep {
                    member_id,
                    step_index,
                },
                "Updated onboarding checklist.",
            );
        }
        if let Some((id, assigned_to)) = a.assign_asset {
            ctx.run_ok(
                Command::AssignAsset { id, assigned_to },
                "Assigned hardware.",
            );
        }
        if let Some((id, rate, cost)) = a.save_rates {
            let cmd = Command::UpdateMember {
                id,
                role: None,
                department: None,
                email: None,
                hourly_rate_cents: rate,
                cost_rate_cents: cost,
                rbac_role: None,
                notes: None,
            };
            ctx.run_ok(cmd, "Saved rates.");
        }
        if let Some((id, notes)) = a.save_notes {
            let cmd = Command::UpdateMember {
                id,
                role: None,
                department: None,
                email: None,
                hourly_rate_cents: None,
                cost_rate_cents: None,
                rbac_role: None,
                notes: Some(notes),
            };
            ctx.run_ok(cmd, "Saved Employee Card notes.");
        }
    }

    fn onboard(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        let mut go_card = false;
        widgets::panel(
            ui,
            &pal,
            ctx.t("Onboard new employee"),
            Some(
                ctx.t("Creates the member, assigns access and hardware, and adds onboarding tasks"),
            ),
            |ui| {
                egui::Grid::new("onboard_form")
                    .num_columns(2)
                    .spacing([14.0, 10.0])
                    .show(ui, |ui| {
                        let l = ui.label(ctx.t("Full name"));
                        ui.add(egui::TextEdit::singleline(&mut self.new_name).desired_width(280.0))
                            .labelled_by(l.id);
                        ui.end_row();
                        let l = ui.label(ctx.t("Job title"));
                        ui.add(egui::TextEdit::singleline(&mut self.new_role).desired_width(280.0))
                            .labelled_by(l.id);
                        ui.end_row();
                        let l = ui.label(ctx.t("Department"));
                        ui.add(egui::TextEdit::singleline(&mut self.dept).desired_width(280.0))
                            .labelled_by(l.id);
                        ui.end_row();
                        let l = ui.label("Email");
                        ui.add(egui::TextEdit::singleline(&mut self.email).desired_width(280.0))
                            .labelled_by(l.id);
                        ui.end_row();
                        let l = ui.label(ctx.t("Rate (EUR/h)"));
                        ui.add(egui::TextEdit::singleline(&mut self.new_rate).desired_width(100.0))
                            .labelled_by(l.id);
                        ui.end_row();
                        let acc = ui.label(ctx.t("Access role"));
                        egui::ComboBox::from_id_salt("onboard_rbac")
                            .selected_text(self.rbac.label())
                            .show_ui(ui, |ui| {
                                for &r in Role::all() {
                                    ui.selectable_value(&mut self.rbac, r, r.label());
                                }
                            })
                            .response
                            .labelled_by(acc.id);
                        ui.end_row();
                        let hw = ui.label(ctx.t("Hardware"));
                        let assets = &ctx.engine.ws.assets;
                        let label = if self.asset_idx == 0 {
                            "No hardware".to_string()
                        } else {
                            assets
                                .get(self.asset_idx - 1)
                                .map_or_else(|| "No hardware".into(), |a| a.name.clone())
                        };
                        egui::ComboBox::from_id_salt("onboard_hw")
                            .selected_text(label)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.asset_idx, 0, "No hardware");
                                for (idx, a) in assets.iter().enumerate() {
                                    ui.selectable_value(&mut self.asset_idx, idx + 1, &a.name);
                                }
                            })
                            .response
                            .labelled_by(hw.id);
                        ui.end_row();
                    });
                ui.add_space(8.0);
                if widgets::primary(ui, &pal, ctx.t("Onboard Employee")).clicked() {
                    if self.new_name.trim().is_empty() {
                        ctx.status("Enter the employee's name.");
                        return;
                    }
                    let cents = parse_eur_cents(&self.new_rate).unwrap_or(0);
                    let assign_asset_id = self
                        .asset_idx
                        .checked_sub(1)
                        .and_then(|i| ctx.engine.ws.assets.get(i))
                        .map(|a| a.id.clone());
                    let res = ctx.run_cmd(Command::OnboardEmployee {
                        name: self.new_name.clone(),
                        role_title: self.new_role.clone(),
                        department: Some(self.dept.clone()),
                        email: Some(self.email.clone()),
                        hourly_rate_cents: cents,
                        rbac_role: self.rbac,
                        assign_asset_id,
                    });
                    if res["ok"].as_bool() == Some(true) {
                        if let Some(id) = res["data"]["member"]["id"].as_str() {
                            self.selected_member_id = Some(id.to_string());
                        }
                        self.new_name.clear();
                        self.email.clear();
                        ctx.status("Onboarded employee, assigned role/hardware, and created onboarding tasks.");
                        go_card = true;
                    }
                }
            },
        );
        if go_card {
            ctx.navigate(Page::Team, 2);
        }
    }
}
