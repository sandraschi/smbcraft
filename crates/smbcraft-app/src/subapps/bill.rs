//! BillCraft: invoices and receivables.

use super::{sp, SubApp, SubPage};
use crate::context::{euros, parse_eur_cents, AppLocale, Page, SmbContext};
use crate::insights;
use crate::ui::charts::{self, eur_short};
use crate::ui::theme::Palette;
use crate::ui::widgets;
use eframe::egui::{self, Color32, Ui};
use smbcraft_core::model::{format_eur, InvoiceStatus};
use smbcraft_core::Command;

const PAGES: &[SubPage] = &[
    sp(Page::Invoices, 0, "Invoices", "Rechnungen"),
    sp(Page::Invoices, 1, "Receivables", "Forderungen"),
];

pub struct BillCraft {
    pub client_idx: usize,
    pub title: String,
    pub eur: String,
}

impl Default for BillCraft {
    fn default() -> Self {
        Self {
            client_idx: 0,
            title: String::new(),
            eur: "1200.00".into(),
        }
    }
}

pub fn status_color(pal: &Palette, s: InvoiceStatus) -> Color32 {
    match s {
        InvoiceStatus::Draft => pal.muted,
        InvoiceStatus::Sent => pal.warn,
        InvoiceStatus::Paid => pal.good,
    }
}

impl SubApp for BillCraft {
    fn id(&self) -> &'static str {
        "billcraft"
    }
    fn monogram(&self) -> &'static str {
        "Bi"
    }
    fn title(&self, _locale: AppLocale) -> &'static str {
        "BillCraft"
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn render(&mut self, ui: &mut Ui, _page: Page, sub: usize, ctx: &mut SmbContext) {
        if sub == 1 {
            receivables(ui, ctx);
        } else {
            self.invoices(ui, ctx);
        }
    }
}

impl BillCraft {
    fn invoices(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        widgets::panel(
            ui,
            &pal,
            ctx.tr("New invoice", "Neue Rechnung"),
            None,
            |ui| {
                if ctx.engine.ws.clients.is_empty() {
                    widgets::empty_state(
                        ui,
                        &pal,
                        ctx.tr(
                            "Add a client first (GainCraft > Clients).",
                            "Zuerst einen Kunden anlegen (GainCraft > Kunden).",
                        ),
                    );
                    return;
                }
                if self.client_idx >= ctx.engine.ws.clients.len() {
                    self.client_idx = 0;
                }
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_label(ctx.tr("Client", "Kunde"))
                        .selected_text(insights::client_name(
                            &ctx.engine.ws,
                            &ctx.engine.ws.clients[self.client_idx].id,
                        ))
                        .show_ui(ui, |ui| {
                            for (idx, c) in ctx.engine.ws.clients.iter().enumerate() {
                                ui.selectable_value(&mut self.client_idx, idx, &c.company);
                            }
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.title)
                            .hint_text(ctx.tr("Invoice title", "Rechnungstitel")),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.eur)
                            .desired_width(90.0)
                            .hint_text("EUR"),
                    );
                    if widgets::primary(ui, &pal, ctx.tr("Create Invoice", "Rechnung erstellen"))
                        .clicked()
                    {
                        match parse_eur_cents(&self.eur) {
                            Some(cents) => {
                                let client_id = ctx.engine.ws.clients[self.client_idx].id.clone();
                                let cmd = Command::AddInvoice {
                                    id: None,
                                    client_id,
                                    title: self.title.clone(),
                                    amount_cents: cents,
                                    due_date: None,
                                };
                                if ctx.run_ok(cmd, "Created invoice and saved to DB.") {
                                    self.title.clear();
                                }
                            }
                            None => ctx.status("Enter a valid positive EUR amount."),
                        }
                    }
                });
            },
        );
        ui.add_space(10.0);

        let mut pay_id: Option<String> = None;
        let mut send_id: Option<String> = None;
        let q = ctx.search_query.clone();
        widgets::panel(
            ui,
            &pal,
            ctx.tr("All invoices", "Alle Rechnungen"),
            None,
            |ui| {
                let ws = &ctx.engine.ws;
                let rows: Vec<_> = ws
                    .invoices
                    .iter()
                    .filter(|i| {
                        widgets::matches(
                            &q,
                            &[&i.title, &i.id, &insights::client_name(ws, &i.client_id)],
                        )
                    })
                    .collect();
                if rows.is_empty() {
                    widgets::empty_state(
                        ui,
                        &pal,
                        ctx.tr("No invoices match.", "Keine passenden Rechnungen."),
                    );
                    return;
                }
                egui::Grid::new("invoices_grid")
                    .striped(true)
                    .min_col_width(100.0)
                    .show(ui, |ui| {
                        for h in ["ID", "Title", "Client", "Due", "Amount", "Status", "Action"] {
                            widgets::th(ui, &pal, h);
                        }
                        ui.end_row();
                        for inv in rows {
                            ui.monospace(&inv.id);
                            ui.label(&inv.title);
                            ui.label(insights::client_name(ws, &inv.client_id));
                            ui.label(&inv.due_date);
                            ui.label(format_eur(inv.amount_cents));
                            widgets::badge(
                                ui,
                                &pal,
                                inv.status.label(),
                                status_color(&pal, inv.status),
                            );
                            ui.horizontal(|ui| {
                                if inv.status == InvoiceStatus::Draft && ui.button("Send").clicked()
                                {
                                    send_id = Some(inv.id.clone());
                                }
                                if inv.status != InvoiceStatus::Paid {
                                    if ui.button("Mark Paid").clicked() {
                                        pay_id = Some(inv.id.clone());
                                    }
                                } else {
                                    ui.label("-");
                                }
                            });
                            ui.end_row();
                        }
                    });
            },
        );
        if let Some(id) = send_id {
            ctx.run_ok(Command::SendInvoice { id }, "Invoice sent.");
        }
        if let Some(id) = pay_id {
            ctx.run_ok(Command::MarkInvoicePaid { id }, "Invoice marked paid.");
        }
    }
}

