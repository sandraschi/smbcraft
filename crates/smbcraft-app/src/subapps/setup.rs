//! SetupCraft: Company Founding & Legal Desk for Austria (AT), UK, and US.
//! Supports Solo (Einzelfirma / Sole Trader / LLC) and Startup with Mates
//! (FlexCo, GmbH, UK Ltd, Multi-Member LLC, Delaware C-Corp).

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use crate::ui::widgets;
use eframe::egui::{self, RichText, Ui};
use smbcraft_core::founding::{
    estimate_employer_cost, find_form, forms_for, grants_for, render_at_uva_bmd_csv,
    render_cap_table_csv, render_ebinterface_xml, render_startup_pack_html,
    simulate_convertible_dilution, FounderMode, StartupPackInput, LEGAL_FORMS,
};
use smbcraft_core::model::{format_money, CurrencyCode, Jurisdiction, TaskPriority};
use smbcraft_core::Command;

const PAGES: &[SubPage] = &[
    sp(Page::Founding, 0, "Founding Wizard"),
    sp(Page::Founding, 1, "Country & App Matrix"),
    sp(Page::Founding, 2, "Cap Table & Vesting"),
    sp(Page::Founding, 3, "Funding, 14x Cost & Grants"),
];

pub struct SetupCraft {
    country: Jurisdiction,
    mode: FounderMode,
    selected_form: String,
    company_name: String,
    reset_demo: bool,
    synced_workspace: bool,
    last_bootstrap: Option<String>,
    new_sh_name: String,
    new_sh_role: String,
    new_sh_shares: String,
    new_sh_vesting: String,
    new_sh_cliff: String,
    new_sh_paid_eur: String,
    // Funding, 14x Employer Cost & Runway Simulator
    sim_cash_eur: String,
    sim_angel_eur: String,
    sim_grant_eur: String,
    sim_hire_gross_eur: String,
    sim_hire_count: String,
    sim_geringfuegig: bool,
    sim_opex_eur: String,
    sim_capex_eur: String,
    // Wandeldarlehen / SAFE Dilution Simulator
    note_principal_eur: String,
    note_cap_eur: String,
    note_discount_pct: String,
    note_pre_money_eur: String,
}

impl Default for SetupCraft {
    fn default() -> Self {
        Self {
            country: Jurisdiction::Austria,
            mode: FounderMode::Solo,
            selected_form: "at_epu".into(),
            company_name: "Joe Shmoe Studio".into(),
            reset_demo: false,
            synced_workspace: false,
            last_bootstrap: None,
            new_sh_name: String::new(),
            new_sh_role: "Co-Founder".into(),
            new_sh_shares: "2500000".into(),
            new_sh_vesting: "48".into(),
            new_sh_cliff: "12".into(),
            new_sh_paid_eur: "1250".into(),
            sim_cash_eur: "15000".into(),
            sim_angel_eur: "100000".into(),
            sim_grant_eur: "50000".into(),
            sim_hire_gross_eur: "2000".into(),
            sim_hire_count: "1".into(),
            sim_geringfuegig: false,
            sim_opex_eur: "1800".into(),
            sim_capex_eur: "25000".into(),
            note_principal_eur: "100000".into(),
            note_cap_eur: "1000000".into(),
            note_discount_pct: "20".into(),
            note_pre_money_eur: "2000000".into(),
        }
    }
}

impl SubApp for SetupCraft {
    fn id(&self) -> &'static str {
        "setupcraft"
    }
    fn monogram(&self) -> &'static str {
        "Se"
    }
    fn title(&self, locale: AppLocale) -> &'static str {
        locale.t("SetupCraft (Founding)")
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn render(&mut self, ui: &mut Ui, _page: Page, sub: usize, ctx: &mut SmbContext) {
        if !self.synced_workspace {
            self.country = ctx.engine.ws.jurisdiction;
            self.ensure_valid_form();
            self.synced_workspace = true;
        }
        match sub {
            1 => self.country_app_matrix(ui, ctx),
            2 => self.cap_table_view(ui, ctx),
            3 => self.funding_runway_view(ui, ctx),
            _ => self.founding_wizard(ui, ctx),
        }
    }
}

impl SetupCraft {
    fn ensure_valid_form(&mut self) {
        let forms = forms_for(self.country, self.mode);
        if !forms.iter().any(|f| f.id == self.selected_form) {
            if let Some(first) = forms.first() {
                self.selected_form = first.id.to_string();
            }
        }
    }

