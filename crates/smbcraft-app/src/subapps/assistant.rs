//! Assistant: chat grounded in the business data, the AI provider settings,
//! and the help reference.
//!
//! Requests run on a worker thread (`smbcraft_ai::spawn_ask`); the shell
//! calls [`AssistantCraft::poll`] every frame so an answer lands even while
//! another page is open.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use crate::ui::theme::Palette;
use crate::ui::widgets;
use eframe::egui::{self, Key, Modifiers, RichText, Ui};
use smbcraft_ai::{AiSettings, KeyStatus, Preset, Turn};
use smbcraft_core::auth::Role;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

const PAGES: &[SubPage] = &[
    sp(Page::Chat, 0, "Chat"),
    sp(Page::Chat, 1, "AI Provider"),
    sp(Page::Help, 0, "Help"),
];

const SUGGESTIONS: [&str; 4] = [
    "Which invoices are unpaid, and what is the total?",
    "Summarise our cash position and runway in three bullet points.",
    "What should I prioritise this week?",
    "Which catalog items are low on stock?",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    User,
    Assistant,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatEntry {
    pub kind: EntryKind,
    pub text: String,
}

/// A running request: answer channel, start time, model name.
type Pending = (Receiver<Result<String, String>>, Instant, String);

#[derive(Default)]
pub struct AssistantCraft {
    pub settings: AiSettings,
    saved: AiSettings,
    settings_path: Option<PathBuf>,
    pub log: Vec<ChatEntry>,
    pub prompt: String,
    pending: Option<Pending>,
    pub models: Vec<String>,
    models_rx: Option<Receiver<Result<Vec<String>, String>>>,
    models_note: Option<Result<String, String>>,
    save_note: Option<Result<String, String>>,
    show_context: bool,
    pub help_tab: usize,
    pub mcp_filter: String,
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// Host part of an endpoint, for "your data goes to ..." notes.
fn host_of(endpoint: &str) -> &str {
    let rest = endpoint.split_once("://").map_or(endpoint, |(_, r)| r);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

/// What a question carries about the business, limited to the active role.
fn business_context(ctx: &SmbContext) -> String {
    let mut text = smbcraft_core::assistant::context(&ctx.engine);
    if let Some(live) = ctx.live.summary_for_ai(ctx.engine.role()) {
        text.push_str("\n\n");
        text.push_str(&live);
    }
    text
}

impl AssistantCraft {
    /// Load provider settings stored next to the database.
    pub fn attach_settings(&mut self, path: PathBuf) {
        self.settings = smbcraft_ai::load(&path);
        self.saved = self.settings.clone();
        self.settings_path = Some(path);
    }

    pub fn is_busy(&self) -> bool {
        self.pending.is_some()
    }

    /// The conversation as model turns (errors are not sent back).
    pub fn turns(&self) -> Vec<Turn> {
        self.log
            .iter()
            .filter_map(|e| match e.kind {
                EntryKind::User => Some(Turn::user(e.text.clone())),
                EntryKind::Assistant => Some(Turn::assistant(e.text.clone())),
                EntryKind::Error => None,
            })
            .collect()
    }

    /// Start a request. Returns false when one is already running or the
    /// question is empty.
    pub fn send(&mut self, question: &str, ctx: &SmbContext) -> bool {
        let q = question.trim().to_string();
        if q.is_empty() || self.pending.is_some() {
            return false;
        }
        let history = self.turns();
        let context = self.settings.ground.then(|| business_context(ctx));
        self.log.push(ChatEntry {
            kind: EntryKind::User,
            text: q.clone(),
        });
        let rx = smbcraft_ai::spawn_ask(self.settings.clone(), context, history, q);
        self.pending = Some((rx, Instant::now(), self.settings.model.clone()));
        true
    }

    /// Collect finished work. Returns a status line when something arrived.
    pub fn poll(&mut self, ectx: &egui::Context) -> Option<String> {
        let mut status = None;
        if let Some((rx, _, model)) = &self.pending {
            match rx.try_recv() {
                Ok(Ok(answer)) => {
                    status = Some(format!("Answer from {model}."));
                    self.log.push(ChatEntry {
                        kind: EntryKind::Assistant,
                        text: answer,
                    });
                    self.pending = None;
                }
                Ok(Err(err)) => {
                    status = Some(format!("AI request failed: {err}"));
                    self.log.push(ChatEntry {
                        kind: EntryKind::Error,
                        text: err,
                    });
                    self.pending = None;
                }
                Err(TryRecvError::Empty) => ectx.request_repaint_after(Duration::from_millis(150)),
                Err(TryRecvError::Disconnected) => {
                    self.log.push(ChatEntry {
                        kind: EntryKind::Error,
                        text: "The request worker stopped without an answer.".into(),
                    });
                    self.pending = None;
                }
            }
        }
        if let Some(rx) = &self.models_rx {
            match rx.try_recv() {
                Ok(Ok(models)) => {
                    let n = models.len();
                    self.models = models;
                    self.models_note = Some(Ok(format!("Reachable: {n} models offered.")));
                    if self.settings.model.trim().is_empty() {
                        if let Some(first) = self.models.iter().find(|m| !m.contains("embed")) {
                            self.settings.model = first.clone();
                        }
                    }
                    self.models_rx = None;
                }
                Ok(Err(err)) => {
                    self.models_note = Some(Err(err));
                    self.models_rx = None;
                }
                Err(TryRecvError::Empty) => ectx.request_repaint_after(Duration::from_millis(150)),
                Err(TryRecvError::Disconnected) => self.models_rx = None,
            }
        }
        status
    }

    fn load_models(&mut self) {
        self.models_note = None;
        self.models_rx = Some(smbcraft_ai::spawn_models(self.settings.clone()));
    }

    fn save(&mut self) {
        self.save_note = Some(match &self.settings_path {
            Some(p) => smbcraft_ai::save(p, &self.settings)
                .map(|()| {
                    self.saved = self.settings.clone();
                    format!("Saved to {}", p.display())
                })
                .map_err(|e| format!("Could not save: {e}")),
            None => {
                self.saved = self.settings.clone();
                Ok("Applied for this session (no database file, so nothing is written).".into())
            }
        });
    }
}

impl SubApp for AssistantCraft {
    fn id(&self) -> &'static str {
        "assistant"
    }
    fn monogram(&self) -> &'static str {
        "AI"
    }
    fn title(&self, locale: AppLocale) -> &'static str {
        locale.t("Assistant")
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn render(&mut self, ui: &mut Ui, page: Page, sub: usize, ctx: &mut SmbContext) {
        match (page, sub) {
            (Page::Help, _) => self.help(ui, ctx),
            (Page::Chat, 1) => self.provider_page(ui, ctx),
            _ => self.chat(ui, ctx),
        }
    }
}

impl AssistantCraft {
    fn provider_strip(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        let s = self.settings.clone();
        widgets::card(ui, &pal, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(s.preset.label()).strong().color(pal.text));
                let model = if s.model.trim().is_empty() {
                    ctx.t("no model selected").to_string()
                } else {
                    s.model.clone()
                };
                ui.label(RichText::new(model).monospace().color(pal.muted));
                if s.is_local() {
                    widgets::badge(ui, &pal, ctx.t("Local: nothing leaves this PC"), pal.good);
                } else {
                    widgets::badge(
                        ui,
                        &pal,
                        &format!(
                            "{} {}",
                            ctx.t("Cloud: questions go to"),
                            host_of(&s.endpoint)
                        ),
                        pal.warn,
                    );
                }
                if let KeyStatus::Missing(var) = s.key_status(&env) {
                    widgets::badge(ui, &pal, &format!("{var} {}", ctx.t("not set")), pal.bad);
                }
            });
            ui.horizontal_wrapped(|ui| {
                let label = format!(
                    "{} ({}: {})",
                    ctx.t("Include business data"),
                    ctx.t("role"),
                    ctx.engine.role().label()
                );
                ui.checkbox(&mut self.settings.ground, label)
                    .on_hover_text(ctx.t("Only sections your role may view are sent."));
                if ui.button(ctx.t("AI settings")).clicked() {
                    ctx.navigate(Page::Chat, 1);
                }
                if ui
                    .add_enabled(
                        !self.log.is_empty() && self.pending.is_none(),
                        egui::Button::new(ctx.t("Clear chat")),
                    )
                    .clicked()
                {
                    self.log.clear();
                }
                if ui
                    .add_enabled(!self.log.is_empty(), egui::Button::new(ctx.t("Copy MD")))
                    .clicked()
                {
                    let mut md = format!(
                        "# SMBCraft AI Assistant Transcript\n\n- **Model:** {}\n\n---\n\n",
                        self.settings.model
                    );
                    for entry in &self.log {
                        let role = match entry.kind {
                            EntryKind::User => "User",
                            EntryKind::Assistant => "Assistant",
                            EntryKind::Error => "Error",
                        };
                        md.push_str(&format!("### {role}\n\n{}\n\n", entry.text));
                    }
                    ui.ctx().copy_text(md);
                    self.log.push(ChatEntry {
                        kind: EntryKind::Assistant,
                        text: "Copied chat transcript Markdown to clipboard.".to_string(),
                    });
                }
                if ui
                    .add_enabled(!self.log.is_empty(), egui::Button::new(ctx.t("Export .md")))
                    .clicked()
                {
                    let mut md = format!(
                        "# SMBCraft AI Assistant Transcript\n\n- **Model:** {}\n\n---\n\n",
                        self.settings.model
                    );
                    for entry in &self.log {
                        let role = match entry.kind {
                            EntryKind::User => "User",
                            EntryKind::Assistant => "Assistant",
                            EntryKind::Error => "Error",
                        };
                        md.push_str(&format!("### {role}\n\n{}\n\n", entry.text));
                    }
                    let dir = std::env::var("LOCALAPPDATA")
                        .map(|d| std::path::PathBuf::from(d).join("SMBCraft").join("chats"))
                        .unwrap_or_else(|_| std::path::PathBuf::from("chats"));
                    let ts = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let path = dir.join(format!("chat_{ts}.md"));
                    if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&path, md).is_ok() {
                        self.log.push(ChatEntry {
                            kind: EntryKind::Assistant,
                            text: format!("Exported chat transcript to {}", path.display()),
                        });
                    }
                }
                if ui
                    .selectable_label(self.show_context, ctx.t("What the model sees"))
                    .clicked()
                {
                    self.show_context = !self.show_context;
                }
            });
            if self.show_context {
                let text = if self.settings.ground {
                    business_context(ctx)
                } else {
                    ctx.t("Business data is not sent.").to_string()
                };
                egui::ScrollArea::vertical()
                    .id_salt("ai_context_preview")
                    .max_height(200.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(text).monospace().size(12.0))
                                .selectable(true),
                        );
                    });
            }
        });
    }

    fn chat(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        self.provider_strip(ui, ctx);
        ui.add_space(8.0);

        if self.settings.model.trim().is_empty() {
            widgets::panel(
                ui,
                &pal,
                ctx.t("Choose a model first"),
                Some(ctx.t("Pick a provider and load its models in AI settings.")),
                |ui| {
                    if widgets::primary(ui, &pal, ctx.t("Open AI settings")).clicked() {
                        ctx.navigate(Page::Chat, 1);
                    }
                },
            );
            ui.add_space(8.0);
        }

        let mut ask: Option<String> = None;
        let log_height = (ui.available_height() - 150.0).max(220.0);
        widgets::card(ui, &pal, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("ai_chat_log")
                .stick_to_bottom(true)
                .auto_shrink([false, true])
                .max_height(log_height)
                .show(ui, |ui| {
                    if self.log.is_empty() {
                        ui.label(
                            RichText::new(
                                ctx.t(
                                    "Ask about invoices, cash, contracts, stock or the team. Try:",
                                ),
                            )
                            .color(pal.muted),
                        );
                        ui.add_space(4.0);
                        for s in SUGGESTIONS {
                            if ui
                                .add_enabled(
                                    !self.settings.model.trim().is_empty(),
                                    egui::Button::new(s),
                                )
                                .clicked()
                            {
                                ask = Some(s.to_string());
                            }
                        }
                    }
                    let width = ui.available_width();
                    for (i, e) in self.log.iter().enumerate() {
                        let (fill, stroke, who) = match e.kind {
                            EntryKind::User => {
                                (pal.tint(pal.accent, 0.16), pal.accent, ctx.t("You"))
                            }
                            EntryKind::Assistant => (pal.card, pal.border, "Assistant"),
                            EntryKind::Error => (pal.tint(pal.bad, 0.12), pal.bad, ctx.t("Error")),
                        };
                        let layout = if e.kind == EntryKind::User {
                            egui::Layout::top_down(egui::Align::Max)
                        } else {
                            egui::Layout::top_down(egui::Align::Min)
                        };
                        ui.with_layout(layout, |ui| {
                            egui::Frame::new()
                                .fill(fill)
                                .stroke(egui::Stroke::new(1.0, stroke))
                                .corner_radius(egui::CornerRadius::same(10))
                                .inner_margin(egui::Margin::same(10))
                                .show(ui, |ui| {
                                    ui.set_max_width(width * 0.78);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(who).size(12.0).strong().color(pal.muted),
                                        );
                                        if e.kind == EntryKind::Assistant
                                            && ui.small_button(ctx.t("Copy")).clicked()
                                        {
                                            ui.ctx().copy_text(e.text.clone());
                                        }
                                    });
                                    ui.add(
                                        egui::Label::new(RichText::new(&e.text).color(pal.text))
                                            .selectable(true)
                                            .wrap(),
                                    );
                                    if e.kind == EntryKind::Error
                                        && i + 1 == self.log.len()
                                        && ui.small_button(ctx.t("Open AI settings")).clicked()
                                    {
                                        ctx.navigate(Page::Chat, 1);
                                    }
                                });
                        });
                        ui.add_space(6.0);
                    }
                    if let Some((_, started, model)) = &self.pending {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new());
                            ui.label(
                                RichText::new(format!(
                                    "{} {model}... {}s",
                                    ctx.t("Thinking with"),
                                    started.elapsed().as_secs()
                                ))
                                .color(pal.muted),
                            );
                        });
                    }
                });
        });
        ui.add_space(8.0);

        let input_id = ui.make_persistent_id("ai_prompt_input");
        let had_focus = ui.memory(|m| m.has_focus(input_id));
        let enter = had_focus && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        ui.horizontal(|ui| {
            let hint = ctx.t("Ask a question (Enter sends, Shift+Enter for a new line)");
            let resp = ui.add(
                egui::TextEdit::multiline(&mut self.prompt)
                    .id(input_id)
                    .desired_rows(2)
                    .desired_width(ui.available_width() - 100.0)
                    .hint_text(hint),
            );
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::MultilineTextInput, true, "Question")
            });
            let can_send = !self.is_busy() && !self.prompt.trim().is_empty();
            let send = ui.add_enabled(
                can_send,
                egui::Button::new(RichText::new(ctx.t("Send")).strong().color(pal.on_accent))
                    .fill(pal.accent),
            );
            if (send.clicked() || enter) && can_send {
                ask = Some(self.prompt.clone());
            }
        });
        if let Some(q) = ask {
            if self.send(&q, ctx) {
                self.prompt.clear();
                ctx.status(format!("Asking {}...", self.settings.model));
            }
        }
    }

    fn provider_page(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        let dirty = self.settings != self.saved;
        widgets::panel(
            ui,
            &pal,
            ctx.t("Provider"),
            Some(
                ctx.t(
                    "Any OpenAI-compatible endpoint. Local providers keep everything on this PC.",
                ),
            ),
            |ui| {
                egui::Grid::new("ai_provider_grid")
                    .num_columns(2)
                    .spacing([14.0, 10.0])
                    .show(ui, |ui| {
                        let l = ui.label(ctx.t("Preset"));
                        let mut preset = self.settings.preset;
                        egui::ComboBox::from_id_salt("ai_preset")
                            .selected_text(preset.label())
                            .width(260.0)
                            .show_ui(ui, |ui| {
                                for p in Preset::ALL {
                                    ui.selectable_value(&mut preset, p, p.label());
                                }
                            })
                            .response
                            .labelled_by(l.id);
                        if preset != self.settings.preset {
                            self.settings.apply_preset(preset);
                            self.models.clear();
                            self.models_note = None;
                        }
                        ui.end_row();

                        let l = ui.label(ctx.t("Endpoint"));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.settings.endpoint)
                                .desired_width(360.0)
                                .hint_text("https://host/v1"),
                        )
                        .labelled_by(l.id);
                        ui.end_row();

                        let l = ui.label(ctx.t("API key variable"));
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings.key_env)
                                    .desired_width(220.0)
                                    .hint_text(ctx.t("e.g. DEEPSEEK_API_KEY")),
                            )
                            .labelled_by(l.id);
                            match self.settings.key_status(&env) {
                                KeyStatus::NotNeeded => {
                                    widgets::badge(ui, &pal, ctx.t("No key needed"), pal.good)
                                }
                                KeyStatus::Present(v) => widgets::badge(
                                    ui,
                                    &pal,
                                    &format!("{v} {}", ctx.t("is set")),
                                    pal.good,
                                ),
                                KeyStatus::Missing(v) => widgets::badge(
                                    ui,
                                    &pal,
                                    &format!("{v} {}", ctx.t("is not set")),
                                    pal.bad,
                                ),
                            };
                        });
                        ui.end_row();
                    });
                ui.add_space(4.0);
                ui.label(RichText::new(ctx.t("Keys are never stored by SMBCraft: name the environment variable that holds the key, set it in Windows (System > Environment Variables), then restart the app.")).size(12.0).color(pal.muted));
                ui.add_space(4.0);
                if self.settings.is_local() {
                    widgets::badge(
                        ui,
                        &pal,
                        ctx.t("Local: questions and business data stay on this PC"),
                        pal.good,
                    );
                } else {
                    widgets::badge(
                        ui,
                        &pal,
                        &format!(
                            "{} {}",
                            ctx.t("Cloud: questions and business data are sent to"),
                            host_of(&self.settings.endpoint)
                        ),
                        pal.warn,
                    );
                }
            },
        );
        ui.add_space(10.0);

        widgets::panel(ui, &pal, ctx.t("Model"), None, |ui| {
            ui.horizontal_wrapped(|ui| {
                let l = ui.label(ctx.t("Model"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.settings.model)
                        .desired_width(300.0)
                        .hint_text(ctx.t("e.g. gemma4:12b")),
                )
                .labelled_by(l.id);
                let busy = self.models_rx.is_some();
                if ui
                    .add_enabled(!busy, egui::Button::new(ctx.t("Load models")))
                    .on_hover_text(
                        ctx.t(
                            "Asks the endpoint which models it offers. No business data is sent.",
                        ),
                    )
                    .clicked()
                {
                    self.load_models();
                }
                if busy {
                    ui.add(egui::Spinner::new());
                }
            });
            match &self.models_note {
                Some(Ok(m)) => {
                    widgets::badge(ui, &pal, m, pal.good);
                }
                Some(Err(e)) => {
                    widgets::badge(ui, &pal, e, pal.bad);
                }
                None => {}
            }
            if !self.models.is_empty() {
                ui.add_space(6.0);
                let current = self.settings.model.clone();
                egui::ScrollArea::vertical()
                    .id_salt("ai_models_list")
                    .max_height(220.0)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for m in &self.models {
                                let cloud = m.ends_with(":cloud") || m.ends_with("-cloud");
                                let label = if cloud {
                                    format!("{m} (cloud)")
                                } else {
                                    m.clone()
                                };
                                if ui.selectable_label(*m == current, label).clicked() {
                                    self.settings.model = m.clone();
                                }
                            }
                        });
                    });
            }
        });
        ui.add_space(10.0);

        widgets::panel(ui, &pal, ctx.t("Behaviour"), None, |ui| {
            ui.add(
                egui::Slider::new(&mut self.settings.temperature, 0.0..=1.5)
                    .text(ctx.t("Temperature (lower is more factual)")),
            );
            ui.add(
                egui::Slider::new(&mut self.settings.max_tokens, 256..=16_384)
                    .logarithmic(true)
                    .text(ctx.t("Max answer tokens")),
            );
            ui.add(
                egui::Slider::new(&mut self.settings.history_turns, 0..=30)
                    .text(ctx.t("Earlier turns sent with a question")),
            );
            ui.checkbox(
                &mut self.settings.ground,
                ctx.t("Include business data with questions (role-filtered)"),
            );
        });
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    dirty,
                    egui::Button::new(RichText::new(ctx.t("Save")).strong().color(pal.on_accent))
                        .fill(pal.accent),
                )
                .clicked()
            {
                self.save();
            }
            if ui
                .add_enabled(dirty, egui::Button::new(ctx.t("Revert")))
                .clicked()
            {
                self.settings = self.saved.clone();
            }
            if dirty {
                widgets::badge(
                    ui,
                    &pal,
                    ctx.t("Unsaved changes (already used for new questions)"),
                    pal.warn,
                );
            }
            match &self.save_note {
                Some(Ok(m)) if !dirty => {
                    widgets::badge(ui, &pal, m, pal.good);
                }
                Some(Err(e)) => {
                    widgets::badge(ui, &pal, e, pal.bad);
                }
                _ => {}
            }
        });
    }

    fn help(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        let role = ctx.engine.role();
        let tabs = [
            "Get Started",
            "Modules",
            "AI Assistant",
            "Layouts & Skins",
            "CLI",
            "MCP Server",
            "Workflows",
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
                ui.strong(ctx.t("What is SMBCraft?"));
                ui.label(ctx.t("SMBCraft is a pure-Rust, local-first small business and freelancer backoffice suite."));
                ui.label(ctx.t("It embeds all 15 standalone back-office craft applications in-process (rusqlite 0.43), sharing live SQLite databases with each standalone exe."));
                ui.add_space(6.0);
                ui.strong(ctx.t("Quick start"));
                ui.label(ctx.t("- Open File > Seed All Craft DBs (Demo Company) to populate SMBCraft and the embedded SuiteApp DBs in one click."));
                ui.label(ctx.t("- Sidebar crafts are grouped into 5 domains (Executive, Finance & Billing, Sales & Operations, People & Knowledge, Automation & AI) with live warning badges."));
                ui.label(ctx.t("- Press Ctrl+K to run commands OR search live records across WikiCraft, GainCraft, BillCraft, TaskCraft, DeskCraft, and StockCraft."));
                ui.label(ctx.t("- Click any KPI chip in the Live Craft Fleet Pulse on Overview to jump straight to that craft."));
                ui.label(
                    ctx.t(
                        "- See docs/SUBAPPS.md for screenshots and full guides to every sub-app.",
                    ),
                );
            }
            1 => {
                ui.strong(ctx.t("15 Embedded Back-Office Crafts + Workflows & AI"));
                ui.label(ctx.t("EXECUTIVE:"));
                ui.label(ctx.t("  - HelmCraft (CEO): Executive Overview + Live Craft Fleet Pulse, Treasury, Risk Radar, Briefing & full 10-view HelmCraft Studio."));
                ui.label(ctx.t("FINANCE & BILLING:"));
                ui.label(ctx.t("  - BillCraft: Invoices, recurring subscriptions, ebInterface/XRechnung/Peppol, SEPA, live overdue badge."));
                ui.label(ctx.t("  - BuchCraft: Double-entry EKR bookkeeping, Austrian U30 VAT prefill, bank CSV inbox, storno, drafts."));
                ui.label(ctx.t("  - SpendCraft: Claims Inbox, Fahrtenbuch mileage, Austrian EStG per diem, UK/US mileage, SEPA pain.001 XML."));
                ui.label(ctx.t("  - MoneyCraft: 11-workspace terminal (Personal Wealth, Sovereign Portfolio Ledger with KESt, Market Terminal, Backtester)."));
                ui.label(ctx.t("SALES & OPERATIONS:"));
                ui.label(ctx.t("  - GainCraft + ContractCraft: Customer 360 CRM, health/ARR, CTA board + Contract pipeline, risk scan, redline, Ed25519 seals."));
                ui.label(ctx.t("  - AssetCraft + StockCraft: Hardware/licenses/AfA depreciation/QR labels + Warehouse stock, lots/MHD, pick lists, Inventur."));
                ui.label(ctx.t("  - TaskCraft: Kanban board, issues table, milestones, Git sync, audit log. DeskCraft: Support tickets, SLA radar, macros."));
                ui.label(ctx.t("PEOPLE & KNOWLEDGE:"));
                ui.label(ctx.t("  - TeamCraft: Time Clock, AZG timesheet, absence calendar, Leave Kanban, balances, KV wage check + RBAC Onboarding/Card."));
                ui.label(ctx.t("  - HireCraft: Job requisitions, candidate pipeline, scorecards, offers. TimeCraft: Contract week grid & billing."));
                ui.label(ctx.t("  - WikiCraft: Seeded Company Handbook & SOPs, Markdown editor, FTS5 search, ADR Matrix, Graph. FormCraft: Forms & NPS."));
                ui.label(ctx.t("AUTOMATION & AI:"));
                ui.label(ctx.t("  - FlowCraft: Approval-gated workflows (9 templates). Assistant: Live-grounded AI chat & Help."));
            }
            2 => {
                ui.strong(ctx.t("Providers"));
                ui.label(ctx.t("Ollama and LM Studio run on this PC. DeepSeek, OpenAI, OpenRouter and Anthropic are cloud services; any other OpenAI-compatible endpoint works as Custom."));
                ui.label(ctx.t("Ollama models named ...:cloud are run by Ollama's servers, so they count as cloud."));
                ui.add_space(6.0);
                ui.strong(ctx.t("Keys"));
                ui.label(ctx.t("SMBCraft never stores API keys. Name the environment variable that holds the key (for example DEEPSEEK_API_KEY) and restart the app after setting it."));
                ui.add_space(6.0);
                ui.strong(ctx.t("Live cross-DB grounding"));
                ui.label(ctx.t("With 'Include business data' on, each question carries both SMBCraft's role-filtered summary AND live read-only KPIs from all online embedded craft DBs (BillCraft receivables/overdue, GainCraft ARR, SpendCraft claims, TaskCraft issues, DeskCraft tickets, StockCraft low SKUs, TeamCraft leave/AZG, HireCraft reqs)."));
                ui.label(ctx.t("Settings are saved next to the database as <name>.ai.json and shared with the CLI."));
            }
            3 => {
                ui.strong(ctx.t("Layouts (View > Layout, Ctrl+Shift+L)"));
                ui.label(
                    ctx.t("- Sidebar: 5-domain accordion craft tree with live badges on the left."),
                );
                ui.label(ctx.t("- Tabs: crafts across the top, pages as a second row."));
                ui.label(ctx.t("- Rail: compact icon rail, pages as tabs above the content."));
                ui.label(
                    ctx.t(
                        "- Split: two pages side by side; pick the right-hand page from its menu.",
                    ),
                );
                ui.add_space(6.0);
                ui.strong(ctx.t("Skins (Top-bar Skin picker, Sun/Moon toggle, Ctrl+Shift+T)"));
                ui.label(ctx.t("10 WCAG-verified skins modeled on DJCraft's Pro Skin Engine:"));
                ui.label(ctx.t("- Midnight, Daylight, Fjord, Sakura, Ember, Carbon Studio (DropShadow + Carbon Weave),"));
                ui.label(ctx.t("- Star Trek LCARS (LcarsBracket + Starfield Grid), Baroque Velvet & Gold (Ornate Double Frame + Damask),"));
                ui.label(ctx.t(
                    "- Synthwave Outrun (Neon Outer Glow + Horizon), and High Contrast (WCAG AAA).",
                ));
                ui.label(
                    ctx.t("Skin, layout, language and zoom are remembered next to the database."),
                );
            }
            4 => {
                ui.strong(ctx.t("CLI read & export (smbcraft-mcp)"));
                for l in [
                    ".\\start.ps1 -Smoke",
                    ".\\start.ps1 -Cli status | summary | cockpit | snapshots | insights",
                    ".\\start.ps1 -Cli clients | invoices | expenses | contracts | tasks",
                    ".\\start.ps1 -Cli accounts | assets | members | wiki | products",
                    ".\\start.ps1 -Cli search wien",
                    ".\\start.ps1 -Cli export-csv invoices",
                ] {
                    ui.monospace(l);
                }
                ui.add_space(6.0);
                ui.strong(ctx.t("AI from the command line"));
                for l in [
                    ".\\start.ps1 -Cli ai-settings --preset ollama --model gemma4:12b",
                    ".\\start.ps1 -Cli ai-models",
                    ".\\start.ps1 -Cli ask \"Which invoices are unpaid?\"",
                    ".\\start.ps1 -Cli context",
                ] {
                    ui.monospace(l);
                }
                ui.add_space(6.0);
                ui.strong(ctx.t("Tool reference and MCP server"));
                ui.monospace(".\\start.ps1 -Cli tools");
                ui.monospace(".\\start.ps1 -Mcp");
                ui.label(ctx.t(
                    "The MCP Server tab documents every tool, its arguments, roles and an example.",
                ));
            }
            5 => self.mcp_help(ui, &pal, role, ctx.locale),
            6 => {
                ui.strong(ctx.t("What a workflow is"));
                ui.label(ctx.t("A stored automation under FlowCraft > Workflows: a trigger, a role it runs as, and steps. It uses the same tools as the MCP server, so it sees only what its role may see."));
                ui.add_space(6.0);
                ui.strong(ctx.t("Triggers"));
                ui.label(ctx.t("- Manual: only when someone presses Run."));
                ui.label(ctx.t("- Schedule: due every N days after the last real run."));
                ui.label(ctx.t("- Condition: due when a number crosses a line (runway, cash, outstanding, overdue invoices, low stock, top client share), at most once a day."));
                ui.label(ctx.t(
                    "- Event: started by another craft's event, e.g. order.paid from ShopCraft.",
                ));
                ui.label(ctx.t("Nothing runs in the background: due workflows start with Run due now, smbcraft-mcp flows due, or a scheduled task that calls it."));
                ui.add_space(6.0);
                ui.strong(ctx.t("Steps"));
                ui.label(ctx.t("- Query: load records into a list (overdue invoices, drafts, low stock, renewals, open tasks, wiki lines, onboarding)."));
                ui.label(
                    ctx.t("- Condition: stop unless a value holds, e.g. {{overdue.count}} > 0."),
                );
                ui.label(ctx.t("- AI: ask the configured model, once or per item; the answer is stored under a name."));
                ui.label(ctx.t("- Compose: fill a text template, or join one line per item."));
                ui.label(ctx.t("- Approval: wait for a person. Every step that changes data must come after one."));
                ui.label(ctx.t("- Tool: call any SMBCraft tool, once or per item."));
                ui.label(ctx.t("Values in {{...}}: today, company, context (the role's business summary), metrics.runway_months and the other metrics, a list's count, and item.field inside a per-item step."));
                ui.add_space(6.0);
                ui.strong(ctx.t("Approval and roles"));
                ui.label(ctx.t("A run stops at each approval step and writes nothing until someone approves it under FlowCraft > Runs (or smbcraft-mcp flows approve). Agents over MCP can start, answer and reject runs, but never approve."));
                ui.label(ctx.t("Only a role that can do everything the workflow's role can do may save, run or approve it."));
                ui.add_space(6.0);
                ui.strong(ctx.t("Command line"));
                for l in [
                    ".\\start.ps1 -Cli flows list | templates | runs",
                    ".\\start.ps1 -Cli flows add payment_reminders",
                    ".\\start.ps1 -Cli flows run wf_reminders [--dry-run] [--no-ai]",
                    ".\\start.ps1 -Cli flows approve run_1a2b3c4d",
                    ".\\start.ps1 -Cli flows due",
                ] {
                    ui.monospace(l);
                }
            }
            7 => {
                ui.strong(ctx.t("Keyboard shortcuts"));
                for l in [
                    "Ctrl + K: command palette (Enter runs the first match)",
                    "F1: help",
                    "Alt + Down / Alt + Up: next / previous page",
                    "Ctrl + Shift + L: next layout",
                    "Ctrl + Shift + T: next skin",
                    "Enter in the chat box: send (Shift + Enter: new line)",
                    "Ctrl + mouse wheel, Ctrl + Plus / Minus / 0: zoom",
                    "Tab / Shift + Tab: move focus between controls",
                ] {
                    ui.label(l);
                }
            }
            _ => {
                ui.strong(ctx.t("Architecture & persistence"));
                ui.label(ctx.t("- L1 smbcraft-core: domain model, insights, assistant context, SQLite store, Command::dispatch."));
                ui.label(ctx.t("- smbcraft-ai: provider settings and grounded prompts over craft-ai (storytold/craft-libs)."));
                ui.label(ctx.t("- L2 smbcraft-mcp: clap CLI and MCP stdio server."));
                ui.label(ctx.t("- L3 smbcraft-app: eframe/egui 0.37 shell; each craft is a SubApp module with its own state."));
                ui.label(
                    ctx.t("- Charts are drawn with the egui painter; no plotting dependency."),
                );
            }
        });
    }

    fn mcp_help(&mut self, ui: &mut Ui, pal: &Palette, role: Role, locale: AppLocale) {
        use smbcraft_core::tools::{role_arg, roles_text, Group, TOOLS};
        ui.strong(locale.t("What it is"));
        ui.label(format!(
            "smbcraft-mcp runs a Model Context Protocol server over stdio (protocol 2026-07-28) with {} tools. It uses the same command bus and database as this app, so an agent sees the same records and obeys the same role rules, and its changes appear here.",
            TOOLS.len()
        ));
        ui.add_space(6.0);
        ui.strong(locale.t("Connect Claude Desktop or another client"));
        ui.label(locale.t("Install the .mcpb bundle, or add this entry to claude_desktop_config.json (the path points next to this app):"));
        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("smbcraft-mcp.exe")))
            .map(|p| p.display().to_string().replace('\\', "\\\\"))
            .unwrap_or_else(|| "smbcraft-mcp.exe".into());
        let snippet = format!(
            "{{\n  \"mcpServers\": {{\n    \"smbcraft\": {{\n      \"command\": \"{exe}\",\n      \"args\": [\"--role\", \"{}\", \"mcp\"]\n    }}\n  }}\n}}",
            role_arg(role)
        );
        ui.monospace(&snippet);
        if ui.button(locale.t("Copy config")).clicked() {
            ui.ctx().copy_text(snippet.clone());
        }
        ui.label(locale.t("Any other client: smbcraft-mcp [--db PATH] [--role ROLE] mcp. From the repo: .\\start.ps1 -Mcp."));
        ui.add_space(6.0);
        ui.strong(locale.t("Database, roles, money"));
        ui.label(locale.t("- Without --db the server opens %LOCALAPPDATA%\\smbcraft\\smbcraft.db, the database this app uses."));
        ui.label(locale.t("- --role or SMBCRAFT_ROLE: ceo, finance, ops, stockroom, viewer, bookkeeper, hr or tax_adviser. Calls outside the role return isError. Give an agent the narrowest role that does the job."));
        ui.label(locale.t("- Amounts are integer euro cents: 150000 is EUR 1,500.00. Ids come from the list tools."));
        ui.label(format!(
            "- Badges below are for your current role ({}).",
            role_arg(role)
        ));
        ui.add_space(6.0);
        ui.strong(locale.t("Typical sequences"));
        ui.label(locale.t("- Bill a client: smb_list_clients, smb_add_invoice, smb_send_invoice, later smb_mark_invoice_paid."));
        ui.label(
            locale
                .t("- Month-end: smb_insights and smb_executive_cockpit, then smb_save_snapshot."),
        );
        ui.label(
            locale.t(
                "- Ground a model: smb_assistant_context returns what the in-app assistant sends.",
            ),
        );
        ui.add_space(8.0);
        let filtering = !self.mcp_filter.trim().is_empty();
        ui.horizontal(|ui| {
            let l = ui.label(locale.t("Filter tools"));
            ui.add(
                egui::TextEdit::singleline(&mut self.mcp_filter)
                    .hint_text(locale.t("name, argument or text"))
                    .desired_width(260.0),
            )
            .labelled_by(l.id);
        });
        let mut shown = 0;
        for g in Group::ALL {
            let tools: Vec<_> = TOOLS
                .iter()
                .filter(|t| t.group == g)
                .filter(|t| {
                    let args = t.args.iter().map(|a| a.name).collect::<Vec<_>>().join(" ");
                    widgets::matches(&self.mcp_filter, &[t.name, t.description, &args])
                })
                .collect();
            if tools.is_empty() {
                continue;
            }
            shown += tools.len();
            let mut header =
                egui::CollapsingHeader::new(format!("{} ({})", g.label(), tools.len()))
                    .id_salt(g.label())
                    .default_open(true);
            if filtering {
                header = header.open(Some(true));
            }
            header.show(ui, |ui| {
                for t in tools {
                    ui.horizontal_wrapped(|ui| {
                        ui.monospace(RichText::new(t.name).strong());
                        if t.writes {
                            widgets::badge(ui, pal, "writes", pal.warn);
                        } else {
                            widgets::badge(ui, pal, "read", pal.info);
                        }
                        if t.permission.is_none_or(|p| role.has(p)) {
                            widgets::badge(ui, pal, "your role", pal.good);
                        } else {
                            widgets::badge(ui, pal, "not for your role", pal.bad);
                        }
                    });
                    ui.label(t.description);
                    for a in t.args {
                        let mut line = format!(
                            "  {} ({}{}): {}",
                            a.name,
                            a.kind.json_type(),
                            if a.required { ", required" } else { "" },
                            a.help
                        );
                        if !a.choices.is_empty() {
                            line.push_str(&format!(" One of: {}.", a.choices.join(", ")));
                        }
                        if let Some((lo, hi)) = a.range {
                            line.push_str(&format!(" Range {lo} to {hi}."));
                        }
                        ui.label(line);
                    }
                    if t.args.is_empty() {
                        ui.label(locale.t("  No arguments."));
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.small(format!("Roles: {}. Example:", roles_text(t)));
                        ui.monospace(t.example);
                        if ui
                            .small_button(locale.t("Copy"))
                            .on_hover_text(locale.t("Copy a tools/call request with this example"))
                            .clicked()
                        {
                            ui.ctx().copy_text(format!(
                                "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{{\"name\":\"{}\",\"arguments\":{}}}}}",
                                t.name, t.example
                            ));
                        }
                    });
                    ui.separator();
                }
            });
        }
        if shown == 0 {
            widgets::empty_state(ui, pal, "No tool matches the filter.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_are_shown_but_not_sent_back_to_the_model() {
        let a = AssistantCraft {
            log: vec![
                ChatEntry {
                    kind: EntryKind::User,
                    text: "q1".into(),
                },
                ChatEntry {
                    kind: EntryKind::Error,
                    text: "timeout".into(),
                },
                ChatEntry {
                    kind: EntryKind::User,
                    text: "q2".into(),
                },
                ChatEntry {
                    kind: EntryKind::Assistant,
                    text: "a2".into(),
                },
            ],
            ..Default::default()
        };
        let turns = a.turns();
        assert_eq!(turns.len(), 3);
        assert!(turns.iter().all(|t| t.text != "timeout"));
    }

    #[test]
    fn a_second_question_waits_for_the_first() {
        let ctx = SmbContext::new(smbcraft_core::SmbEngine::new_with_demo());
        let mut a = AssistantCraft::default();
        // Unreachable endpoint: the worker fails, but only after send() returns.
        a.settings.endpoint = "http://127.0.0.1:9/v1".into();
        a.settings.model = "m".into();
        assert!(a.send("first", &ctx));
        assert!(!a.send("second", &ctx));
        assert!(!a.send("   ", &ctx));
        assert_eq!(a.log.len(), 1);
        assert!(a.is_busy());
    }

    #[test]
    fn cloud_host_is_named_for_the_privacy_note() {
        assert_eq!(host_of("https://api.deepseek.com/v1"), "api.deepseek.com");
        assert_eq!(host_of("http://localhost:11434/v1"), "localhost:11434");
    }
}
