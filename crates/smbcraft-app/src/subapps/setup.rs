//! Embedded full SetupCraft (`setupcraft`): the founding wizard and the
//! AT / UK / US founding desk (legal form & checklist, craft apps by stage,
//! cap table & vesting, funding with 14x employer cost and grants).
//!
//! SetupCraft owns the desk since 2026-12-16 (Sandra: "fold"); SMBCraft's
//! own copy is gone. The desk hands over to SMBCraft with one
//! `company.founding` bus event, imported here (or with `smb_setup_import`):
//! jurisdiction, currency, legal form, founding tasks and playbook, checklist,
//! cap table and grant application tasks. The exports that read SMBCraft's
//! own books (AT UVA/BMD journal, ebInterface invoice, cap table as SMBCraft
//! holds it) stay on this page.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use crate::ui::widgets;
use craft_biz_ui::app::Shell;
use eframe::egui::{RichText, Ui};
use setupcraft::app::SetupApp;
use smbcraft_core::auth::Permission;
use smbcraft_core::founding::{
    render_at_uva_bmd_csv, render_cap_table_csv, render_ebinterface_xml,
};
use smbcraft_core::{Command, SmbEngine};

const PAGES: &[SubPage] = &[
    sp(Page::Founding, 0, "Founding"),
    sp(Page::Backup, 0, "Backup"),
];

/// Seconds between two looks into the bus inbox.
const PENDING_EVERY: f64 = 2.0;

#[derive(Default)]
pub struct SetupCraft {
    shell: Option<Shell<SetupApp>>,
    pending: usize,
    pending_at: Option<f64>,
    pub backup: super::backup::BackupPage,
}

impl SubApp for SetupCraft {
    fn id(&self) -> &'static str {
        "setupcraft"
    }

    fn monogram(&self) -> &'static str {
        "Se"
    }

    fn title(&self, _locale: AppLocale) -> &'static str {
        "SetupCraft"
    }

    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }

    fn render(&mut self, ui: &mut Ui, page: Page, _sub: usize, ctx: &mut SmbContext) {
        if page == Page::Backup {
            self.backup.show(ui, ctx);
            return;
        }
        let now = ui.input(|i| i.time);
        if self.pending_at.is_none_or(|t| now - t >= PENDING_EVERY) {
            self.pending = SmbEngine::setupcraft_pending(None);
            self.pending_at = Some(now);
        }
        self.handover_bar(ui, ctx);
        ui.add_space(6.0);
        let shell = self.shell.get_or_insert_with(setupcraft::open_embedded);
        shell.set_lang_de(ctx.locale == AppLocale::Deutsch);
        shell.set_search(&ctx.search_query);
        shell.show(ui);
    }

    fn badge(&self, _ctx: &SmbContext) -> usize {
        self.pending
    }
}

impl SetupCraft {
    fn handover_bar(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        widgets::card(ui, &pal, |ui| {
            ui.horizontal_wrapped(|ui| {
                let ws = &ctx.engine.ws;
                let holders = if ctx.engine.role().has(Permission::ViewTeam) {
                    format!(" | {} {}", ws.shareholders.len(), ctx.t("shareholders"))
                } else {
                    String::new()
                };
                ui.label(
                    RichText::new(format!(
                        "{} | {} ({}){holders} | {} {}",
                        ws.title,
                        ws.jurisdiction.label(),
                        ws.currency.code(),
                        ws.founding_checklist_done.len(),
                        ctx.t("checklist steps done"),
                    ))
                    .color(pal.text),
                );
                ui.separator();
                let label = if self.pending > 0 {
                    format!("{} ({})", ctx.t("Import from SetupCraft"), self.pending)
                } else {
                    ctx.t("Import from SetupCraft").to_string()
                };
                let may_import = ctx.engine.role().has(Permission::AdminReset);
                let resp = ui
                    .add_enabled(may_import && self.pending > 0, eframe::egui::Button::new(label))
                    .on_hover_text(ctx.t(
                        "Takes over what SetupCraft handed over: country, legal form, founding tasks, checklist, cap table and grant applications.",
                    ));
                if resp.clicked() {
                    // run_cmd saves the workspace and reports an error itself.
                    let res = ctx.run_cmd(Command::ImportSetupcraft { root: None });
                    if res["ok"].as_bool() == Some(true) {
                        let d = &res["data"];
                        let n = d["founding"].as_array().map_or(0, Vec::len)
                            + d["onboarded"].as_array().map_or(0, Vec::len);
                        ctx.status(format!("Imported {n} SetupCraft hand-over(s)"));
                    }
                    self.pending_at = None;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(ctx.t("SMBCraft exports:"))
                        .small()
                        .color(pal.muted),
                );
                let export_dir = ctx
                    .db_path
                    .as_ref()
                    .and_then(|p| p.parent().map(|d| d.join("exports")))
                    .unwrap_or_else(|| std::env::temp_dir().join("smbcraft_exports"));
                let write = |ctx: &mut SmbContext, file: String, body: String, what: &str| {
                    let path = export_dir.join(file);
                    match std::fs::create_dir_all(&export_dir)
                        .and_then(|()| std::fs::write(&path, body))
                    {
                        Ok(()) => ctx.status(format!("Exported {what} -> {}", path.display())),
                        Err(e) => ctx.status(format!("Export failed: {e}")),
                    }
                };
                if ctx.engine.role().has(Permission::ViewTeam)
                    && ui.small_button(ctx.t("Cap Table (CSV)")).clicked()
                {
                    let csv = render_cap_table_csv(&ctx.engine.workspace_view());
                    write(ctx, "cap_table.csv".into(), csv, "Cap Table CSV");
                }
                if ui.small_button(ctx.t("AT UVA / BMD (CSV)")).clicked() {
                    let csv = render_at_uva_bmd_csv(&ctx.engine.workspace_view());
                    write(ctx, "uva_bmd_journal.csv".into(), csv, "AT UVA/BMD CSV");
                }
                if ui
                    .small_button(ctx.t("Invoice (ebInterface 6.1 XML)"))
                    .clicked()
                {
                    let view = ctx.engine.workspace_view();
                    match view.invoices.first() {
                        Some(inv) => match render_ebinterface_xml(&view, &inv.id) {
                            Ok(xml) => write(
                                ctx,
                                format!("invoice_{}_ebinterface.xml", inv.id),
                                xml,
                                "ebInterface 6.1 XML",
                            ),
                            Err(e) => ctx.status(format!("ebInterface export failed: {e}")),
                        },
                        None => ctx.status("No invoices available to export."),
                    }
                }
            });
        });
    }
}
