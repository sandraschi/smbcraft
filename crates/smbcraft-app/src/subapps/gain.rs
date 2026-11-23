//! GainCraft + ContractCraft: clients and contracts.

use super::{sp, SubApp, SubPage};
use crate::context::{euros, parse_eur_cents, AppLocale, Page, SmbContext};
use crate::insights;
use crate::ui::charts::{self, eur_short};
use crate::ui::widgets;
use eframe::egui::{self, Ui};
use smbcraft_core::model::{format_eur, ContractStatus};
use smbcraft_core::Command;

const PAGES: &[SubPage] = &[
    sp(Page::Clients, 0, "Clients", "Kunden"),
    sp(Page::Contracts, 0, "Contracts", "Verträge"),
];

pub struct GainCraft {
    pub client_name: String,
    pub client_company: String,
    pub client_email: String,
    pub ctr_client_idx: usize,
    pub ctr_title: String,
    pub ctr_eur: String,
}

impl Default for GainCraft {
    fn default() -> Self {
        Self {
            client_name: String::new(),
            client_company: String::new(),
            client_email: String::new(),
            ctr_client_idx: 0,
            ctr_title: String::new(),
            ctr_eur: "3000.00".into(),
        }
    }
}

impl SubApp for GainCraft {
    fn id(&self) -> &'static str {
        "gaincraft"
    }
    fn monogram(&self) -> &'static str {
        "Ga"
    }
    fn title(&self, _locale: AppLocale) -> &'static str {
        "GainCraft + ContractCraft"
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn render(&mut self, ui: &mut Ui, page: Page, _sub: usize, ctx: &mut SmbContext) {
        if page == Page::Contracts {
            self.contracts(ui, ctx);
        } else {
            self.clients(ui, ctx);
        }
    }
}