fn receivables(ui: &mut Ui, ctx: &mut SmbContext) {
    let pal = ctx.pal;
    let today = chrono::Local::now().date_naive();
    let aging = insights::receivables_aging(&ctx.engine.ws, today);
    let kpis = [
        widgets::Kpi {
            title: ctx.tr("Outstanding", "Offen"),
            value: format_eur(ctx.summary.outstanding_cents),
            accent: pal.warn,
            trend: None,
            hint: None,
        },
        widgets::Kpi {
            title: ctx.tr("Overdue", "Überfällig"),
            value: format_eur(aging[1] + aging[2] + aging[3]),
            accent: pal.bad,
            trend: None,
            hint: None,
        },
        widgets::Kpi {
            title: ctx.tr("Paid to date", "Bisher bezahlt"),
            value: format_eur(ctx.summary.paid_revenue_cents),
            accent: pal.good,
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
                ctx.tr("Aging", "Fälligkeit"),
                Some(ctx.tr(
                    "Unpaid invoices by days past due",
                    "Offene Rechnungen nach Verzug",
                )),
                |ui| {
                    let colors = [pal.good, pal.warn, pal.series(5), pal.bad];
                    let items: Vec<_> = insights::AGING_LABELS
                        .iter()
                        .zip(aging)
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
                ctx.tr("By client", "Nach Kunde"),
                Some(ctx.tr("Paid vs. open", "Bezahlt vs. offen")),
                |ui| {
                    let rev = insights::client_revenue(&ctx.engine.ws);
                    let items: Vec<_> = rev
                        .iter()
                        .flat_map(|(n, p, o, _)| {
                            [
                                (format!("{n} paid"), euros(*p), pal.good),
                                (format!("{n} open"), euros(*o), pal.warn),
                            ]
                        })
                        .filter(|i| i.1 > 0.0)
                        .collect();
                    charts::hbars(ui, &pal, &items, &eur_short);
                },
            );
        },
    );
    ui.add_space(10.0);
    widgets::panel(
        ui,
        &pal,
        ctx.tr("Open items", "Offene Posten"),
        None,
        |ui| {
            let ws = &ctx.engine.ws;
            let mut open: Vec<_> = ws
                .invoices
                .iter()
                .filter(|i| i.status != InvoiceStatus::Paid)
                .collect();
            open.sort_by(|a, b| a.due_date.cmp(&b.due_date));
            if open.is_empty() {
                widgets::empty_state(ui, &pal, ctx.tr("Nothing outstanding.", "Nichts offen."));
                return;
            }
            egui::Grid::new("receivables_grid")
                .striped(true)
                .min_col_width(110.0)
                .show(ui, |ui| {
                    for h in ["Due", "Client", "Title", "Amount", "Status"] {
                        widgets::th(ui, &pal, h);
                    }
                    ui.end_row();
                    for inv in open {
                        let late = insights::parse_date(&inv.due_date).is_some_and(|d| d < today);
                        ui.label(&inv.due_date);
                        ui.label(insights::client_name(ws, &inv.client_id));
                        ui.label(&inv.title);
                        ui.label(format_eur(inv.amount_cents));
                        if late {
                            widgets::badge(ui, &pal, "Overdue", pal.bad);
                        } else {
                            widgets::badge(
                                ui,
                                &pal,
                                inv.status.label(),
                                status_color(&pal, inv.status),
                            );
                        }
                        ui.end_row();
                    }
                });
        },
    );
}
