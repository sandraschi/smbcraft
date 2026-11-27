//! SetupCraft: Company Founding & Legal Desk for Austria (AT), UK, and US.
//! Supports Solo (Einzelfirma / Sole Trader / LLC) and Startup with Mates
//! (FlexCo, GmbH, UK Ltd, Multi-Member LLC, Delaware C-Corp).

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use crate::ui::widgets;
use eframe::egui::{self, RichText, Ui};
use smbcraft_core::founding::{find_form, forms_for, FounderMode, LEGAL_FORMS};
use smbcraft_core::model::{format_money, CurrencyCode, Jurisdiction};
use smbcraft_core::Command;

const PAGES: &[SubPage] = &[
    sp(Page::Founding, 0, "Founding Wizard"),
    sp(Page::Founding, 1, "Country & App Matrix"),
    sp(Page::Founding, 2, "Cap Table & Vesting"),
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
                    RichText::new("Start Here: Legal Form & Launch Wizard (AT / UK / US)")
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
                    "Orientation only -- not legal or tax advice. Verify filings with a local Notar, Steuerberater, Solicitor, or CPA.",
                )
                .small()
                .color(ctx.pal.muted),
            );
            ui.add_space(6.0);

            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Country:").strong().color(ctx.pal.text));
                for c in Jurisdiction::ALL {
                    if ui.selectable_label(self.country == c, c.label()).clicked() {
                        self.country = c;
                        self.ensure_valid_form();
                    }
                }
                ui.separator();
                ui.label(RichText::new("Team:").strong().color(ctx.pal.text));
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
                ui.label("Company / Trade Name:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.company_name)
                        .desired_width(220.0)
                        .hint_text("Joe Shmoe Labs"),
                );
                ui.checkbox(&mut self.reset_demo, "Clear demo records first");
                if ui
                    .button(RichText::new("Initialize Checklist, Wiki & Currency").strong())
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
                if ui.button("Open Task Board ->").clicked() {
                    ctx.navigate(Page::Tasks, 0);
                }
                if ui.button("Open Wiki Playbook ->").clicked() {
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
                RichText::new("Which SMBCraft Apps Do You Need by Stage & Country?")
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
                ui.label("Quick switch jurisdiction:");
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
                ui.label("Currency:");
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
                    ui.strong("Stage");
                    ui.strong("Craft App");
                    ui.strong("AT / UK / US Role");
                    ui.strong("Launch");
                    ui.end_row();
                    for &(stage, app, desc, page) in rows {
                        ui.label(stage);
                        ui.label(RichText::new(app).strong().color(ctx.pal.accent));
                        ui.label(RichText::new(desc).small());
                        if ui.button("Open ->").clicked() {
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
                    RichText::new("Co-Founder Cap Table & 4-Year Vesting")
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
                    "Standard startup split: 48-month vesting with a 12-month cliff (nothing vests if a co-founder leaves before Month 12). US C-Corp founders must mail IRS Section 83(b) within 30 days of grant.",
                )
                .small()
                .color(pal.muted),
            );
        });

        ui.add_space(8.0);
        widgets::card(ui, &pal, |ui| {
            ui.label(
                RichText::new("Add Founder / Shareholder Grant")
                    .strong()
                    .color(pal.text),
            );
            ui.horizontal_wrapped(|ui| {
                let l_name = ui.label("Name:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_sh_name)
                        .desired_width(140.0)
                        .hint_text("Joe Shmoe"),
                )
                .labelled_by(l_name.id);
                let l_role = ui.label("Role:");
                ui.add(egui::TextEdit::singleline(&mut self.new_sh_role).desired_width(110.0))
                    .labelled_by(l_role.id);
                let l_shares = ui.label("Shares:");
                ui.add(egui::TextEdit::singleline(&mut self.new_sh_shares).desired_width(90.0))
                    .labelled_by(l_shares.id);
                let l_vest = ui.label("Vesting (mo):");
                ui.add(egui::TextEdit::singleline(&mut self.new_sh_vesting).desired_width(40.0))
                    .labelled_by(l_vest.id);
                let l_cliff = ui.label("Cliff (mo):");
                ui.add(egui::TextEdit::singleline(&mut self.new_sh_cliff).desired_width(40.0))
                    .labelled_by(l_cliff.id);
                let l_paid = ui.label(format!("Paid ({}):", cur.code()));
                ui.add(egui::TextEdit::singleline(&mut self.new_sh_paid_eur).desired_width(70.0))
                    .labelled_by(l_paid.id);
                if ui.button("Add Grant").clicked() {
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
                        "No equity grants yet. Add founders above or bootstrap a 'Startup with Mates' workspace in the Founding Wizard tab.",
                    )
                    .color(pal.muted),
                );
            } else {
                egui::Grid::new("cap_table_grid")
                    .striped(true)
                    .min_col_width(80.0)
                    .show(ui, |ui| {
                        ui.strong("Shareholder");
                        ui.strong("Role");
                        ui.strong("Shares");
                        ui.strong("Split %");
                        ui.strong("Vested Today");
                        ui.strong("Schedule");
                        ui.strong("Paid-In");
                        ui.strong("83(b)");
                        ui.strong("Action");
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
}