impl GainCraft {
    fn clients(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        widgets::panel(
            ui,
            &pal,
            ctx.tr("Add client", "Kunde anlegen"),
            None,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.client_name)
                            .hint_text(ctx.tr("Contact name", "Ansprechperson")),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.client_company)
                            .hint_text(ctx.tr("Company", "Firma")),
                    );
                    ui.add(egui::TextEdit::singleline(&mut self.client_email).hint_text("Email"));
                    if widgets::primary(ui, &pal, ctx.tr("Add Client", "Kunde anlegen")).clicked() {
                        let cmd = Command::AddClient {
                            id: None,
                            name: self.client_name.clone(),
                            company: Some(self.client_company.clone()),
                            email: Some(self.client_email.clone()),
                            notes: None,
                        };
                        if ctx.run_ok(cmd, "Added client and saved to DB.") {
                            self.client_name.clear();
                            self.client_company.clear();
                            self.client_email.clear();
                        }
                    }
                });
            },
        );
        ui.add_space(10.0);
        let q = ctx.search_query.clone();
        let rev = insights::client_revenue(&ctx.engine.ws);
        widgets::two_up(
            ui,
            |ui| {
                widgets::panel(ui, &pal, ctx.tr("Clients", "Kunden"), None, |ui| {
                    egui::Grid::new("clients_grid")
                        .striped(true)
                        .min_col_width(100.0)
                        .show(ui, |ui| {
                            for h in ["ID", "Name", "Company", "Email"] {
                                widgets::th(ui, &pal, h);
                            }
                            ui.end_row();
                            for c in ctx.engine.ws.clients.iter().filter(|c| {
                                widgets::matches(&q, &[&c.name, &c.company, &c.email, &c.id])
                            }) {
                                ui.monospace(&c.id);
                                ui.label(&c.name);
                                ui.label(&c.company);
                                ui.label(&c.email);
                                ui.end_row();
                            }
                        });
                });
            },
            |ui| {
                widgets::panel(
                    ui,
                    &pal,
                    ctx.tr("Value per client", "Wert je Kunde"),
                    Some(ctx.tr(
                        "Invoiced plus active contracts",
                        "Fakturiert plus aktive Verträge",
                    )),
                    |ui| {
                        let items: Vec<_> = rev
                            .iter()
                            .enumerate()
                            .map(|(i, (n, p, o, k))| (n.clone(), euros(p + o + k), pal.series(i)))
                            .collect();
                        charts::hbars(ui, &pal, &items, &eur_short);
                    },
                );
            },
        );
    }

    fn contracts(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        widgets::panel(
            ui,
            &pal,
            ctx.tr("New contract", "Neuer Vertrag"),
            None,
            |ui| {
                if ctx.engine.ws.clients.is_empty() {
                    widgets::empty_state(
                        ui,
                        &pal,
                        ctx.tr("Add a client first.", "Zuerst einen Kunden anlegen."),
                    );
                    return;
                }
                if self.ctr_client_idx >= ctx.engine.ws.clients.len() {
                    self.ctr_client_idx = 0;
                }
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_label(ctx.tr("Client", "Kunde"))
                        .selected_text(&ctx.engine.ws.clients[self.ctr_client_idx].company)
                        .show_ui(ui, |ui| {
                            for (idx, c) in ctx.engine.ws.clients.iter().enumerate() {
                                ui.selectable_value(&mut self.ctr_client_idx, idx, &c.company);
                            }
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.ctr_title)
                            .hint_text(ctx.tr("Contract title", "Vertragstitel")),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.ctr_eur)
                            .desired_width(90.0)
                            .hint_text("EUR"),
                    );
                    if widgets::primary(ui, &pal, ctx.tr("Add Contract", "Vertrag anlegen"))
                        .clicked()
                    {
                        match parse_eur_cents(&self.ctr_eur) {
                            Some(cents) => {
                                let client_id =
                                    ctx.engine.ws.clients[self.ctr_client_idx].id.clone();
                                let cmd = Command::AddContract {
                                    id: None,
                                    client_id,
                                    title: self.ctr_title.clone(),
                                    value_cents: cents,
                                    renewal_date: None,
                                };
                                if ctx.run_ok(cmd, "Added contract and saved to DB.") {
                                    self.ctr_title.clear();
                                }
                            }
                            None => ctx.status("Enter a valid positive EUR amount."),
                        }
                    }
                });
            },
        );
        ui.add_space(10.0);
        let mut complete: Option<String> = None;
        let q = ctx.search_query.clone();
        widgets::two_up(
            ui,
            |ui| {
                widgets::panel(ui, &pal, ctx.tr("Contracts", "Verträge"), None, |ui| {
                    let ws = &ctx.engine.ws;
                    egui::Grid::new("contracts_grid")
                        .striped(true)
                        .min_col_width(90.0)
                        .show(ui, |ui| {
                            for h in [
                                "ID", "Title", "Client", "Value", "Status", "Renewal", "Action",
                            ] {
                                widgets::th(ui, &pal, h);
                            }
                            ui.end_row();
                            for c in ws.contracts.iter().filter(|c| {
                                widgets::matches(
                                    &q,
                                    &[&c.title, &c.id, &insights::client_name(ws, &c.client_id)],
                                )
                            }) {
                                ui.monospace(&c.id);
                                ui.label(&c.title);
                                ui.label(insights::client_name(ws, &c.client_id));
                                ui.label(format_eur(c.value_cents));
                                let col = if c.status == ContractStatus::Active {
                                    pal.good
                                } else {
                                    pal.muted
                                };
                                widgets::badge(ui, &pal, c.status.label(), col);
                                ui.label(&c.renewal_date);
                                if c.status == ContractStatus::Active {
                                    if ui.button("Complete").clicked() {
                                        complete = Some(c.id.clone());
                                    }
                                } else {
                                    ui.label("-");
                                }
                                ui.end_row();
                            }
                        });
                });
            },
            |ui| {
                widgets::panel(
                    ui,
                    &pal,
                    ctx.tr("Portfolio by status", "Portfolio nach Status"),
                    None,
                    |ui| {
                        let items: Vec<_> = insights::contracts_by_status(&ctx.engine.ws)
                            .into_iter()
                            .enumerate()
                            .map(|(i, (l, v))| (l, euros(v), pal.series(i)))
                            .collect();
                        charts::donut(
                            ui,
                            &pal,
                            &items,
                            190.0,
                            ctx.tr("contract value", "Vertragswert"),
                            &eur_short,
                        );
                    },
                );
            },
        );
        if let Some(id) = complete {
            ctx.run_ok(Command::CompleteContract { id }, "Contract completed.");
        }
    }
}