    fn founding_wizard(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        widgets::card(ui, &pal, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(ctx.t("Start Here: Legal Form & Launch Wizard (AT / UK / US)"))
                        .strong()
                        .size(16.0)
                        .color(ctx.pal.text),
                );
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "Active workspace: {} | {}",
                        ctx.engine.ws.jurisdiction.label(),
                        ctx.engine.ws.currency.code()
                    ))
                    .small()
                    .color(ctx.pal.accent),
                );
            });
            ui.label(
                RichText::new(
                    ctx.t("Orientation only -- not legal or tax advice. Verify filings with a local Notar, Steuerberater, Solicitor, or CPA."),
                )
                .small()
                .color(ctx.pal.muted),
            );
            ui.add_space(6.0);

            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(ctx.t("Country:"))
                        .strong()
                        .color(ctx.pal.text),
                );
                for c in Jurisdiction::ALL {
                    if ui.selectable_label(self.country == c, c.label()).clicked() {
                        self.country = c;
                        self.ensure_valid_form();
                    }
                }
                ui.separator();
                ui.label(RichText::new(ctx.t("Team:")).strong().color(ctx.pal.text));
                for m in FounderMode::ALL {
                    if ui.selectable_label(self.mode == m, m.label()).clicked() {
                        self.mode = m;
                        self.ensure_valid_form();
                    }
                }
            });
        });

        ui.add_space(8.0);
        self.ensure_valid_form();
        let available_forms = forms_for(self.country, self.mode);

        // Legal Form Comparison Cards
        ui.horizontal_wrapped(|ui| {
            for form in &available_forms {
                let selected = self.selected_form == form.id;
                ui.vertical(|ui| {
                    ui.set_max_width(460.0);
                    widgets::card(ui, &pal, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .selectable_label(selected, RichText::new(form.name).strong())
                                .clicked()
                            {
                                self.selected_form = form.id.to_string();
                            }
                        });
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new(format!("Capital: {}", form.min_capital))
                                .small()
                                .color(ctx.pal.accent),
                        );
                        ui.label(
                            RichText::new(format!("Liability: {}", form.liability))
                                .small()
                                .color(ctx.pal.text),
                        );
                        ui.label(
                            RichText::new(format!("Tax & Social: {}", form.tax_and_social))
                                .small()
                                .color(ctx.pal.muted),
                        );
                        ui.label(
                            RichText::new(format!("Accounting: {}", form.accounting))
                                .small()
                                .color(ctx.pal.muted),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(format!("Best for: {}", form.best_for))
                                .small()
                                .color(ctx.pal.good),
                        );
                        ui.label(
                            RichText::new(format!("Watch out: {}", form.watch_outs))
                                .small()
                                .color(ctx.pal.warn),
                        );
                    });
                });
            }
        });

        let Some(form) =
            find_form(&self.selected_form).or_else(|| available_forms.first().copied())
        else {
            return;
        };

        ui.add_space(8.0);
        // Bootstrap Bar
        widgets::card(ui, &pal, |ui| {
            ui.label(
                RichText::new(format!("Bootstrap SMBCraft for {}", form.short_name))
                    .strong()
                    .color(ctx.pal.text),
            );
            ui.horizontal_wrapped(|ui| {
                ui.label(ctx.t("Company / Trade Name:"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.company_name)
                        .desired_width(220.0)
                        .hint_text("Joe Shmoe Labs"),
                );
                ui.checkbox(&mut self.reset_demo, ctx.t("Clear demo records first"));
                if ui
                    .button(RichText::new(ctx.t("Initialize Checklist, Wiki & Currency")).strong())
                    .clicked()
                {
                    let res = ctx.run_cmd(Command::BootstrapCompany {
                        company_name: self.company_name.clone(),
                        country: self.country.code().to_string(),
                        mode: match self.mode {
                            FounderMode::Solo => "solo".into(),
                            FounderMode::StartupWithMates => "mates".into(),
                        },
                        form_id: form.id.to_string(),
                        currency: Some(self.country.default_currency().code().to_string()),
                        reset_demo: self.reset_demo,
                    });
                    if res["ok"] == true {
                        self.last_bootstrap = Some(format!(
                            "Initialized {} ({}, {}) - {} tasks & {} wiki playbooks ready.",
                            self.company_name.trim(),
                            form.short_name,
                            self.country.default_currency().code(),
                            res["data"]["tasks_created"],
                            res["data"]["wiki_pages_created"],
                        ));
                    }
                }
                if ui.button(ctx.t("Open Task Board ->")).clicked() {
                    ctx.navigate(Page::Tasks, 0);
                }
                if ui.button(ctx.t("Open Wiki Playbook ->")).clicked() {
                    ctx.navigate(Page::Wiki, 0);
                }
            });
            if let Some(msg) = &self.last_bootstrap {
                ui.add_space(3.0);
                ui.label(RichText::new(msg).small().color(ctx.pal.good));
            }
        });

        ui.add_space(8.0);
        // Interactive Step Checklist
        let total = form.steps.len();
        let done_count = form
            .steps
            .iter()
            .filter(|s| {
                ctx.engine
                    .ws
                    .founding_checklist_done
                    .iter()
                    .any(|id| id == s.id)
            })
            .count();

        widgets::card(ui, &pal, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!(
                        "Step-by-Step Filing Checklist ({done_count}/{total} completed)"
                    ))
                    .strong()
                    .color(ctx.pal.text),
                );
                let frac = if total == 0 {
                    0.0
                } else {
                    done_count as f32 / total as f32
                };
                ui.add(
                    egui::ProgressBar::new(frac)
                        .desired_width(180.0)
                        .show_percentage(),
                );
            });
            ui.add_space(4.0);

            for (idx, step) in form.steps.iter().enumerate() {
                let mut checked = ctx
                    .engine
                    .ws
                    .founding_checklist_done
                    .iter()
                    .any(|id| id == step.id);
                let prev = checked;
                let prefix = if step.critical { "[CRITICAL] " } else { "" };
                let color = if checked {
                    pal.muted
                } else if step.critical {
                    pal.warn
                } else {
                    pal.text
                };
                ui.checkbox(
                    &mut checked,
                    RichText::new(format!(
                        "{}. {}{}  ({} | {})",
                        idx + 1,
                        prefix,
                        step.title,
                        step.authority,
                        step.timing
                    ))
                    .strong()
                    .color(color),
                );
                ui.label(
                    RichText::new(format!("    {}", step.detail))
                        .small()
                        .color(pal.muted),
                );
                ui.add_space(3.0);

                if checked != prev {
                    if checked {
                        if !ctx
                            .engine
                            .ws
                            .founding_checklist_done
                            .iter()
                            .any(|id| id == step.id)
                        {
                            ctx.engine
                                .ws
                                .founding_checklist_done
                                .push(step.id.to_string());
                        }
                    } else {
                        ctx.engine
                            .ws
                            .founding_checklist_done
                            .retain(|id| id != step.id);
                    }
                    if let Some(ref path) = ctx.db_path {
                        let _ = ctx.engine.save_db(path);
                    }
                }
            }
        });
    }

    fn country_app_matrix(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        widgets::card(ui, &pal, |ui| {
            ui.label(
                RichText::new(ctx.t("Which SMBCraft Apps Do You Need by Stage & Country?"))
                    .strong()
                    .size(16.0)
                    .color(ctx.pal.text),
            );
            ui.label(
                RichText::new(format!(
                    "Current workspace regime: {} ({}) - {} legal-form guides loaded.",
                    ctx.engine.ws.jurisdiction.label(),
                    ctx.engine.ws.currency.code(),
                    LEGAL_FORMS.len()
                ))
                .small()
                .color(ctx.pal.muted),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(ctx.t("Quick switch jurisdiction:"));
                for c in Jurisdiction::ALL {
                    if ui
                        .selectable_label(ctx.engine.ws.jurisdiction == c, c.label())
                        .clicked()
                    {
                        let _ = ctx.run_cmd(Command::SetJurisdiction {
                            country: c.code().into(),
                            currency: None,
                        });
                        self.country = c;
                        self.ensure_valid_form();
                    }
                }
                ui.separator();
                ui.label(ctx.t("Currency:"));
                for cur in CurrencyCode::ALL {
                    if ui
                        .selectable_label(ctx.engine.ws.currency == cur, cur.code())
                        .clicked()
                    {
                        let _ = ctx.run_cmd(Command::SetJurisdiction {
                            country: ctx.engine.ws.jurisdiction.code().into(),
                            currency: Some(cur.code().into()),
                        });
                    }
                }
            });
        });

        ui.add_space(8.0);
        let rows: &[(&str, &str, &str, Page)] = &[
            (
                "Day 1: Invoicing & Tax IDs",
                "BillCraft",
                "AT: UID (ATU) + ebInterface XML | UK: GBP invoices + VAT tracking | US: USD invoices + W-9/EIN",
                Page::Invoices,
            ),
            (
                "Day 1: Bookkeeping & VAT",
                "BuchCraft",
                "AT: EKR double-entry + U30 VAT | UK: Cash/accrual ledger + MTD | US: GAAP / Schedule C categories",
                Page::Bookkeeping,
            ),
            (
                "Day 1: Mileage & Expenses",
                "SpendCraft",
                "AT: Sec. 26 EStG per diem + Fahrtenbuch | UK: HMRC AMAP (45p/25p) | US: IRS 2026 business mileage",
                Page::Expenses,
            ),
            (
                "With Mates: Contracts & IP",
                "ContractCraft",
                "Store Founders' Agreement, IP Assignment / US PIIA, NDAs, and tamper-evident Ed25519 seals",
                Page::Contracts,
            ),
            (
                "Day 1: Founding Tasks & Sprints",
                "TaskCraft",
                "Kanban board auto-populated with your country's registration, bank, tax, and 83(b) deadlines",
                Page::Tasks,
            ),
            (
                "Day 1: Playbooks & SOPs",
                "WikiCraft",
                "FTS5-searchable Company Handbook, founding steps, tax calendar, and ADR decision log",
                Page::Wiki,
            ),
            (
                "First Hire: HR & Compliance",
                "TeamCraft + HireCraft",
                "AT: AZG/KV + pre-workday OEGK registration | UK: PAYE + leave | US: Onboarding & contractor tracking",
                Page::Team,
            ),
            (
                "Cash Runway & Inflation",
                "MoneyCraft + HelmCraft",
                "Simulate burn vs runway, reserve tax cash, and monitor live cross-DB fleet health",
                Page::Accounts,
            ),
        ];

        widgets::card(ui, &pal, |ui| {
            egui::Grid::new("setup_app_matrix")
                .striped(true)
                .min_col_width(140.0)
                .show(ui, |ui| {
                    ui.strong(ctx.t("Stage"));
                    ui.strong(ctx.t("Craft App"));
                    ui.strong(ctx.t("AT / UK / US Role"));
                    ui.strong(ctx.t("Launch"));
                    ui.end_row();
                    for &(stage, app, desc, page) in rows {
                        ui.label(stage);
                        ui.label(RichText::new(app).strong().color(ctx.pal.accent));
                        ui.label(RichText::new(desc).small());
                        if ui.button(ctx.t("Open ->")).clicked() {
                            ctx.navigate(page, 0);
                        }
                        ui.end_row();
                    }
                });
        });
    }

    fn cap_table_view(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        let cur = ctx.engine.ws.currency;
        let today = chrono::Local::now().date_naive();
        let total_shares: u64 = ctx.engine.ws.shareholders.iter().map(|s| s.shares).sum();
        let total_vested: u64 = ctx
            .engine
            .ws
            .shareholders
            .iter()
            .map(|s| s.vested_shares(today))
            .sum();
        let total_paid_cents: i64 = ctx
            .engine
            .ws
            .shareholders
            .iter()
            .map(|s| s.paid_in_cents)
            .sum();

        widgets::card(ui, &pal, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(ctx.t("Co-Founder Cap Table & 4-Year Vesting"))
                        .strong()
                        .size(16.0)
                        .color(pal.text),
                );
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "Issued: {} shares | Vested today: {} | Paid-in: {}",
                        total_shares,
                        total_vested,
                        format_money(total_paid_cents, cur)
                    ))
                    .small()
                    .color(pal.accent),
                );
            });
            ui.label(
                RichText::new(
                    ctx.t("Standard startup split: 48-month vesting with a 12-month cliff (nothing vests if a co-founder leaves before Month 12). US C-Corp founders must mail IRS Section 83(b) within 30 days of grant."),
                )
                .small()
                .color(pal.muted),
            );
        });

        ui.add_space(8.0);
        widgets::card(ui, &pal, |ui| {
            ui.label(
                RichText::new(ctx.t("Add Founder / Shareholder Grant"))
                    .strong()
                    .color(pal.text),
            );
            ui.horizontal_wrapped(|ui| {
                let l_name = ui.label(ctx.t("Name:"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_sh_name)
                        .desired_width(140.0)
                        .hint_text("Joe Shmoe"),
                )
                .labelled_by(l_name.id);
                let l_role = ui.label(ctx.t("Role:"));
                ui.add(egui::TextEdit::singleline(&mut self.new_sh_role).desired_width(110.0))
                    .labelled_by(l_role.id);
                let l_shares = ui.label(ctx.t("Shares:"));
                ui.add(egui::TextEdit::singleline(&mut self.new_sh_shares).desired_width(90.0))
                    .labelled_by(l_shares.id);
                let l_vest = ui.label(ctx.t("Vesting (mo):"));
                ui.add(egui::TextEdit::singleline(&mut self.new_sh_vesting).desired_width(40.0))
                    .labelled_by(l_vest.id);
                let l_cliff = ui.label(ctx.t("Cliff (mo):"));
                ui.add(egui::TextEdit::singleline(&mut self.new_sh_cliff).desired_width(40.0))
                    .labelled_by(l_cliff.id);
                let l_paid = ui.label(format!("Paid ({}):", cur.code()));
                ui.add(egui::TextEdit::singleline(&mut self.new_sh_paid_eur).desired_width(70.0))
                    .labelled_by(l_paid.id);
                if ui.button(ctx.t("Add Grant")).clicked() {
                    let shares = self.new_sh_shares.trim().parse::<u64>().unwrap_or(0);
                    let vesting = self.new_sh_vesting.trim().parse::<u32>().unwrap_or(48);
                    let cliff = self.new_sh_cliff.trim().parse::<u32>().unwrap_or(12);
                    let paid_cents = self
                        .new_sh_paid_eur
                        .trim()
                        .replace(',', ".")
                        .parse::<f64>()
                        .ok()
                        .map(|v| (v * 100.0).round() as i64)
                        .unwrap_or(0);
                    let res = ctx.run_cmd(Command::AddShareholder {
                        id: None,
                        name: self.new_sh_name.clone(),
                        role: Some(self.new_sh_role.clone()),
                        shares,
                        vesting_months: Some(vesting),
                        cliff_months: Some(cliff),
                        start_date: None,
                        paid_in_cents: Some(paid_cents),
                        eighty_three_b_filed: Some(false),
                    });
                    if res["ok"] == true {
                        self.new_sh_name.clear();
                    }
                }
            });
        });

        ui.add_space(8.0);
        let mut toggle_83b: Option<String> = None;
        let mut remove_id: Option<String> = None;

        widgets::card(ui, &pal, |ui| {
            if ctx.engine.ws.shareholders.is_empty() {
                ui.label(
                    RichText::new(
                        ctx.t("No equity grants yet. Add founders above or bootstrap a 'Startup with Mates' workspace in the Founding Wizard tab."),
                    )
                    .color(pal.muted),
                );
            } else {
                egui::Grid::new("cap_table_grid")
                    .striped(true)
                    .min_col_width(80.0)
                    .show(ui, |ui| {
                        ui.strong(ctx.t("Shareholder"));
                        ui.strong(ctx.t("Role"));
                        ui.strong(ctx.t("Shares"));
                        ui.strong(ctx.t("Split %"));
                        ui.strong(ctx.t("Vested Today"));
                        ui.strong(ctx.t("Schedule"));
                        ui.strong(ctx.t("Paid-In"));
                        ui.strong("83(b)");
                        ui.strong(ctx.t("Action"));
                        ui.end_row();

                        for sh in &ctx.engine.ws.shareholders {
                            let pct = if total_shares == 0 {
                                0.0
                            } else {
                                (sh.shares as f64 / total_shares as f64) * 100.0
                            };
                            let vested = sh.vested_shares(today);
                            ui.label(RichText::new(&sh.name).strong().color(pal.text));
                            ui.label(&sh.role);
                            ui.label(format!("{}", sh.shares));
                            ui.label(RichText::new(format!("{pct:.1}%")).color(pal.accent));
                            ui.label(format!("{vested}"));
                            ui.label(format!(
                                "{}m / {}m cliff",
                                sh.vesting_months, sh.cliff_months
                            ));
                            ui.label(format_money(sh.paid_in_cents, cur));
                            let b_label = if sh.eighty_three_b_filed {
                                "83(b) Filed"
                            } else {
                                "Mark 83(b)"
                            };
                            if ui.button(b_label).clicked() {
                                toggle_83b = Some(sh.id.clone());
                            }
                            if ui.button(format!("Remove {}", sh.name)).clicked() {
                                remove_id = Some(sh.id.clone());
                            }
                            ui.end_row();
                        }
                    });
            }
        });

        if let Some(id) = toggle_83b {
            let _ = ctx.run_cmd(Command::ToggleShareholder83b { id });
        }
        if let Some(id) = remove_id {
            let _ = ctx.run_cmd(Command::RemoveShareholder { id });
        }
    }

    fn funding_runway_view(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        let cur = ctx.engine.ws.currency;
        let jur = ctx.engine.ws.jurisdiction;
        let parse_cents = |s: &str| -> i64 {
            s.trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .map(|v| (v.max(0.0) * 100.0).round() as i64)
                .unwrap_or(0)
        };

        // 1. Austrian 14x Employer Cost & Startup Runway Shock Simulator
        let cash_c = parse_cents(&self.sim_cash_eur);
        let angel_c = parse_cents(&self.sim_angel_eur);
        let grant_c = parse_cents(&self.sim_grant_eur);
        let capex_c = parse_cents(&self.sim_capex_eur);
        let opex_c = parse_cents(&self.sim_opex_eur);
        let hire_gross_c = parse_cents(&self.sim_hire_gross_eur);
        let hire_n = self
            .sim_hire_count
            .trim()
            .parse::<i64>()
            .unwrap_or(1)
            .max(0);
        let emp = estimate_employer_cost(jur, hire_gross_c, self.sim_geringfuegig);
        let monthly_payroll_c = emp.monthly_true_burn_cents.saturating_mul(hire_n);
        let monthly_burn_c = monthly_payroll_c.saturating_add(opex_c);
        let net_start_cash_c = cash_c
            .saturating_add(angel_c)
            .saturating_add(grant_c)
            .saturating_sub(capex_c);
        let runway_months = if monthly_burn_c > 0 && net_start_cash_c > 0 {
            net_start_cash_c as f64 / monthly_burn_c as f64
        } else {
            0.0
        };

        widgets::card(ui, &pal, |ui| {
            ui.label(
                RichText::new(format!(
                    "True Employer Cost ({}x) & Runway Shock Simulator ({})",
                    emp.payments_per_year,
                    jur.label()
                ))
                .strong()
                .size(16.0)
                .color(pal.text),
            );
            ui.label(
                RichText::new(
                    ctx.t("Models 14x Austrian salaries (Urlaubs-/Weihnachtsgeld) + ~30.1% Lohnnebenkosten (or UK NIC/Pension, US FICA) + hardware batch CapEx."),
                )
                .small()
                .color(pal.muted),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let l1 = ui.label(format!("Founder Cash ({}):", cur.code()));
                ui.add(egui::TextEdit::singleline(&mut self.sim_cash_eur).desired_width(80.0))
                    .labelled_by(l1.id);
                let l2 = ui.label(ctx.t("Angel:"));
                ui.add(egui::TextEdit::singleline(&mut self.sim_angel_eur).desired_width(80.0))
                    .labelled_by(l2.id);
                let l3 = ui.label(ctx.t("Grants:"));
                ui.add(egui::TextEdit::singleline(&mut self.sim_grant_eur).desired_width(80.0))
                    .labelled_by(l3.id);
                let l4 = ui.label(ctx.t("HW Batch CapEx:"));
                ui.add(egui::TextEdit::singleline(&mut self.sim_capex_eur).desired_width(80.0))
                    .labelled_by(l4.id);
                if ui
                    .button(ctx.t("Load StockCraft BOM"))
                    .on_hover_text(
                        ctx.t(
                            "Sum current StockCraft inventory/BOM batch value into HW Batch CapEx",
                        ),
                    )
                    .clicked()
                {
                    let view = ctx.engine.workspace_view();
                    let bom_cents: i64 = view
                        .products
                        .iter()
                        .map(|p| p.unit_price_cents.saturating_mul(p.stock_qty.max(1)))
                        .sum();
                    self.sim_capex_eur = format!("{:.0}", bom_cents as f64 / 100.0);
                    ctx.status(format!(
                        "Loaded {} StockCraft BOM/catalog items ({}) into HW Batch CapEx.",
                        view.products.len(),
                        format_money(bom_cents, cur)
                    ));
                }
            });
            ui.horizontal_wrapped(|ui| {
                let l5 = ui.label(format!("Hire Gross/mo ({}):", cur.code()));
                ui.add(
                    egui::TextEdit::singleline(&mut self.sim_hire_gross_eur).desired_width(72.0),
                )
                .labelled_by(l5.id);
                let l6 = ui.label(ctx.t("Headcount:"));
                ui.add(egui::TextEdit::singleline(&mut self.sim_hire_count).desired_width(36.0))
                    .labelled_by(l6.id);
                let l7 = ui.label(ctx.t("Fixed OpEx/mo:"));
                ui.add(egui::TextEdit::singleline(&mut self.sim_opex_eur).desired_width(72.0))
                    .labelled_by(l7.id);
                if jur == Jurisdiction::Austria {
                    ui.checkbox(&mut self.sim_geringfuegig, ctx.t("Geringfuegig (AT)"));
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!(
                        "True cost / hire: {} / yr ({} / mo | +{}% above naive 12x gross)",
                        format_money(emp.annual_total_cents, cur),
                        format_money(emp.monthly_true_burn_cents, cur),
                        emp.hidden_uplift_pct
                    ))
                    .strong()
                    .color(pal.warn),
                );
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "Net Cash after CapEx: {} | Burn: {}/mo | Runway: {:.1} months",
                        format_money(net_start_cash_c, cur),
                        format_money(monthly_burn_c, cur),
                        runway_months
                    ))
                    .strong()
                    .color(if runway_months >= 12.0 {
                        pal.good
                    } else {
                        pal.bad
                    }),
                );
            });
        });

        ui.add_space(8.0);
        // 2. Wandeldarlehen / SAFE Dilution Simulator ("Rich Guy #1")
        let principal_c = parse_cents(&self.note_principal_eur);
        let cap_c = parse_cents(&self.note_cap_eur);
        let pre_c = parse_cents(&self.note_pre_money_eur);
        let disc = self
            .note_discount_pct
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .unwrap_or(20.0);
        let dil = simulate_convertible_dilution(principal_c, cap_c, disc, pre_c);

        widgets::card(ui, &pal, |ui| {
            ui.label(
                RichText::new(ctx.t("Wandeldarlehen / SAFE Dilution Simulator (Angel Investor)"))
                    .strong()
                    .size(16.0)
                    .color(pal.text),
            );
            ui.horizontal_wrapped(|ui| {
                let l1 = ui.label(format!("Principal ({}):", cur.code()));
                ui.add(
                    egui::TextEdit::singleline(&mut self.note_principal_eur).desired_width(84.0),
                )
                .labelled_by(l1.id);
                let l2 = ui.label(ctx.t("Valuation Cap:"));
                ui.add(egui::TextEdit::singleline(&mut self.note_cap_eur).desired_width(92.0))
                    .labelled_by(l2.id);
                let l3 = ui.label(ctx.t("Discount %:"));
                ui.add(egui::TextEdit::singleline(&mut self.note_discount_pct).desired_width(44.0))
                    .labelled_by(l3.id);
                let l4 = ui.label(ctx.t("Priced Pre-Money:"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.note_pre_money_eur).desired_width(92.0),
                )
                .labelled_by(l4.id);
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "{} -> Effective Val: {} | Angel Post-Money: {:.2}% | Founders Retain: {:.2}%",
                    dil.conversion_mechanism,
                    format_money(dil.effective_valuation_cents, cur),
                    dil.angel_ownership_pct,
                    dil.founders_retained_pct
                ))
                .strong()
                .color(pal.accent),
            );
        });

        ui.add_space(8.0);
        // 3. Non-Dilutive Grant Directory (FFG, AWS, Wirtschaftsagentur Wien, Innovate UK, SBIR)
        let mut add_grant_task: Option<(String, String)> = None;
        widgets::card(ui, &pal, |ui| {
            ui.label(
                RichText::new(format!(
                    "Non-Dilutive Grants & Public R&D Funding ({})",
                    jur.label()
                ))
                .strong()
                .size(16.0)
                .color(pal.text),
            );
            ui.add_space(4.0);
            for g in grants_for(jur) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(g.name).strong().color(pal.good));
                    ui.label(
                        RichText::new(format!("({})", g.agency))
                            .small()
                            .color(pal.muted),
                    );
                    ui.label(RichText::new(g.funding_range).small().color(pal.accent));
                    if ui.button(format!("Queue {} ->", g.id)).clicked() {
                        add_grant_task = Some((g.name.to_string(), g.agency.to_string()));
                    }
                });
                ui.label(
                    RichText::new(format!("  {}", g.focus))
                        .small()
                        .color(pal.muted),
                );
                ui.add_space(3.0);
            }
        });

        ui.add_space(8.0);
        // 4. Steuerberater, Investor & e-Invoicing Export Pack
        widgets::card(ui, &pal, |ui| {
            ui.label(
                RichText::new(ctx.t("Exports for Steuerberater, Grants & Angels (AT/EU)"))
                    .strong()
                    .size(16.0)
                    .color(pal.text),
            );
            ui.label(
                RichText::new(
                    ctx.t("Writes self-contained files to %LOCALAPPDATA%\\smbcraft\\exports (or sibling exports/ under --db)."),
                )
                .small()
                .color(pal.muted),
            );
            ui.add_space(4.0);
            let export_dir = ctx
                .db_path
                .as_ref()
                .and_then(|p| p.parent().map(|d| d.join("exports")))
                .unwrap_or_else(|| std::env::temp_dir().join("smbcraft_exports"));
            ui.horizontal_wrapped(|ui| {
                if ui.button(ctx.t("Export Startup Pack (HTML)")).clicked() {
                    let view = ctx.engine.workspace_view();
                    let inp = StartupPackInput {
                        founder_cash_cents: cash_c,
                        angel_cents: angel_c,
                        grant_cents: grant_c,
                        hw_capex_cents: capex_c,
                        opex_monthly_cents: opex_c,
                        hire_gross_monthly_cents: hire_gross_c,
                        hire_count: hire_n,
                        geringfuegig: self.sim_geringfuegig,
                        note_principal_cents: principal_c,
                        note_cap_cents: cap_c,
                        note_discount_pct: disc,
                        note_pre_money_cents: pre_c,
                    };
                    let html = render_startup_pack_html(&view, &inp);
                    let path = export_dir.join(format!("startup_pack_{}.html", jur.code()));
                    match std::fs::create_dir_all(&export_dir)
                        .and_then(|()| std::fs::write(&path, html))
                    {
                        Ok(()) => {
                            ctx.status(format!("Exported startup pack -> {}", path.display()))
                        }
                        Err(e) => ctx.status(format!("Export failed: {e}")),
                    }
                }
                if ui.button(ctx.t("Export Cap Table (CSV)")).clicked() {
                    let view = ctx.engine.workspace_view();
                    let csv = render_cap_table_csv(&view);
                    let path = export_dir.join("cap_table.csv");
                    match std::fs::create_dir_all(&export_dir)
                        .and_then(|()| std::fs::write(&path, csv))
                    {
                        Ok(()) => {
                            ctx.status(format!("Exported Cap Table CSV -> {}", path.display()))
                        }
                        Err(e) => ctx.status(format!("Export failed: {e}")),
                    }
                }
                if ui.button(ctx.t("Export AT UVA / BMD (CSV)")).clicked() {
                    let view = ctx.engine.workspace_view();
                    let csv = render_at_uva_bmd_csv(&view);
                    let path = export_dir.join("uva_bmd_journal.csv");
                    match std::fs::create_dir_all(&export_dir)
                        .and_then(|()| std::fs::write(&path, csv))
                    {
                        Ok(()) => {
                            ctx.status(format!("Exported AT UVA/BMD CSV -> {}", path.display()))
                        }
                        Err(e) => ctx.status(format!("Export failed: {e}")),
                    }
                }
                if ui
                    .button(ctx.t("Export Invoice (ebInterface 6.1 XML)"))
                    .clicked()
                {
                    let view = ctx.engine.workspace_view();
                    if let Some(inv) = view.invoices.first() {
                        match render_ebinterface_xml(&view, &inv.id) {
                            Ok(xml) => {
                                let path =
                                    export_dir.join(format!("invoice_{}_ebinterface.xml", inv.id));
                                match std::fs::create_dir_all(&export_dir)
                                    .and_then(|()| std::fs::write(&path, xml))
                                {
                                    Ok(()) => ctx.status(format!(
                                        "Exported ebInterface 6.1 XML -> {}",
                                        path.display()
                                    )),
                                    Err(e) => ctx.status(format!("Export failed: {e}")),
                                }
                            }
                            Err(e) => ctx.status(format!("ebInterface export failed: {e}")),
                        }
                    } else {
                        ctx.status("No invoices available to export.");
                    }
                }
            });
        });

        if let Some((name, agency)) = add_grant_task {
            let _ = ctx.run_ok(
                Command::AddTask {
                    id: None,
                    title: format!("Prepare non-dilutive grant application: {name} ({agency})"),
                    project: Some("Grants & Funding".into()),
                    priority: Some(TaskPriority::High),
                },
                &format!("Queued grant task for {name}"),
            );
        }
    }
}
