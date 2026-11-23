//! Assistant: chat entry point and the help reference.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use crate::ui::widgets;
use eframe::egui::{self, RichText, Ui};

const PAGES: &[SubPage] = &[
    sp(Page::Chat, 0, "Chat", "Chat"),
    sp(Page::Help, 0, "Help", "Hilfe"),
];

#[derive(Default)]
pub struct AssistantCraft {
    pub chat_model: String,
    pub chat_prompt: String,
    pub chat_log: Vec<String>,
    pub help_tab: usize,
}

impl SubApp for AssistantCraft {
    fn id(&self) -> &'static str {
        "assistant"
    }
    fn monogram(&self) -> &'static str {
        "AI"
    }
    fn title(&self, locale: AppLocale) -> &'static str {
        locale.tr("Assistant", "Assistent")
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn render(&mut self, ui: &mut Ui, page: Page, _sub: usize, ctx: &mut SmbContext) {
        if page == Page::Help {
            self.help(ui, ctx);
        } else {
            self.chat(ui, ctx);
        }
    }
}

impl AssistantCraft {
    fn chat(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        widgets::panel(
            ui,
            &pal,
            "Chat",
            Some(ctx.tr(
                "Local-only until a model is configured",
                "Nur lokal, bis ein Modell gesetzt ist",
            )),
            |ui| {
                ui.horizontal(|ui| {
                    ui.label(ctx.tr("Model:", "Modell:"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.chat_model)
                            .desired_width(260.0)
                            .hint_text("e.g. gemma4:12b"),
                    );
                    if self.chat_model.trim().is_empty() {
                        widgets::badge(ui, &pal, "no model selected", pal.bad);
                    } else {
                        widgets::badge(
                            ui,
                            &pal,
                            &format!("model: {}", self.chat_model.trim()),
                            pal.good,
                        );
                    }
                });
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(ui.visuals().code_bg_color)
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.set_min_height(180.0);
                        if self.chat_log.is_empty() {
                            widgets::empty_state(
                                ui,
                                &pal,
                                ctx.tr("No messages yet.", "Noch keine Nachrichten."),
                            );
                        }
                        for line in &self.chat_log {
                            let col = if line.starts_with('>') {
                                pal.accent
                            } else {
                                pal.text
                            };
                            ui.label(RichText::new(line).color(col));
                        }
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.chat_prompt)
                            .desired_width(ui.available_width() - 90.0)
                            .hint_text(ctx.tr(
                                "Ask about invoices, expenses, or contracts...",
                                "Frage zu Rechnungen, Ausgaben oder Verträgen...",
                            )),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if widgets::primary(ui, &pal, ctx.tr("Send", "Senden")).clicked() || enter {
                        self.send();
                    }
                });
            },
        );
    }

    fn send(&mut self) {
        if self.chat_model.trim().is_empty() {
            self.chat_log
                .push("Error: no model selected. Enter a model name first.".into());
        } else if !self.chat_prompt.trim().is_empty() {
            let prompt = self.chat_prompt.trim().to_string();
            self.chat_log.push(format!("> {prompt}"));
            self.chat_log.push(
                "Not answered here: the desktop chat has no model backend yet. Use `smbcraft-mcp mcp` for LLM tool calls over MCP."
                    .into(),
            );
            self.chat_prompt.clear();
        }
    }

    fn help(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        let tabs = [
            "Get Started",
            "Modules",
            "Layouts & Skins",
            "CLI & MCP",
            "Shortcuts",
            "Technical Info",
        ];
        ui.horizontal_wrapped(|ui| {
            for (idx, lbl) in tabs.iter().enumerate() {
                if ui.selectable_label(self.help_tab == idx, *lbl).clicked() {
                    self.help_tab = idx;
                }
            }
        });
        ui.add_space(6.0);
        widgets::card(ui, &pal, |ui| match self.help_tab {
            0 => {
                ui.strong("What is this?");
                ui.label("SMBCraft is a pure-Rust, local-first small business and freelancer backoffice suite.");
                ui.label("It bundles the backoffice crafts on one SQLite-backed engine shared by the desktop app, the CLI and MCP.");
                ui.add_space(6.0);
                ui.strong("Find your way");
                ui.label("- Each craft has its own section; open a section to see its pages.");
                ui.label("- Click a KPI tile on the Overview to jump to its module.");
                ui.label("- The filter box narrows every table on the current page.");
            }
            1 => {
                ui.strong("Bundled crafts");
                ui.label(
                    "- HelmCraft: Overview, Treasury & Runway, Risk Radar, Briefing & Snapshots.",
                );
                ui.label("- BillCraft: Invoices, Receivables (aging, by client, open items).");
                ui.label("- SpendCraft: Expenses, Deductibles & Categories.");
                ui.label("- MoneyCraft: Bank Accounts, Cash Reserves.");
                ui.label("- TeamCraft + HireCraft: Directory, Onboard Employee, Employee Card.");
                ui.label("- GainCraft + ContractCraft: Clients, Contracts.");
                ui.label("- AssetCraft + StockCraft: Hardware Assets, Catalog & Stock.");
                ui.label("- TaskCraft: Task Board. WikiCraft: SOPs & Checklists.");
            }
            2 => {
                ui.strong("Layouts (View > Layout, Ctrl+Shift+L)");
                ui.label("- Sidebar: collapsible craft tree on the left.");
                ui.label("- Tabs: crafts across the top, pages as a second row.");
                ui.label("- Rail: compact icon rail, pages as tabs above the content.");
                ui.label(
                    "- Split: two pages side by side; pick the right-hand page from its menu.",
                );
                ui.add_space(6.0);
                ui.strong("Skins (View > Skin, Ctrl+Shift+T)");
                ui.label("Midnight, Daylight, Fjord, Sakura, Ember and High Contrast. All meet WCAG AA text contrast.");
                ui.label("Skin, layout, language and zoom are remembered next to the database.");
            }
            3 => {
                ui.strong("CLI read & export (smbcraft-mcp)");
                for l in [
                    ".\\start.ps1 -Smoke",
                    ".\\start.ps1 -Cli status | summary | cockpit | snapshots",
                    ".\\start.ps1 -Cli clients | invoices | expenses | contracts | tasks",
                    ".\\start.ps1 -Cli accounts | assets | members | wiki | products",
                    ".\\start.ps1 -Cli search wien",
                    ".\\start.ps1 -Cli export-csv invoices",
                ] {
                    ui.monospace(l);
                }
                ui.add_space(6.0);
                ui.strong("CLI write commands (SQLite-persisted)");
                for l in [
                    ".\\start.ps1 -Cli add-client --name \"Ada\" --company \"Analytical\"",
                    ".\\start.ps1 -Cli add-invoice --client-id cli_tuw --title \"S2\" --amount-cents 150000",
                    ".\\start.ps1 -Cli pay-invoice inv_2026_002",
                    ".\\start.ps1 -Cli save-snapshot --note \"Board review\"",
                ] {
                    ui.monospace(l);
                }
                ui.add_space(6.0);
                ui.strong("MCP server (stdio)");
                ui.monospace(".\\start.ps1 -Mcp");
            }
            4 => {
                ui.strong("Keyboard shortcuts");
                for l in [
                    "Ctrl + K: command palette (Enter runs the first match)",
                    "F1: help",
                    "Alt + Down / Alt + Up: next / previous page",
                    "Ctrl + Shift + L: next layout",
                    "Ctrl + Shift + T: next skin",
                    "Ctrl + mouse wheel, Ctrl + Plus / Minus / 0: zoom",
                    "Tab / Shift + Tab: move focus between controls",
                ] {
                    ui.label(l);
                }
            }
            _ => {
                ui.strong("Architecture & persistence");
                ui.label("- L1 smbcraft-core: domain model, P&L rollup, SQLite store, Command::dispatch.");
                ui.label("- L2 smbcraft-mcp: clap CLI and MCP stdio server.");
                ui.label("- L3 smbcraft-app: eframe/egui 0.37 shell; each craft is a SubApp module with its own state.");
                ui.label("- Charts are drawn with the egui painter; no plotting dependency.");
            }
        });
    }
}
