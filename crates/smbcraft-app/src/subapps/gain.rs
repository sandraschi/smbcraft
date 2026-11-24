//! GainCraft (clients) + Embedded full ContractCraft (`contractcraft-app`).

use super::{sp, SubApp, SubPage};
use crate::context::{euros, AppLocale, Page, SmbContext};
use crate::insights;
use crate::ui::charts::{self, eur_short};
use crate::ui::widgets;
use contractcraft_app::ContractApp;
use craft_biz_ui::app::Shell;
use eframe::egui::{self, RichText, Ui};
use smbcraft_core::Command;
use std::path::PathBuf;

const PAGES: &[SubPage] = &[
    sp(Page::Clients, 0, "Clients"),
    sp(Page::Contracts, 0, "Contracts"),
];

#[derive(Default)]
pub struct GainCraft {
    pub client_name: String,
    pub client_company: String,
    pub client_email: String,
    contracts_shell: Option<Shell<ContractApp>>,
    contracts_err: Option<String>,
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
        widgets::panel(ui, &pal, ctx.t("Add client"), None, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.client_name)
                        .hint_text(ctx.t("Contact name")),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.client_company)
                        .hint_text(ctx.t("Company")),
                );
                ui.add(egui::TextEdit::singleline(&mut self.client_email).hint_text("Email"));
                if widgets::primary(ui, &pal, ctx.t("Add Client")).clicked() {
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
        });
        ui.add_space(10.0);
        let q = ctx.search_query.clone();
        let rev = insights::client_revenue(&ctx.engine.ws);
        widgets::two_up(
            ui,
            |ui| {
                widgets::panel(ui, &pal, ctx.t("Clients"), None, |ui| {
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
                    ctx.t("Value per client"),
                    Some(ctx.t("Invoiced plus active contracts")),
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

    fn resolve_contracts_db(ctx: &SmbContext) -> PathBuf {
        match &ctx.db_path {
            None => std::env::temp_dir()
                .join(format!("smbcraft_contract_test_{}.db", uuid::Uuid::new_v4())),
            Some(smb_db) => {
                let default_smb_dir = std::env::var("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("smbcraft");
                if smb_db.parent() == Some(default_smb_dir.as_path()) {
                    contractcraft_app::default_db()
                } else {
                    smb_db
                        .parent()
                        .map(|p| p.join("contractcraft.db"))
                        .unwrap_or_else(contractcraft_app::default_db)
                }
            }
        }
    }

    fn contracts(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        if self.contracts_shell.is_none() && self.contracts_err.is_none() {
            let db = Self::resolve_contracts_db(ctx);
            match contractcraft_app::open_embedded(&db) {
                Ok(shell) => self.contracts_shell = Some(shell),
                Err(err) => self.contracts_err = Some(err),
            }
        }
        if let Some(ref err) = self.contracts_err {
            ui.label(
                RichText::new(format!("ContractCraft failed to open: {err}")).color(ctx.pal.bad),
            );
            return;
        }
        if let Some(ref mut shell) = self.contracts_shell {
            shell.set_lang_de(ctx.locale == AppLocale::Deutsch);
            shell.show(ui);
        }
    }
}
