//! The SMBCraft shell: menus, the four navigation layouts, command palette,
//! keyboard shortcuts, status bar and preference persistence. Page content is
//! drawn by the crafts in `subapps`.

mod backup;
mod palette;

use crate::context::{AppLocale, Page, SmbContext};
use crate::prefs::{self, Layout, UiPrefs};
use crate::subapps::{Crafts, SubPage};
use crate::ui::theme::{self, Skin};
use crate::ui::widgets;
use craft_biz_ui::a11y::AutomationId as _;
use eframe::egui::{
    self, vec2, CornerRadius, Key, KeyboardShortcut, Margin, Modifiers, RichText, Stroke,
};
use smbcraft_core::auth::{Permission, Role};
use smbcraft_core::model::InvoiceStatus;
use smbcraft_core::{Command, SmbEngine};
use std::path::PathBuf;

/// An action that replaces data, waiting for the user's yes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Confirm {
    ResetDemo,
    SeedAll,
}

/// Automation id of a page entry, e.g. `nav.invoices.0`: the same in every language and layout.
fn nav_id(page: Page, sub: usize) -> String {
    format!("nav.{page:?}.{sub}").to_lowercase()
}

/// Automation id of a craft in the sidebar, tabs or rail, e.g. `craft.billcraft`.
fn craft_nav_id(id: &str) -> String {
    format!("craft.{id}")
}

/// Sidebar data for one craft, collected before drawing so the shell can
/// navigate while iterating.
struct CraftEntry {
    id: &'static str,
    domain: &'static str,
    title: &'static str,
    monogram: &'static str,
    accent: egui::Color32,
    pages: Vec<SubPage>,
    badge: usize,
}

fn craft_domain(id: &str, loc: AppLocale) -> &'static str {
    match id {
        "helmcraft" | "setupcraft" => loc.t("EXECUTIVE"),
        "billcraft" | "buchcraft" | "spendcraft" | "moneycraft" => loc.t("FINANCE & BILLING"),
        "dealcraft" | "gaincraft" | "assetcraft" | "shopcraft" | "taskcraft" | "deskcraft" => {
            loc.t("SALES & OPERATIONS")
        }
        "teamcraft" | "hirecraft" | "timecraft" | "wikicraft" | "formcraft" => {
            loc.t("PEOPLE & KNOWLEDGE")
        }
        _ => loc.t("AUTOMATION & AI"),
    }
}

pub struct SmbCraftApp {
    pub ctx: SmbContext,
    pub crafts: Crafts,
    pub page: Page,
    pub subpage: usize,
    pub layout: Layout,
    pub split: (Page, usize),
    pub show_about: bool,
    pub show_licenses: bool,
    pub show_shortcuts: bool,
    pub show_command_palette: bool,
    pub palette_filter: String,
    role_locked: bool,
    confirm: Option<Confirm>,
    /// The first-run choice was answered or closed in this session.
    welcome_done: bool,
    zoom: f32,
    /// The saved zoom is applied once the window has a size. Set earlier, egui scales its
    /// 10000 point placeholder and the first frame is laid out far too big (BUG-149).
    zoom_pending: bool,
    prefs_path: Option<PathBuf>,
    saved_prefs: Option<UiPrefs>,
    applied_skin: Option<Skin>,
    palette: palette::PaletteState,
    reveal_active: bool,
}

impl SmbCraftApp {
    pub fn new_with_db(
        cc: &eframe::CreationContext<'_>,
        db_path: PathBuf,
        role: Role,
        role_locked: bool,
    ) -> Self {
        let (mut engine, status, open_error) = match SmbEngine::open(&db_path) {
            // Workflows read and write the embedded crafts' data next to it.
            Ok(mut eng) => {
                eng.set_craft_links(Some(smbcraft_core::CraftLinks::for_smb_db(&db_path)));
                (
                    eng,
                    format!("Ready ({}) - DB: {}", role.label(), db_path.display()),
                    None,
                )
            }
            // The file stays as it is: the window shows the demo company and
            // saves nowhere, so the demo can never replace the user's data.
            Err(err) => {
                let message = format!(
                    "{} could not be opened ({err}). This is the demo company; nothing you do here is saved, and your file was not changed.",
                    db_path.display()
                );
                (SmbEngine::new_with_demo(), message.clone(), Some(message))
            }
        };
        engine.set_role(role);
        let mut app = Self::with_engine(engine);
        app.ctx.status_message = status;
        app.ctx.status_error = open_error.is_some();
        app.ctx.db_path = open_error.is_none().then(|| db_path.clone());
        app.ctx.save_error = open_error;
        app.role_locked = role_locked;
        let path = prefs::path_for(&db_path);
        let p = prefs::load(&path);
        app.apply_prefs(&p);
        app.saved_prefs = Some(p);
        app.prefs_path = Some(path);
        app.crafts
            .assistant
            .attach_settings(smbcraft_ai::settings_path(&db_path));
        app.crafts
            .flows
            .attach_settings(smbcraft_ai::settings_path(&db_path));
        app.ensure_allowed_page();
        app.zoom_pending = true;
        theme::apply(&cc.egui_ctx, &app.ctx.pal);
        app.applied_skin = Some(app.ctx.skin);
        app
    }

    pub fn apply_cli_overrides(
        &mut self,
        ctx: &eframe::egui::Context,
        skin: Option<crate::ui::theme::Skin>,
        page: Option<Page>,
    ) {
        if let Some(s) = skin {
            self.ctx.set_skin(s);
            theme::apply(ctx, &self.ctx.pal);
            self.applied_skin = Some(s);
        }
        if let Some(p) = page {
            self.page = p;
            self.subpage = 0;
            self.ensure_allowed_page();
        }
    }

    pub fn new_headless() -> Self {
        Self::with_engine(SmbEngine::new_with_demo())
    }

    fn with_engine(engine: SmbEngine) -> Self {
        Self {
            ctx: SmbContext::new(engine),
            crafts: Crafts::default(),
            page: Page::Dashboard,
            subpage: 0,
            layout: Layout::default(),
            split: UiPrefs::default().split,
            show_about: false,
            show_licenses: false,
            show_shortcuts: false,
            show_command_palette: false,
            palette_filter: String::new(),
            role_locked: false,
            confirm: None,
            welcome_done: false,
            zoom: 1.0,
            zoom_pending: false,
            prefs_path: None,
            saved_prefs: None,
            applied_skin: None,
            palette: palette::PaletteState::default(),
            reveal_active: true,
        }
    }

    fn apply_prefs(&mut self, p: &UiPrefs) {
        self.ctx.set_skin(p.skin);
        self.ctx.locale = p.locale;
        self.layout = p.layout;
        self.zoom = p.zoom;
        self.split = p.split;
    }

    fn current_prefs(&self) -> UiPrefs {
        UiPrefs {
            skin: self.ctx.skin,
            layout: self.layout,
            locale: self.ctx.locale,
            zoom: self.zoom,
            split: self.split,
        }
    }

    fn persist_prefs(&mut self) {
        let Some(path) = self.prefs_path.clone() else {
            return;
        };
        let cur = self.current_prefs();
        if self.saved_prefs.as_ref() == Some(&cur) {
            return;
        }
        if let Err(e) = prefs::save(&path, &cur) {
            self.ctx
                .status(format!("Could not save view settings: {e}"));
        }
        self.saved_prefs = Some(cur);
    }

    /// Navigate to a page and a section inside it.
    pub fn goto(&mut self, page: Page, sub: usize) {
        if matches!(page, Page::Dashboard | Page::Cockpit) {
            // Show what was just changed in an embedded craft.
            self.ctx.expire_live_metrics();
        }
        let valid = self
            .crafts
            .flat()
            .iter()
            .any(|s| s.page == page && s.sub == sub);
        self.page = page;
        self.subpage = if valid { sub } else { 0 };
        self.reveal_active = true;
    }

    pub fn can_view_page(&self, page: Page) -> bool {
        self.ctx.can_view(page)
    }

    pub fn ensure_allowed_page(&mut self) {
        if !self.ctx.can_view(self.split.0) {
            self.split = (Page::Help, 0);
        }
        if self.can_view_page(self.page) {
            return;
        }
        for p in [
            Page::Dashboard,
            Page::Catalog,
            Page::Tasks,
            Page::Assets,
            Page::Wiki,
            Page::Help,
        ] {
            if self.ctx.can_view(p) {
                self.goto(p, 0);
                return;
            }
        }
        self.goto(Page::Help, 0);
    }

    pub fn set_skin(&mut self, skin: Skin) {
        self.ctx.set_skin(skin);
        self.ctx.status(format!("Skin: {}", skin.label()));
    }

    pub fn set_layout(&mut self, layout: Layout) {
        self.layout = layout;
        self.ctx.status(format!("Layout: {}", layout.label()));
    }

    /// Subpages the current role may open, in sidebar order.
    pub fn visible_subpages(&self) -> Vec<SubPage> {
        self.crafts
            .flat()
            .into_iter()
            .filter(|s| self.ctx.can_view(s.page))
            .collect()
    }

    /// Move to the next (`+1`) or previous (`-1`) visible subpage, wrapping.
    pub fn step_page(&mut self, delta: isize) {
        let list = self.visible_subpages();
        if list.is_empty() {
            return;
        }
        let cur = list
            .iter()
            .position(|s| s.page == self.page && s.sub == self.subpage)
            .unwrap_or(0) as isize;
        let n = list.len() as isize;
        let next = list[((cur + delta).rem_euclid(n)) as usize];
        self.goto(next.page, next.sub);
    }

    fn entries(&self) -> Vec<CraftEntry> {
        self.crafts
            .list()
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let pages: Vec<SubPage> = c
                    .subpages()
                    .iter()
                    .copied()
                    .filter(|s| self.ctx.can_view(s.page))
                    .collect();
                (!pages.is_empty()).then(|| CraftEntry {
                    id: c.id(),
                    domain: craft_domain(c.id(), self.ctx.locale),
                    title: c.title(self.ctx.locale),
                    monogram: c.monogram(),
                    accent: self.ctx.pal.series(i),
                    pages,
                    badge: c.badge(&self.ctx),
                })
            })
            .collect()
    }

    fn is_active(&self, s: &SubPage) -> bool {
        s.page == self.page && s.sub == self.subpage
    }

    fn handle_input(&mut self, ectx: &egui::Context) {
        let wheel = ectx.input(|i| {
            if i.modifiers.ctrl {
                i.smooth_scroll_delta.y
            } else {
                0.0
            }
        });
        if self.zoom_pending {
            self.zoom_pending = false;
            ectx.set_zoom_factor(self.zoom);
        } else if wheel.abs() > 0.1 {
            let factor = if wheel > 0.0 { 1.08 } else { 0.92 };
            self.zoom = (self.zoom * factor).clamp(prefs::ZOOM_MIN, prefs::ZOOM_MAX);
            ectx.set_zoom_factor(self.zoom);
        } else {
            // Keep in step with eframe's own Ctrl+Plus/Minus/0 handling.
            self.zoom = ectx.zoom_factor().clamp(prefs::ZOOM_MIN, prefs::ZOOM_MAX);
        }
        let shortcut = |m: Modifiers, k: Key| {
            ectx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)))
        };
        if shortcut(Modifiers::COMMAND, Key::K) {
            if self.show_command_palette {
                self.show_command_palette = false;
            } else {
                self.open_palette();
            }
        }
        // A text field undoes its own typing with the same keys.
        if !ectx.text_edit_focused() {
            if shortcut(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                || shortcut(Modifiers::COMMAND, Key::Y)
            {
                self.redo();
            } else if shortcut(Modifiers::COMMAND, Key::Z) {
                self.undo();
            }
        }
        if shortcut(Modifiers::NONE, Key::F1) {
            self.goto(Page::Help, 0);
        }
        if shortcut(Modifiers::ALT, Key::ArrowDown) {
            self.step_page(1);
        }
        if shortcut(Modifiers::ALT, Key::ArrowUp) {
            self.step_page(-1);
        }
        if shortcut(Modifiers::COMMAND | Modifiers::SHIFT, Key::L) {
            self.set_layout(self.layout.next());
        }
        if shortcut(Modifiers::COMMAND | Modifiers::SHIFT, Key::T) {
            self.set_skin(self.ctx.skin.next());
        }
    }

    /// Draw one whole frame. `eframe::App::ui` calls this; tests call it directly.
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let ectx = ui.ctx().clone();
        self.tick_backup(&ectx);
        if self.crafts.setup.backup.restoring() {
            self.show_restoring(ui);
            return;
        }
        self.handle_input(&ectx);
        if let Some(msg) = self.crafts.assistant.poll(&ectx) {
            self.ctx.status(msg);
        }
        self.crafts.flows.poll(&mut self.ctx);
        if self.applied_skin != Some(self.ctx.skin) {
            theme::apply(&ectx, &self.ctx.pal);
            self.applied_skin = Some(self.ctx.skin);
        }
        let pal = self.ctx.pal;
        theme::paint_backdrop(&ectx, &pal);
        let bar = egui::Frame::new()
            .fill(pal.panel)
            .inner_margin(Margin::symmetric(10, 6));

        egui::Panel::top("top_menu").frame(bar).show(ui, |ui| {
            self.render_menu_bar(&ectx, ui);
        });
        egui::Panel::bottom("status_bar").frame(bar).show(ui, |ui| {
            self.render_status(ui);
        });
        match self.layout {
            Layout::Sidebar | Layout::Split => {
                egui::Panel::left("left_sidebar")
                    .resizable(true)
                    .default_size(240.0)
                    .frame(
                        egui::Frame::new()
                            .fill(pal.panel)
                            .inner_margin(Margin::same(12)),
                    )
                    .show(ui, |ui| self.render_sidebar(ui));
            }
            Layout::Tabs => {
                egui::Panel::top("craft_tabs")
                    .frame(
                        egui::Frame::new()
                            .fill(pal.panel)
                            .inner_margin(Margin::symmetric(14, 8)),
                    )
                    .show(ui, |ui| self.render_tabs(ui));
            }
            Layout::Rail => {
                egui::Panel::left("rail")
                    .resizable(false)
                    .exact_size(72.0)
                    .frame(
                        egui::Frame::new()
                            .fill(pal.panel)
                            .inner_margin(Margin::same(8)),
                    )
                    .show(ui, |ui| self.render_rail(ui));
            }
        }
        let canvas_fill = if pal.backdrop == theme::BackdropStyle::Solid {
            pal.bg
        } else {
            egui::Color32::TRANSPARENT
        };
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(canvas_fill)
                    .inner_margin(Margin::same(18)),
            )
            .show(ui, |ui| {
                if self.layout == Layout::Split {
                    self.render_split(ui);
                } else {
                    if self.layout == Layout::Rail {
                        self.render_subtabs(ui, true);
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("main_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.render_page(ui));
                }
            });
        self.render_modals(&ectx);
        if let Some((p, s)) = self.ctx.take_nav() {
            self.goto(p, s);
        }
        self.persist_prefs();
    }

    fn render_menu_bar(&mut self, ectx: &egui::Context, ui: &mut egui::Ui) {
        let loc = self.ctx.locale;
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(loc.t("File"), |ui| {
                if self.ctx.engine.role().has(Permission::AdminReset)
                    && ui.button(loc.t("Reset Demo Seed")).clicked()
                {
                    self.confirm = Some(Confirm::ResetDemo);
                    ui.close();
                }
                if self.ctx.engine.role().has(Permission::AdminReset)
                    && ui
                        .button(loc.t("Seed All Craft DBs (Demo Company)"))
                        .clicked()
                {
                    self.confirm = Some(Confirm::SeedAll);
                    ui.close();
                }
                ui.separator();
                if ui.button(loc.t("Exit")).clicked() {
                    ectx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            })
            .response
            .automation_id("menu.file");
            ui.menu_button(loc.t("Edit"), |ui| {
                if ui
                    .add_enabled(
                        self.ctx.engine.can_undo(),
                        egui::Button::new(loc.t("Undo")).shortcut_text("Ctrl+Z"),
                    )
                    .clicked()
                {
                    self.undo();
                    ui.close();
                }
                if ui
                    .add_enabled(
                        self.ctx.engine.can_redo(),
                        egui::Button::new(loc.t("Redo")).shortcut_text("Ctrl+Y"),
                    )
                    .clicked()
                {
                    self.redo();
                    ui.close();
                }
            })
            .response
            .automation_id("menu.edit");
            ui.menu_button(loc.t("View"), |ui| {
                ui.menu_button(loc.t("Skin"), |ui| {
                    for s in Skin::ALL {
                        if ui.radio(self.ctx.skin == s, s.label()).clicked() {
                            self.set_skin(s);
                            ui.close();
                        }
                    }
                });
                ui.menu_button(loc.t("Layout"), |ui| {
                    for l in Layout::ALL {
                        if ui.radio(self.layout == l, l.label()).clicked() {
                            self.set_layout(l);
                            ui.close();
                        }
                    }
                });
                ui.separator();
                if ui
                    .radio(self.ctx.locale == AppLocale::English, "English")
                    .clicked()
                {
                    self.ctx.locale = AppLocale::English;
                    self.ctx.status("Language: English");
                    ui.close();
                }
                if ui
                    .radio(self.ctx.locale == AppLocale::Deutsch, "Deutsch")
                    .clicked()
                {
                    self.ctx.locale = AppLocale::Deutsch;
                    self.ctx.status("Sprache: Deutsch");
                    ui.close();
                }
                ui.separator();
                if ui.button(loc.t("Reset zoom")).clicked() {
                    self.zoom = 1.0;
                    ectx.set_zoom_factor(1.0);
                    ui.close();
                }
            })
            .response
            .automation_id("menu.view");
            ui.menu_button(loc.t("Insert"), |ui| {
                for (lbl, p, s) in [
                    (loc.t("New Invoice..."), Page::Invoices, 0),
                    (loc.t("New Expense..."), Page::Expenses, 0),
                    (loc.t("New Contract..."), Page::Contracts, 0),
                    (loc.t("New Client..."), Page::Clients, 0),
                    (loc.t("New Task..."), Page::Tasks, 0),
                    (loc.t("Onboard Employee..."), Page::Team, 1),
                ] {
                    if self.ctx.can_view(p) && ui.button(lbl).clicked() {
                        self.goto(p, s);
                        ui.close();
                    }
                }
            })
            .response
            .automation_id("menu.insert");
            ui.menu_button(loc.t("Modify"), |ui| {
                // Each entry names the record it changes; the oldest due sent
                // invoice and the first open task are the ones offered.
                let role = self.ctx.engine.role();
                let invoice = self
                    .ctx
                    .view
                    .invoices
                    .iter()
                    .filter(|i| i.status == InvoiceStatus::Sent)
                    .min_by(|a, b| a.due_date.cmp(&b.due_date))
                    .filter(|_| role.has(Permission::EditInvoices))
                    .map(|i| (i.id.clone(), i.amount_cents));
                let task = self
                    .ctx
                    .view
                    .tasks
                    .iter()
                    .find(|t| !t.done)
                    .filter(|_| role.has(Permission::EditTasks))
                    .map(|t| (t.id.clone(), t.title.clone()));
                if invoice.is_none() && task.is_none() {
                    ui.weak(loc.t("Nothing to change here."));
                }
                if let Some((id, cents)) = invoice {
                    let label = format!(
                        "{} {id} ({})",
                        loc.t("Mark invoice paid:"),
                        self.ctx.money(cents)
                    );
                    if ui.button(label).clicked() {
                        let done = format!("{} {id}", loc.t("Paid:"));
                        self.ctx.run_ok(Command::MarkInvoicePaid { id }, &done);
                        ui.close();
                    }
                }
                if let Some((id, title)) = task {
                    if ui
                        .button(format!("{} {title}", loc.t("Complete task:")))
                        .clicked()
                    {
                        let done = format!("{} {title}", loc.t("Done:"));
                        self.ctx.run_ok(Command::ToggleTask { id }, &done);
                        ui.close();
                    }
                }
            })
            .response
            .automation_id("menu.modify");
            ui.menu_button(loc.t("Commands"), |ui| {
                if ui.button(loc.t("Command Palette (Ctrl+K)")).clicked() {
                    self.open_palette();
                    ui.close();
                }
                if self.ctx.can_view(Page::Dashboard)
                    && ui.button(loc.t("Refresh P&L Summary")).clicked()
                {
                    let _ = self.ctx.run_cmd(Command::Summary);
                    let net = self.ctx.figure(&["BillCraft", "BuchCraft"], self.ctx.summary.net_cashflow_cents);
                    self.ctx.status(format!("Net Cashflow: {net}"));
                    ui.close();
                }
            })
            .response
            .automation_id("menu.commands");
            ui.menu_button(loc.t("Window"), |ui| {
                for e in self.entries() {
                    ui.menu_button(e.title, |ui| {
                        for s in &e.pages {
                            if ui.button(s.label(self.ctx.locale)).clicked() {
                                self.goto(s.page, s.sub);
                                ui.close();
                            }
                        }
                    });
                }
            })
            .response
            .automation_id("menu.window");
            ui.menu_button(loc.t("Help"), |ui| {
                if ui.button(loc.t("Command Palette (Ctrl+K)")).clicked() {
                    self.open_palette();
                    ui.close();
                }
                if ui.button(loc.t("Keyboard Shortcuts")).clicked() {
                    self.show_shortcuts = true;
                    ui.close();
                }
                if ui.button(loc.t("Documentation (F1)")).clicked() {
                    self.goto(Page::Help, 0);
                    ui.close();
                }
                if ui.button("User Guide...").clicked() {
                    let url = smbcraft_user_guide_url();
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    ui.close();
                }
                ui.separator();
                if ui.button(loc.t("Licenses")).clicked() {
                    self.show_licenses = true;
                    ui.close();
                }
                if ui
                    .button(loc.tid("ui.menu.about", "About SMBCraft"))
                    .clicked()
                {
                    self.show_about = true;
                    ui.close();
                }
            })
            .response
            .automation_id("menu.help");

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::theme_toggle_button(ui, &self.ctx.pal) {
                    let target = if self.ctx.pal.dark {
                        Skin::Daylight
                    } else {
                        Skin::Midnight
                    };
                    self.set_skin(target);
                }
                if self.role_locked {
                    ui.small(format!("Role: {} (locked)", self.ctx.engine.role().label()));
                } else {
                    let mut role = self.ctx.engine.role();
                    let picker = egui::ComboBox::from_id_salt("top_role_pick")
                        .selected_text(role.label())
                        .width(108.0)
                        .show_ui(ui, |ui| {
                            for &r in Role::all() {
                                ui.selectable_value(&mut role, r, r.label());
                            }
                        })
                        .response;
                    let name = format!("{}, {}", role.label(), loc.t("Role"));
                    picker.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &name)
                    });
                    picker.on_hover_text(loc.t("Role"));
                    if role != self.ctx.engine.role() {
                        self.ctx.set_role(role);
                        self.ensure_allowed_page();
                        self.ctx
                            .status(format!("Switched active role to {}", role.label()));
                    }
                }
                if self.ctx.engine.ws.demo {
                    let pal = self.ctx.pal;
                    widgets::badge(ui, &pal, loc.t("DEMO"), pal.warn).on_hover_text(loc.t(
                        "These are the demo company's records, not yours. Start your own company in SetupCraft.",
                    ));
                }
                let waiting = crate::subapps::flows::waiting_runs(&self.ctx);
                if waiting > 0 {
                    let pal = self.ctx.pal;
                    let label = RichText::new(format!("{waiting} {}", self.ctx.t("waiting")))
                        .strong()
                        .color(pal.bg);
                    if ui
                        .add(egui::Button::new(label).fill(pal.warn))
                        .on_hover_text(self.ctx.t("Workflow runs waiting for approval or the AI"))
                        .clicked()
                    {
                        self.goto(Page::Workflows, 1);
                    }
                }
                if self.ctx.engine.role().has(Permission::ViewDashboard) {
                    let cur = self.ctx.engine.ws.currency;
                    let jur = self.ctx.engine.ws.jurisdiction;
                    if ui
                        .button(RichText::new(format!("{} | {}", jur.code(), cur.code())).small())
                        .on_hover_text(
                            loc.t("Open SetupCraft (Jurisdiction, Currency & Founding Wizard)"),
                        )
                        .clicked()
                    {
                        self.goto(Page::Founding, 0);
                    }
                    // The readouts are the last things laid out from the right, so they are
                    // the first to go when the window is narrow: each is drawn only if it fits
                    // in what is left of the bar. Otherwise it would run left over the menus.
                    // The same figures are always on the Overview page.
                    if !self.ctx.live.online.is_empty() {
                        // Elsewhere the invoices are SMBCraft's own, not BillCraft's.
                        let austrian = self.ctx.engine.keeps_austrian_books();
                        let overdue = format!(
                            "{}: {}",
                            loc.t("Overdue"),
                            self.ctx.euros(self.ctx.live.bill_overdue_cents)
                        );
                        if self.ctx.live.bill_overdue_cents > 0 && austrian && fits_in_bar(ui, &overdue) {
                            ui.label(RichText::new(overdue).color(self.ctx.pal.bad).strong());
                        }
                        let known = |craft: &str, amount: String| {
                            if self.ctx.live.can_read(craft) {
                                amount
                            } else {
                                loc.t("Unreadable").to_string()
                            }
                        };
                        let readout = format!(
                            "ARR: {} | {}: {}",
                            known("GainCraft", self.ctx.money(self.ctx.live.gain_arr_cents)),
                            loc.t("Receivables"),
                            if austrian { known("BillCraft", self.ctx.euros(self.ctx.live.bill_receivables_cents)) } else { self.ctx.money(self.ctx.summary.outstanding_cents) },
                        );
                        if fits_in_bar(ui, &readout) {
                            ui.label(readout);
                        }
                    } else {
                        let net = format!(
                            "{}: {}",
                            loc.t("Net"),
                            self.ctx.figure(&["BillCraft", "BuchCraft"], self.ctx.summary.net_cashflow_cents)
                        );
                        if fits_in_bar(ui, &net) {
                            ui.label(net);
                        }
                    }
                }
            });
        });
    }

    fn render_status(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            // The view settings keep their place at the right; a long message
            // is cut before them and shown in full on hover.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.view_pickers(ui);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    self.status_text(ui);
                });
            });
        });
    }

    fn status_text(&mut self, ui: &mut egui::Ui) {
        let pal = self.ctx.pal;
        let loc = self.ctx.locale;
        {
            let problem = self
                .ctx
                .save_error
                .as_ref()
                .or(self.ctx.status_error.then_some(&self.ctx.status_message));
            if problem.is_some() {
                widgets::badge(ui, &pal, loc.t("Problem"), pal.bad);
            }
            let text = problem.unwrap_or(&self.ctx.status_message);
            let label = ui
                .add(egui::Label::new(RichText::new(text).color(pal.text)).truncate())
                .on_hover_text(text)
                .automation_id("status.message");
            // Screen readers speak a new message without moving to it.
            ui.ctx().accesskit_node_builder(label.id, |node| {
                node.set_live(if problem.is_some() {
                    egui::accesskit::Live::Assertive
                } else {
                    egui::accesskit::Live::Polite
                });
            });
        }
    }

    /// Zoom, layout and skin, laid out from the right.
    fn view_pickers(&mut self, ui: &mut egui::Ui) {
        let loc = self.ctx.locale;
        let pal = self.ctx.pal;
        let small = |text: String| RichText::new(text).size(12.0).color(pal.muted);
        ui.label(small(format!("{:.0}%", self.zoom * 100.0)));
        ui.menu_button(
            small(format!("{}: {}", loc.t("Skin"), self.ctx.skin.label())),
            |ui| {
                for (i, s) in Skin::ALL.into_iter().enumerate() {
                    let pick = ui.radio(self.ctx.skin == s, s.label());
                    if pick.automation_id(&format!("skin.{i}")).clicked() {
                        self.set_skin(s);
                        ui.close();
                    }
                }
            },
        )
        .response
        .automation_id("view.skin");
        ui.menu_button(
            small(format!("{}: {}", loc.t("Layout"), self.layout.label())),
            |ui| {
                for l in Layout::ALL {
                    let pick = ui.radio(self.layout == l, l.label());
                    let id = format!("layout.{l:?}").to_lowercase();
                    if pick.automation_id(&id).clicked() {
                        self.set_layout(l);
                        ui.close();
                    }
                }
            },
        )
        .response
        .automation_id("view.layout");
    }

    fn search_box(&mut self, ui: &mut egui::Ui, width: f32) {
        let loc = self.ctx.locale;
        let hint = self.ctx.t("Filter this page...");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.ctx.search_query)
                    .desired_width(width)
                    .hint_text(hint),
            )
            .automation_id("page.filter");
            if !self.ctx.search_query.is_empty()
                && ui
                    .small_button(loc.t("Clear"))
                    .automation_id("page.filter_clear")
                    .clicked()
            {
                self.ctx.search_query.clear();
            }
        });
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui) {
        let pal = self.ctx.pal;
        let loc = self.ctx.locale;
        ui.label(
            RichText::new("SMBCraft")
                .size(22.0)
                .strong()
                .color(pal.accent),
        );
        ui.label(
            RichText::new(self.ctx.t("Local-first backoffice"))
                .size(12.0)
                .color(pal.muted),
        );
        ui.add_space(8.0);
        let clear = if self.ctx.search_query.is_empty() {
            0.0
        } else {
            62.0
        };
        self.search_box(ui, ui.available_width() - clear);
        ui.add_space(6.0);
        let entries = self.entries();
        let reveal = std::mem::take(&mut self.reveal_active);
        let mut nav: Option<(Page, usize)> = None;
        egui::ScrollArea::vertical()
            .id_salt("sidebar_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.spacing_mut().interact_size.y = 26.0;
                let mut current_domain: Option<&'static str> = None;
                for e in &entries {
                    if current_domain != Some(e.domain) {
                        if current_domain.is_some() {
                            ui.add_space(10.0);
                        }
                        ui.label(RichText::new(e.domain).size(10.5).strong().color(pal.muted));
                        ui.add_space(2.0);
                        current_domain = Some(e.domain);
                    }
                    let has_active = e.pages.iter().any(|s| self.is_active(s));
                    let mut header =
                        RichText::new(e.title).color(if has_active { pal.text } else { pal.muted });
                    if has_active {
                        header = header.strong();
                    }
                    let mut ch = egui::CollapsingHeader::new(header)
                        .id_salt(e.id)
                        .default_open(has_active);
                    if reveal {
                        ch = ch.open(Some(has_active));
                    }
                    let right = ui.max_rect().right() - 6.0;
                    let shown = ch.show(ui, |ui| {
                        for s in &e.pages {
                            let label = s.label(self.ctx.locale);
                            let active = self.is_active(s);
                            let row = widgets::nav_row(ui, &pal, label, active, e.accent)
                                .automation_id(&nav_id(s.page, s.sub));
                            if row.clicked() {
                                nav = Some((s.page, s.sub));
                            }
                        }
                    });
                    let head = shown.header_response.automation_id(&craft_nav_id(e.id));
                    if e.badge > 0 {
                        let at = egui::pos2(right, head.rect.center().y);
                        widgets::paint_count(ui, &pal, at, e.badge, pal.warn);
                        let name = format!("{}, {} {}", e.title, e.badge, loc.t("waiting"));
                        head.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::DisclosureTriangle, true, &name)
                        });
                    }
                }
            });
        if let Some((p, s)) = nav {
            self.goto(p, s);
        }
    }

    fn render_tabs(&mut self, ui: &mut egui::Ui) {
        let pal = self.ctx.pal;
        let entries = self.entries();
        let mut nav: Option<(Page, usize)> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("SMBCraft")
                    .size(18.0)
                    .strong()
                    .color(pal.accent),
            );
            ui.add_space(10.0);
            for e in &entries {
                let active = e.pages.iter().any(|s| self.is_active(s));
                if ui
                    .selectable_label(active, RichText::new(e.title).strong())
                    .automation_id(&craft_nav_id(e.id))
                    .clicked()
                {
                    if let Some(first) = e.pages.first() {
                        nav = Some((first.page, first.sub));
                    }
                }
            }
        });
        ui.add_space(4.0);
        if let Some((p, s)) = nav {
            self.goto(p, s);
        }
        self.render_subtabs(ui, false);
    }

    /// Page tabs for the active craft, with the filter box on the right.
    fn render_subtabs(&mut self, ui: &mut egui::Ui, framed: bool) {
        let pal = self.ctx.pal;
        let entries = self.entries();
        let current = entries
            .iter()
            .find(|e| e.pages.iter().any(|s| self.is_active(s)));
        let mut nav: Option<(Page, usize)> = None;
        let mut draw = |ui: &mut egui::Ui, this: &mut Self| {
            ui.horizontal(|ui| {
                if let Some(e) = current {
                    let (r, _) = ui.allocate_exact_size(vec2(4.0, 20.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(2), e.accent);
                    for s in &e.pages {
                        if ui
                            .selectable_label(this.is_active(s), s.label(this.ctx.locale))
                            .automation_id(&nav_id(s.page, s.sub))
                            .clicked()
                        {
                            nav = Some((s.page, s.sub));
                        }
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    this.search_box(ui, 200.0);
                });
            });
        };
        if framed {
            egui::Frame::new()
                .fill(pal.card)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| draw(ui, self));
            ui.add_space(10.0);
        } else {
            draw(ui, self);
        }
        if let Some((p, s)) = nav {
            self.goto(p, s);
        }
    }

    fn render_rail(&mut self, ui: &mut egui::Ui) {
        let pal = self.ctx.pal;
        let entries = self.entries();
        let mut nav: Option<(Page, usize)> = None;
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("SMB").size(13.0).strong().color(pal.accent));
            ui.add_space(6.0);
            for e in &entries {
                let active = e.pages.iter().any(|s| self.is_active(s));
                let (fill, fg) = if active {
                    (e.accent, pal.card)
                } else {
                    (pal.tint(e.accent, 0.14), pal.text)
                };
                let btn =
                    egui::Button::new(RichText::new(e.monogram).size(15.0).strong().color(fg))
                        .fill(fill)
                        .stroke(Stroke::new(
                            1.0,
                            if active { e.accent } else { pal.outline },
                        ))
                        .corner_radius(CornerRadius::same(10))
                        .min_size(vec2(50.0, 42.0));
                let craft = ui.add(btn).on_hover_text(e.title);
                if craft.automation_id(&craft_nav_id(e.id)).clicked() {
                    if let Some(first) = e.pages.first() {
                        nav = Some((first.page, first.sub));
                    }
                }
                ui.add_space(2.0);
            }
        });
        if let Some((p, s)) = nav {
            self.goto(p, s);
        }
    }

    fn render_split(&mut self, ui: &mut egui::Ui) {
        let pal = self.ctx.pal;
        let options = self.visible_subpages();
        let locale = self.ctx.locale;
        ui.horizontal(|ui| {
            let pick = ui.label(RichText::new(self.ctx.t("Right pane:")).color(pal.muted));
            let (c, t) = self.crafts.titles(self.split.0, self.split.1, locale);
            egui::ComboBox::from_id_salt("split_pick")
                .selected_text(format!("{c} / {t}"))
                .width(280.0)
                .show_ui(ui, |ui| {
                    for s in &options {
                        let (c, t) = self.crafts.titles(s.page, s.sub, locale);
                        ui.selectable_value(&mut self.split, (s.page, s.sub), format!("{c} / {t}"));
                    }
                })
                .response
                .labelled_by(pick.id);
            if ui.button(self.ctx.t("Swap")).clicked() {
                let left = (self.page, self.subpage);
                let (p, s) = self.split;
                self.goto(p, s);
                self.split = left;
            }
        });
        ui.add_space(8.0);
        let (p1, s1) = (self.page, self.subpage);
        let (p2, s2) = self.split;
        ui.columns(2, |cols| {
            egui::ScrollArea::vertical()
                .id_salt("split_left")
                .auto_shrink([false, false])
                .show(&mut cols[0], |ui| {
                    ui.push_id("pane_left", |ui| self.render_view(ui, p1, s1));
                });
            egui::ScrollArea::vertical()
                .id_salt("split_right")
                .auto_shrink([false, false])
                .show(&mut cols[1], |ui| {
                    ui.push_id("pane_right", |ui| self.render_view(ui, p2, s2));
                });
        });
    }

    /// Draw the page and section chosen in the navigation.
    pub fn render_page(&mut self, ui: &mut egui::Ui) {
        let (p, s) = (self.page, self.subpage);
        self.render_view(ui, p, s);
    }

    fn render_view(&mut self, ui: &mut egui::Ui, page: Page, sub: usize) {
        let pal = self.ctx.pal;
        let (craft, title) = self.crafts.titles(page, sub, self.ctx.locale);
        let accent = pal.series(self.crafts.owner_index(page));
        let allowed = self.ctx.can_view(page);
        widgets::page_header(ui, &pal, craft, title, accent, |ui| {
            if allowed {
                self.crafts
                    .owner_mut(page)
                    .header_actions(ui, page, sub, &mut self.ctx);
            }
        });
        if !allowed {
            widgets::empty_state(ui, &pal, self.ctx.t("Your role cannot open this page."));
            return;
        }
        self.crafts
            .owner_mut(page)
            .render(ui, page, sub, &mut self.ctx);
    }

    /// Carry out a confirmed action. SMBCraft's own data is copied first, and
    /// nothing is replaced if that copy cannot be written.
    fn run_confirmed(&mut self, action: Confirm) {
        let backup = match self.ctx.backup_db() {
            Ok(path) => path,
            Err(e) => {
                self.ctx
                    .fail(format!("Nothing was changed: the backup failed ({e})."));
                return;
            }
        };
        if self.ctx.run_cmd(Command::ResetDemoSeed)["ok"] != true {
            return;
        }
        let kept = backup.map_or(String::new(), |p| {
            format!(" Your data before that: {}", p.display())
        });
        if action == Confirm::ResetDemo {
            self.ctx
                .status(format!("Restored Vienna Studio demo dataset.{kept}"));
            return;
        }
        let (seeded, errs) = crate::live_metrics::seed_all_suite_apps(self.ctx.db_path.as_deref());
        self.ctx.refresh_live_metrics();
        if errs.is_empty() {
            self.ctx.status(format!(
                "Seeded SMBCraft + {seeded} embedded craft DBs.{kept}"
            ));
        } else {
            self.ctx.fail(format!(
                "Seeded {seeded} craft DBs, {} failed: {}.{kept}",
                errs.len(),
                errs.join("; ")
            ));
        }
    }

    fn render_confirm(&mut self, ectx: &egui::Context) {
        let Some(action) = self.confirm else {
            return;
        };
        let loc = self.ctx.locale;
        let pal = self.ctx.pal;
        let mut answer = None;
        let shown = egui::Modal::new(egui::Id::unique("confirm_action")).show(ectx, |ui| {
            ui.set_max_width(440.0);
            ui.heading(loc.t("Replace your data with demo data?"));
            ui.add_space(6.0);
            ui.label(loc.t(
                "SMBCraft's own clients, invoices, tasks and other records are replaced by the demo company. A dated copy of the current database is saved next to it first.",
            ));
            if action == Confirm::SeedAll {
                ui.add_space(6.0);
                ui.label(loc.t(
                    "The embedded crafts (BillCraft, GainCraft and others) also get demo records. These are added to their databases and are not backed up.",
                ));
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let cancel = ui.button(loc.t("Cancel"));
                if cancel.clicked() {
                    answer = Some(false);
                }
                if ui.memory(|m| m.focused().is_none()) {
                    cancel.request_focus();
                }
                let go = RichText::new(loc.t("Replace with demo data")).color(pal.bad);
                if ui.button(go).clicked() {
                    answer = Some(true);
                }
            });
        });
        if shown.should_close() {
            answer = answer.or(Some(false));
        }
        if let Some(yes) = answer {
            self.confirm = None;
            if yes {
                self.run_confirmed(action);
            }
        }
    }

    /// A company without a name has not been started yet.
    fn needs_welcome(&self) -> bool {
        !self.welcome_done && self.ctx.engine.ws.title.is_empty() && self.confirm.is_none()
    }

    /// Fill SMBCraft's own records with the demo company. The embedded
    /// crafts' databases are left alone: demo records added there cannot be
    /// taken out again.
    fn explore_demo(&mut self) {
        self.welcome_done = true;
        if self.ctx.run_cmd(Command::ResetDemoSeed)["ok"] == true {
            self.ctx.status(
                "This is the demo company. Start your own in SetupCraft when you are ready.",
            );
        }
    }

    fn start_company(&mut self) {
        self.welcome_done = true;
        self.goto(Page::Founding, 0);
    }

    /// First run: the user chooses between their own company and the demo.
    fn render_welcome(&mut self, ectx: &egui::Context) {
        if !self.needs_welcome() {
            return;
        }
        let loc = self.ctx.locale;
        let mut choice = None;
        let mut restore = false;
        let shown = egui::Modal::new(egui::Id::unique("welcome_choice")).show(ectx, |ui| {
            ui.set_max_width(440.0);
            ui.heading(loc.t("Welcome to SMBCraft"));
            ui.add_space(6.0);
            ui.label(loc.t(
                "This company is empty. Set up your own, or look around in a demo company first. You can switch later: File > Reset Demo Seed loads the demo, SetupCraft starts a company.",
            ));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let own = ui
                    .button(loc.t("Start my company"))
                    .automation_id("welcome.own_company");
                if own.clicked() {
                    choice = Some(true);
                }
                if ui.memory(|m| m.focused().is_none()) {
                    own.request_focus();
                }
                let demo = ui.button(loc.t("Explore the demo"));
                if demo.automation_id("welcome.explore_demo").clicked() {
                    choice = Some(false);
                }
                let backup = ui.button(loc.t("Restore from a backup"));
                if backup.automation_id("welcome.restore").clicked() {
                    restore = true;
                }
            });
        });
        if restore {
            self.welcome_done = true;
            self.goto(Page::Backup, 0);
            return;
        }
        match choice {
            Some(true) => self.start_company(),
            Some(false) => self.explore_demo(),
            // Closed without an answer: the company stays empty.
            None if shown.should_close() => self.welcome_done = true,
            None => {}
        }
    }

    fn render_modals(&mut self, ectx: &egui::Context) {
        let loc = self.ctx.locale;
        self.render_confirm(ectx);
        self.render_welcome(ectx);
        if self.show_about {
            egui::Window::new(loc.tid("ui.menu.about", "About SMBCraft"))
                .collapsible(false)
                .resizable(false)
                .open(&mut self.show_about)
                .show(ectx, |ui| {
                    ui.heading(format!("SMBCraft v{}", env!("CARGO_PKG_VERSION")));
                    ui.label(loc.t("Pure-Rust Small Business & Freelancer Backoffice Suite"));
                    ui.label(loc.t("Dual-licensed MIT OR Apache-2.0"));
                });
        }
        if self.show_licenses {
            egui::Window::new(loc.t("Licenses"))
                .collapsible(false)
                .resizable(true)
                .default_width(500.0)
                .open(&mut self.show_licenses)
                .show(ectx, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(300.0)
                        .show(ui, |ui| {
                            ui.label(include_str!("../../../ATTRIBUTION.md"));
                        });
                });
        }
        if self.show_shortcuts {
            egui::Window::new(loc.t("Keyboard Shortcuts"))
                .collapsible(false)
                .resizable(false)
                .open(&mut self.show_shortcuts)
                .show(ectx, |ui| {
                    for l in [
                        "Ctrl + K : Command palette",
                        "Ctrl + Z / Ctrl + Y : Undo / redo",
                        "F1 : Help",
                        "Alt + Down / Up : Next / previous page",
                        "Ctrl + Shift + L : Next layout",
                        "Ctrl + Shift + T : Next skin",
                        "Ctrl + Scroll, Ctrl + Plus / Minus / 0 : Zoom",
                    ] {
                        ui.label(l);
                    }
                });
        }
        self.render_palette(ectx);
    }
}

impl eframe::App for SmbCraftApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.crafts.setup.backup.restoring() {
            self.ctx.maybe_refresh_live_metrics();
        }
        self.draw(ui);
    }
}

/// Whether `text` as a body label still fits in the width left in this row. Used by the menu
/// bar, where optional readouts must give way instead of overlapping the menus.
fn fits_in_bar(ui: &egui::Ui, text: &str) -> bool {
    let font = egui::TextStyle::Body.resolve(ui.style());
    // Strong text is a little wider than plain; the margin covers that and the item spacing.
    let width = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER)
        .size()
        .x;
    ui.available_width() >= width * 1.08 + 2.0 * ui.spacing().item_spacing.x
}

fn smbcraft_user_guide_url() -> String {
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent();
        for _ in 0..4 {
            if let Some(d) = dir {
                let candidate = d.join("docs").join("guide").join("index.md");
                if candidate.is_file() {
                    let normalized = candidate.to_string_lossy().replace('\\', "/");
                    return format!("file:///{normalized}");
                }
                dir = d.parent();
            } else {
                break;
            }
        }
    }
    "https://github.com/sandraschi/smbcraft/blob/main/docs/guide/index.md".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::parse_eur_cents;
    use egui_kittest::{kittest::Queryable as _, Harness};
    use smbcraft_core::dispatch;

    fn render_page_once(app: &mut SmbCraftApp) {
        let mut harness = Harness::builder()
            .with_context_setup(craft_biz_ui::theme::install_fonts)
            .build_ui(|ui| {
                theme::apply(ui.ctx(), &app.ctx.pal);
                egui::CentralPanel::default().show(ui, |ui| app.render_page(ui));
            });
        harness.run();
    }

    fn draw_once(app: &mut SmbCraftApp) {
        let mut harness = Harness::builder()
            .with_context_setup(craft_biz_ui::theme::install_fonts)
            .build_ui(|ui| app.draw(ui));
        harness.run();
    }

    #[test]
    fn app_parity_matches_core_dispatch() {
        let mut app = SmbCraftApp::new_headless();
        let mut core = SmbEngine::new_with_demo();
        let mk = || Command::AddTask {
            id: Some("t_par".into()),
            title: "Parity Task".into(),
            project: None,
            priority: None,
        };
        let r1 = app.ctx.run_cmd(mk());
        let r2 = dispatch(&mut core, mk());
        assert_eq!(r1, r2);
    }

    #[test]
    fn headless_egui_kittest_renders_all_pages() {
        let mut app = SmbCraftApp::new_headless();
        for p in Page::ALL {
            app.goto(p, 0);
            render_page_once(&mut app);
        }
    }

    #[test]
    fn workflows_pages_render_drafts_and_waiting_runs_and_approval_writes() {
        let mut app = SmbCraftApp::new_headless();
        let tasks = app.ctx.engine.ws.tasks.len();
        let r = app.ctx.run_cmd(Command::RunWorkflow {
            id: "wf_sop".into(),
            dry_run: false,
        });
        assert_eq!(r["data"]["run"]["status"], "awaiting_approval");
        let approval_run = r["data"]["run"]["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let ai_flow = serde_json::from_value(serde_json::json!({
            "name": "Ask once", "run_as": "viewer", "trigger": { "kind": "manual" },
            "steps": [{ "kind": "ai", "prompt": "Greet {{company}}", "into": "hi" }]
        }));
        assert!(ai_flow.is_ok());
        if let Ok(workflow) = ai_flow {
            app.ctx.run_cmd(Command::SaveWorkflow { workflow });
        }
        let wid = app
            .ctx
            .engine
            .ws
            .workflows
            .last()
            .map(|w| w.id.clone())
            .unwrap_or_default();
        let r = app.ctx.run_cmd(Command::RunWorkflow {
            id: wid,
            dry_run: false,
        });
        assert_eq!(r["data"]["run"]["status"], "awaiting_ai");
        let ai_run = r["data"]["run"]["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        for key in [
            "payment_reminders",
            "runway_alarm",
            "sop_to_tasks",
            "standup_digest",
        ] {
            app.crafts.flows.draft = smbcraft_core::workflows::template(key);
            app.goto(Page::Workflows, 0);
            render_page_once(&mut app);
        }
        for run in [&ai_run, &approval_run] {
            app.crafts.flows.selected_run = Some(run.clone());
            app.goto(Page::Workflows, 1);
            render_page_once(&mut app);
        }
        app.goto(Page::Workflows, 2);
        render_page_once(&mut app);
        app.goto(Page::Workflows, 3);
        render_page_once(&mut app);

        let r = app.ctx.run_cmd(Command::ApproveRun { id: approval_run });
        assert_eq!(r["data"]["run"]["status"], "completed");
        assert_eq!(app.ctx.engine.ws.tasks.len(), tasks + 3);
    }

    #[test]
    fn timesheet_pages_render_for_each_role_and_logging_and_billing_work() {
        for role in [Role::Ceo, Role::Finance, Role::Ops, Role::Stockroom] {
            let mut app = SmbCraftApp::new_headless();
            app.ctx.engine.set_role(role);
            for sub in 0..3 {
                app.goto(Page::Timesheet, sub);
                render_page_once(&mut app);
            }
        }
        let mut app = SmbCraftApp::new_headless();
        let before = app.ctx.engine.ws.time_entries.len();
        app.crafts.time.member = "mem_steve".into();
        app.crafts.time.duration = "1:30".into();
        app.crafts.time.contract = "ctr_001".into();
        app.goto(Page::Timesheet, 1);
        render_page_once(&mut app);
        let r = app.ctx.run_cmd(Command::BillTime {
            client_id: "cli_tuw".into(),
            until: None,
        });
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(app.ctx.engine.ws.time_entries.len(), before);
        assert!(app
            .ctx
            .engine
            .ws
            .time_entries
            .iter()
            .any(|e| !e.invoice_id.is_empty()));
    }

    #[test]
    fn narrow_window_with_cut_text_and_waiting_runs_draws_without_missing_glyphs() {
        // Truncated step summaries, chart labels and the waiting-runs counter
        // lay out text the default-size tests never reach.
        let mut app = SmbCraftApp::new_headless();
        app.ctx.run_cmd(Command::RunWorkflow {
            id: "wf_sop".into(),
            dry_run: false,
        });
        app.crafts.flows.draft = smbcraft_core::workflows::template("payment_reminders");
        for (page, sub) in [
            (Page::Workflows, 0),
            (Page::Workflows, 1),
            (Page::Timesheet, 1),
            (Page::Dashboard, 0),
        ] {
            app.goto(page, sub);
            let mut harness = Harness::builder()
                .with_size(egui::vec2(760.0, 640.0))
                .build_ui(|ui| app.draw(ui));
            harness.run();
        }
    }

    /// Rust sources under `dir`, recursively.
    fn rust_sources(
        dir: &std::path::Path,
        out: &mut Vec<std::path::PathBuf>,
    ) -> Result<(), String> {
        let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                rust_sources(&path, out)?;
            } else if path.extension().is_some_and(|x| x == "rs") {
                out.push(path);
            }
        }
        Ok(())
    }

    /// The code part of a source line: comments are never drawn.
    fn code_part(line: &str) -> &str {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") {
            return "";
        }
        let mut quotes = 0;
        let bytes = line.as_bytes();
        for i in 0..bytes.len() {
            match bytes[i] {
                b'"' if i == 0 || bytes[i - 1] != b'\\' => quotes += 1,
                b'/' if quotes % 2 == 0 && bytes.get(i + 1) == Some(&b'/') => {
                    return &line[..i];
                }
                _ => {}
            }
        }
        line
    }

    #[test]
    fn ui_text_only_uses_characters_the_bundled_font_draws() -> Result<(), String> {
        // egui's test harness panics when it rasterises a glyph no font has; in
        // a release build the same text shows as boxes. Windows hides this
        // because Segoe UI Symbol is installed, Linux CI and wasm do not have
        // it. So check every character the shell and the embedded crafts can
        // draw against the fonts every machine gets.
        let mut fonts = egui::epaint::text::Fonts::new(
            egui::epaint::text::TextOptions::default(),
            craft_biz_ui::theme::bundled_font_definitions(),
        );
        let drawable: std::collections::BTreeSet<char> = fonts
            .with_pixels_per_point(1.0)
            .characters(&egui::FontFamily::Proportional)
            .keys()
            .copied()
            .collect();
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let manifest =
            std::fs::read_to_string(manifest_dir.join("Cargo.toml")).map_err(|e| e.to_string())?;
        let mut roots = vec![manifest_dir.join("src")];
        for line in manifest.lines() {
            if let Some(rest) = line.split("path = \"").nth(1) {
                let rel = rest.split('"').next().unwrap_or_default();
                if rel.ends_with("-app") || rel.ends_with("-ui") {
                    roots.push(manifest_dir.join(rel).join("src"));
                }
            }
        }
        let mut files = Vec::new();
        for root in &roots {
            rust_sources(root, &mut files)?;
        }
        let tsv = manifest_dir.join("../../i18n/de.tsv");
        let mut problems = Vec::new();
        let is_cjk = |ch: char| {
            matches!(
                ch as u32,
                0x3000..=0x30FF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF | 0xFF00..=0xFFEF
            )
        };
        let mut check = |name: String, n: usize, ch: char| {
            if !ch.is_ascii()
                && !ch.is_control()
                && !drawable.contains(&ch)
                && !(name.contains("craft-biz-ui") && is_cjk(ch))
            {
                problems.push(format!("{name}:{n}: U+{:04X} {ch}", ch as u32));
            }
        };
        for file in files.iter().chain(std::iter::once(&tsv)) {
            let text =
                std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
            let name = file.display().to_string();
            let is_rs = file.extension().is_some_and(|x| x == "rs");
            for (n, line) in text.lines().enumerate() {
                if is_rs && line.trim_start().starts_with("#[cfg(test)]") {
                    break;
                }
                let code = if is_rs { code_part(line) } else { line };
                for ch in code.chars() {
                    check(name.clone(), n + 1, ch);
                }
                for (i, _) in code.match_indices("\\u{") {
                    let hex: String = code[i + 3..]
                        .chars()
                        .take_while(char::is_ascii_hexdigit)
                        .collect();
                    if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                        check(name.clone(), n + 1, ch);
                    }
                }
            }
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "{} characters the bundled fonts cannot draw:\n{}",
                problems.len(),
                problems.join("\n")
            ))
        }
    }

    #[test]
    fn week_grid_cells_raise_and_lower_time_through_commands() {
        let mut app = SmbCraftApp::new_headless();
        let day = chrono::NaiveDate::from_ymd_opt(2026, 11, 20);
        app.ctx
            .engine
            .set_today(chrono::NaiveDate::from_ymd_opt(2026, 11, 24));
        let Some(day) = day else { return };
        let cell = |app: &SmbCraftApp| -> i64 {
            app.ctx
                .engine
                .ws
                .time_entries
                .iter()
                .filter(|e| {
                    e.member_id == "mem_sandra"
                        && e.contract_id == "ctr_002"
                        && e.date == "2026-11-20"
                })
                .map(|e| e.minutes)
                .sum()
        };
        assert_eq!(cell(&app), 300);
        app.crafts
            .time
            .set_cell_for_test(&mut app.ctx, "mem_sandra", "ctr_002", day, 390);
        assert_eq!(cell(&app), 390, "raised by logging 1.5 h");
        app.crafts
            .time
            .set_cell_for_test(&mut app.ctx, "mem_sandra", "ctr_002", day, 120);
        assert_eq!(
            cell(&app),
            120,
            "lowered by removing and logging back the excess"
        );
        app.crafts
            .time
            .set_cell_for_test(&mut app.ctx, "mem_sandra", "ctr_002", day, 0);
        assert_eq!(cell(&app), 0);
        app.goto(Page::Timesheet, 0);
        render_page_once(&mut app);
    }

    #[test]
    fn headless_egui_kittest_light_mode_dashboard() {
        let mut app = SmbCraftApp::new_headless();
        app.ctx.set_skin(Skin::Daylight);
        app.goto(Page::Dashboard, 0);
        render_page_once(&mut app);
    }

    #[test]
    fn headless_egui_kittest_light_mode_all_pages() {
        let mut app = SmbCraftApp::new_headless();
        app.ctx.set_skin(Skin::Daylight);
        for p in Page::ALL {
            app.goto(p, 0);
            render_page_once(&mut app);
        }
    }

    #[test]
    fn headless_egui_kittest_deutsch_sidebar_and_help_tabs() {
        let mut app = SmbCraftApp::new_headless();
        app.ctx.locale = AppLocale::Deutsch;
        app.goto(Page::Help, 0);
        for tab in 0..9 {
            app.crafts.assistant.help_tab = tab;
            let mut harness = Harness::new_ui(|ui| {
                theme::apply(ui.ctx(), &app.ctx.pal);
                egui::Panel::left("test_left").show(ui, |ui| app.render_sidebar(ui));
                egui::CentralPanel::default().show(ui, |ui| app.render_page(ui));
            });
            harness.run();
        }
    }

    #[test]
    fn parse_eur_cents_handles_dot_comma_and_invalid() {
        assert_eq!(parse_eur_cents("1200.50"), Some(120_050));
        assert_eq!(parse_eur_cents("49,95"), Some(4995));
        assert_eq!(parse_eur_cents("0"), None);
        assert_eq!(parse_eur_cents("-10"), None);
        assert_eq!(parse_eur_cents("abc"), None);
    }

    #[test]
    fn run_cmd_error_updates_status_message() {
        let mut app = SmbCraftApp::new_headless();
        let res = app.ctx.run_cmd(Command::MarkInvoicePaid {
            id: "missing".into(),
        });
        assert_eq!(res["ok"], false);
        assert!(app.ctx.status_message.starts_with("Error:"));
    }

    #[test]
    fn run_cmd_reset_demo_seed_restores_summary() {
        let mut app = SmbCraftApp::new_headless();
        let _ = app.ctx.run_cmd(Command::AddClient {
            id: Some("c_tmp".into()),
            name: "Temp".into(),
            company: None,
            email: None,
            notes: None,
        });
        assert_eq!(app.ctx.summary.client_count, 4);
        let _ = app.ctx.run_cmd(Command::ResetDemoSeed);
        assert_eq!(app.ctx.summary.client_count, 3);
    }

    #[test]
    fn run_cmd_send_invoice_and_complete_contract() {
        let mut app = SmbCraftApp::new_headless();
        let s = app.ctx.run_cmd(Command::SendInvoice {
            id: "inv_2026_003".into(),
        });
        assert_eq!(s["ok"], true);
        let c = app.ctx.run_cmd(Command::CompleteContract {
            id: "ctr_002".into(),
        });
        assert_eq!(c["ok"], true);
        assert_eq!(app.ctx.summary.active_contract_value_cents, 1_200_000);
    }

    #[test]
    fn run_cmd_delete_expense_updates_summary() {
        let mut app = SmbCraftApp::new_headless();
        let before = app.ctx.summary.total_expenses_cents;
        let res = app.ctx.run_cmd(Command::DeleteExpense {
            id: "exp_001".into(),
        });
        assert_eq!(res["ok"], true);
        assert_eq!(app.ctx.summary.total_expenses_cents, before - 18_500);
    }

    #[test]
    fn run_cmd_export_csv_and_search_all() {
        let mut app = SmbCraftApp::new_headless();
        let csv = app.ctx.run_cmd(Command::ExportCsv {
            entity: "expenses".into(),
        });
        assert_eq!(csv["ok"], true);
        let srch = app.ctx.run_cmd(Command::SearchAll {
            query: "storytold".into(),
        });
        assert_eq!(srch["ok"], true);
    }

    #[test]
    fn headless_egui_kittest_filtered_invoices_render() {
        let mut app = SmbCraftApp::new_headless();
        app.ctx.search_query = "ros".into();
        app.goto(Page::Invoices, 0);
        render_page_once(&mut app);
    }

    #[test]
    fn headless_egui_kittest_chat_with_model_renders() {
        let mut app = SmbCraftApp::new_headless();
        app.crafts.assistant.settings.model = "gemma4:12b".into();
        app.crafts.assistant.log.push(crate::subapps::ChatEntry {
            kind: crate::subapps::EntryKind::User,
            text: "status".into(),
        });
        app.crafts.assistant.log.push(crate::subapps::ChatEntry {
            kind: crate::subapps::EntryKind::Error,
            text: "provider unreachable".into(),
        });
        app.goto(Page::Chat, 0);
        render_page_once(&mut app);
    }

    #[test]
    fn headless_egui_kittest_empty_workspace_renders_all_pages() {
        let mut app = SmbCraftApp::new_headless();
        let ws = &mut app.ctx.engine.ws;
        ws.clients.clear();
        ws.invoices.clear();
        ws.expenses.clear();
        ws.contracts.clear();
        ws.tasks.clear();
        ws.accounts.clear();
        ws.assets.clear();
        ws.members.clear();
        ws.wiki_pages.clear();
        ws.products.clear();
        ws.snapshots.clear();
        app.ctx.summary = app.ctx.engine.compute_summary();
        for s in app.crafts.flat() {
            app.goto(s.page, s.sub);
            render_page_once(&mut app);
        }
    }

    #[test]
    fn headless_egui_kittest_top_menu_bar_renders() {
        let mut app = SmbCraftApp::new_headless();
        let mut harness = Harness::new_ui(|ui| {
            theme::apply(ui.ctx(), &app.ctx.pal);
            egui::Panel::top("test_top").show(ui, |ui| {
                let ctx = ui.ctx().clone();
                app.render_menu_bar(&ctx, ui);
            });
        });
        harness.run();
    }

    #[test]
    fn headless_egui_kittest_modals_render() {
        let mut app = SmbCraftApp::new_headless();
        app.show_about = true;
        app.show_licenses = true;
        app.show_shortcuts = true;
        app.show_command_palette = true;
        let mut harness = Harness::new_ui(|ui| {
            theme::apply(ui.ctx(), &app.ctx.pal);
            app.render_modals(ui.ctx());
        });
        harness.run();
    }

    #[test]
    fn run_cmd_undo_redo_updates_summary() {
        let mut app = SmbCraftApp::new_headless();
        let _ = app.ctx.run_cmd(Command::AddClient {
            id: Some("c_ur".into()),
            name: "UR".into(),
            company: None,
            email: None,
            notes: None,
        });
        assert_eq!(app.ctx.summary.client_count, 4);
        let _ = app.ctx.run_cmd(Command::Undo);
        assert_eq!(app.ctx.summary.client_count, 3);
        let _ = app.ctx.run_cmd(Command::Redo);
        assert_eq!(app.ctx.summary.client_count, 4);
    }

    #[test]
    fn parse_eur_cents_rejects_nan_inf_and_whitespace() {
        assert_eq!(parse_eur_cents("NaN"), None);
        assert_eq!(parse_eur_cents("inf"), None);
        assert_eq!(parse_eur_cents("   "), None);
        assert_eq!(parse_eur_cents(" 15.25 "), Some(1525));
    }

    #[test]
    fn headless_egui_kittest_english_sidebar_renders() {
        let mut app = SmbCraftApp::new_headless();
        let mut harness = Harness::new_ui(|ui| {
            theme::apply(ui.ctx(), &app.ctx.pal);
            egui::Panel::left("eng_left").show(ui, |ui| app.render_sidebar(ui));
        });
        harness.run();
    }

    #[test]
    fn headless_egui_kittest_command_palette_filtered_renders() {
        let mut app = SmbCraftApp::new_headless();
        app.show_command_palette = true;
        app.palette_filter = "inv".into();
        {
            let mut harness = Harness::new_ui(|ui| {
                theme::apply(ui.ctx(), &app.ctx.pal);
                app.render_modals(ui.ctx());
            });
            harness.run();
        }
        assert!(app
            .palette_actions()
            .iter()
            .any(|(l, _)| l.to_lowercase().contains("inv")));
    }

    #[test]
    fn an_attention_row_opens_the_page_that_settles_it() {
        use egui_kittest::kittest::Queryable as _;

        let mut app = SmbCraftApp::new_headless();
        app.ctx
            .engine
            .set_today(chrono::NaiveDate::from_ymd_opt(2027, 2, 1));
        app.ctx.recompute();
        {
            let mut harness = Harness::builder()
                .with_size(vec2(1280.0, 1400.0))
                .with_context_setup(craft_biz_ui::theme::install_fonts)
                .build_ui(|ui| app.draw(ui));
            harness.run_steps(2);
            let row = harness
                .query_all_by_label_contains("days overdue")
                .find(|n| n.rect().height() > 24.0);
            assert!(row.is_some(), "no overdue invoice on the overview");
            if let Some(row) = row {
                row.click();
            }
            harness.run_steps(2);
        }
        assert_eq!(app.page, Page::Invoices);

        app.ctx.set_role(Role::Stockroom);
        assert!(app.ctx.attention.iter().all(|i| app
            .ctx
            .can_view(crate::subapps::overview::attention_target(i).0)));
    }

    #[test]
    fn the_overview_says_unreadable_and_not_zero_for_a_damaged_craft() {
        use egui_kittest::kittest::Queryable as _;

        let dir = std::env::temp_dir().join(format!("smbcraft_torn_{}", uuid::Uuid::new_v4()));
        assert!(std::fs::create_dir_all(&dir).is_ok());
        let garbage = "not a database".repeat(400);
        assert!(std::fs::write(dir.join("billcraft.db"), garbage).is_ok());
        let smb_db = dir.join("smbcraft.db");
        let mut engine = SmbEngine::new_with_demo();
        engine.set_craft_links(Some(smbcraft_core::CraftLinks {
            bus_root: dir.join("bus"),
            ..smbcraft_core::CraftLinks::for_smb_db(&smb_db)
        }));
        let mut app = SmbCraftApp::with_engine(engine);
        app.ctx.db_path = Some(smb_db);
        app.ctx.recompute();
        app.ctx.refresh_live_metrics();
        {
            let mut harness = Harness::builder()
                .with_size(vec2(1600.0, 1400.0))
                .with_context_setup(craft_biz_ui::theme::install_fonts)
                .build_ui(|ui| app.draw(ui));
            harness.run_steps(2);
            // Paid, outstanding and net cash flow need BillCraft; its tile too.
            assert!(harness.query_all_by_label_contains("Unreadable").count() >= 4);
            assert!(
                harness
                    .query_all_by_label_contains("BillCraft: data cannot be read")
                    .next()
                    .is_some(),
                "the damaged craft is not in the attention list"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn austrian_only_pages_say_so_to_companies_elsewhere() {
        use egui_kittest::kittest::Queryable as _;

        let shown = |app: &mut SmbCraftApp, page: Page| {
            app.goto(page, 0);
            let mut harness = Harness::builder()
                .with_size(vec2(1280.0, 900.0))
                .with_context_setup(craft_biz_ui::theme::install_fonts)
                .build_ui(|ui| app.draw(ui));
            harness.run_steps(2);
            let shown = harness
                .query_all_by_label_contains("Austrian VAT only")
                .next()
                .is_some();
            shown
        };
        let mut app = SmbCraftApp::new_headless();
        assert!(!shown(&mut app, Page::Invoices));
        app.ctx.engine.ws.jurisdiction = smbcraft_core::model::Jurisdiction::UnitedStates;
        app.ctx.engine.ws.currency = smbcraft_core::model::CurrencyCode::Usd;
        assert!(shown(&mut app, Page::Invoices));
        assert!(shown(&mut app, Page::Bookkeeping));
    }

    #[test]
    fn undo_keys_act_on_records_but_leave_text_fields_alone() {
        let mut app = SmbCraftApp::new_headless();
        app.ctx.run_cmd(Command::AddClient {
            id: Some("c_keys".into()),
            name: "Keys".into(),
            company: None,
            email: None,
            notes: None,
        });
        let added = app.ctx.summary.client_count;
        let press = |app: &mut SmbCraftApp, key: Key, typing: bool| {
            let mut text = String::new();
            let mut harness = Harness::new_ui(|ui| {
                app.handle_input(ui.ctx());
                let name = ui.label("Text");
                let field = ui.text_edit_singleline(&mut text).labelled_by(name.id);
                if typing {
                    field.request_focus();
                }
            });
            harness.run_steps(2);
            harness.key_press_modifiers(Modifiers::COMMAND, key);
            harness.run_steps(2);
        };
        press(&mut app, Key::Z, true);
        assert_eq!(app.ctx.summary.client_count, added);
        press(&mut app, Key::Z, false);
        assert_eq!(app.ctx.summary.client_count, added - 1);
        press(&mut app, Key::Y, false);
        assert_eq!(app.ctx.summary.client_count, added);
    }

    #[test]
    fn headless_egui_kittest_folded_in_pages_light_mode() {
        let mut app = SmbCraftApp::new_headless();
        app.ctx.set_skin(Skin::Daylight);
        for p in [
            Page::Accounts,
            Page::Assets,
            Page::Team,
            Page::Wiki,
            Page::Catalog,
        ] {
            app.goto(p, 0);
            render_page_once(&mut app);
        }
    }

    #[test]
    fn headless_egui_kittest_cockpit_light_mode_renders() {
        let mut app = SmbCraftApp::new_headless();
        app.ctx.set_skin(Skin::Daylight);
        for sub in 0..3 {
            app.goto(Page::Cockpit, sub);
            render_page_once(&mut app);
        }
    }

    #[test]
    fn run_cmd_save_snapshot_appends_history() {
        let mut app = SmbCraftApp::new_headless();
        let before = app.ctx.engine.ws.snapshots.len();
        let res = app.ctx.run_cmd(Command::SaveSnapshot {
            note: Some("Board ready".into()),
        });
        assert_eq!(res["ok"], true);
        assert_eq!(app.ctx.engine.ws.snapshots.len(), before + 1);
    }

    #[test]
    fn rbac_stockroom_redirects_away_from_ceo_cockpit_and_renders_sidebar() {
        let mut app = SmbCraftApp::new_headless();
        app.goto(Page::Cockpit, 0);
        app.ctx.engine.set_role(Role::Stockroom);
        app.ensure_allowed_page();
        assert_eq!(app.page, Page::Catalog);
        assert!(!app.can_view_page(Page::Cockpit));
        assert!(!app.can_view_page(Page::Dashboard));
        assert!(!app.can_view_page(Page::Invoices));
        assert!(!app.can_view_page(Page::Accounts));
        assert!(app.can_view_page(Page::Catalog));
        assert!(app.can_view_page(Page::Assets));
        assert!(app.can_view_page(Page::Tasks));
        draw_once(&mut app);
    }

    #[test]
    fn headless_egui_kittest_team_onboarding_and_employee_card() {
        let mut app = SmbCraftApp::new_headless();
        let res = app.ctx.run_cmd(Command::OnboardEmployee {
            name: "Klara".into(),
            role_title: "Stockroom Lead".into(),
            department: Some("Warehouse".into()),
            email: Some("klara@studio.example".into()),
            hourly_rate_cents: 4200,
            rbac_role: Role::Stockroom,
            assign_asset_id: Some("ast_yahboom".into()),
        });
        assert_eq!(res["ok"], true);
        app.crafts.team.selected_member_id =
            res["data"]["member"]["id"].as_str().map(str::to_string);
        for sub in 0..3 {
            app.goto(Page::Team, sub);
            render_page_once(&mut app);
        }
    }

    #[test]
    fn every_page_is_reachable_from_the_subapp_registry() {
        let flat = app_flat();
        for p in Page::ALL {
            assert!(
                flat.iter().any(|s| s.page == p),
                "{p:?} is not reachable from the sidebar"
            );
        }
    }

    fn app_flat() -> Vec<SubPage> {
        SmbCraftApp::new_headless().crafts.flat()
    }

    #[test]
    fn headless_egui_kittest_renders_every_subapp_subpage() {
        for s in app_flat() {
            let mut app = SmbCraftApp::new_headless();
            app.goto(s.page, s.sub);
            assert_eq!((app.page, app.subpage), (s.page, s.sub));
            render_page_once(&mut app);
        }
    }

    #[test]
    fn headless_egui_kittest_setup_funding_dealcraft_and_helm_bus_render() {
        let mut app = SmbCraftApp::new_headless();
        app.goto(Page::Founding, 0);
        assert_eq!((app.page, app.subpage), (Page::Founding, 0));
        render_page_once(&mut app);

        app.goto(Page::Deals, 0);
        assert_eq!((app.page, app.subpage), (Page::Deals, 0));
        render_page_once(&mut app);

        app.goto(Page::Dashboard, 0);
        assert_eq!((app.page, app.subpage), (Page::Dashboard, 0));
        render_page_once(&mut app);
    }

    #[test]
    fn cockpit_and_team_sections_are_distinct_subpages() {
        let flat = app_flat();
        for (page, expected) in [(Page::Cockpit, 3), (Page::Team, 3), (Page::Invoices, 2)] {
            let mut subs: Vec<usize> = flat
                .iter()
                .filter(|s| s.page == page)
                .map(|s| s.sub)
                .collect();
            subs.sort_unstable();
            subs.dedup();
            assert_eq!(subs.len(), expected, "{page:?} sections");
        }
    }

    #[test]
    fn goto_resets_section_when_redirected_by_rbac() {
        let mut app = SmbCraftApp::new_headless();
        app.ctx.engine.set_role(Role::Stockroom);
        app.goto(Page::Cockpit, 2);
        app.ensure_allowed_page();
        assert_eq!(app.subpage, 0);
        assert!(app.can_view_page(app.page));
    }

    #[test]
    fn goto_rejects_sections_a_page_does_not_have() {
        let mut app = SmbCraftApp::new_headless();
        app.goto(Page::Tasks, 7);
        assert_eq!(app.subpage, 0);
    }

    #[test]
    fn full_frame_renders_in_every_layout_and_skin() {
        for layout in Layout::ALL {
            for skin in Skin::ALL {
                let mut app = SmbCraftApp::new_headless();
                app.layout = layout;
                app.ctx.set_skin(skin);
                app.goto(Page::Dashboard, 0);
                draw_once(&mut app);
            }
        }
    }

    /// The ids a driver finds in the window drawn by `f`.
    fn drawn_ids(mut f: impl FnMut(&mut egui::Ui)) -> Vec<String> {
        use egui_kittest::kittest::{By, NodeT as _};
        let mut harness = Harness::builder()
            .with_size(vec2(1360.0, 860.0))
            .with_context_setup(craft_biz_ui::theme::install_fonts)
            .build_ui(|ui| f(ui));
        harness.run_steps(3);
        harness
            .query_all(By::new().predicate(|n| n.author_id().is_some()))
            .filter_map(|n| n.accesskit_node().author_id().map(str::to_string))
            .collect()
    }

    #[test]
    fn a_driver_can_reach_every_craft_in_every_layout_and_language() {
        for layout in Layout::ALL {
            for locale in [AppLocale::English, AppLocale::Deutsch] {
                let mut app = SmbCraftApp::new_headless();
                app.layout = layout;
                app.ctx.locale = locale;
                app.goto(Page::Invoices, 0);
                let crafts = app
                    .entries()
                    .iter()
                    .map(|e| craft_nav_id(e.id))
                    .collect::<Vec<_>>();
                let ids = drawn_ids(|ui| app.draw(ui));
                for wanted in crafts.iter().map(String::as_str).chain([
                    "nav.invoices.0",
                    "page.filter",
                    "view.skin",
                    "view.layout",
                    "status.message",
                    "menu.edit",
                ]) {
                    let found = ids.iter().filter(|id| *id == wanted).count();
                    assert_eq!(found, 1, "{wanted} in {layout:?}/{locale:?}: {ids:?}");
                }
            }
        }
    }

    #[test]
    fn a_driver_can_answer_the_first_run_question() {
        let mut app = SmbCraftApp::with_engine(SmbEngine::new_empty());
        let ids = drawn_ids(|ui| app.render_modals(ui.ctx()));
        for wanted in [
            "welcome.own_company",
            "welcome.explore_demo",
            "welcome.restore",
        ] {
            assert!(ids.iter().any(|id| id == wanted), "{wanted}: {ids:?}");
        }
    }

    #[test]
    fn split_layout_renders_same_page_in_both_panes() {
        let mut app = SmbCraftApp::new_headless();
        app.layout = Layout::Split;
        app.goto(Page::Invoices, 0);
        app.split = (Page::Invoices, 0);
        draw_once(&mut app);
    }

    #[test]
    fn craft_navigation_requests_apply_after_the_frame() {
        let mut app = SmbCraftApp::new_headless();
        app.ctx.navigate(Page::Invoices, 1);
        draw_once(&mut app);
        assert_eq!((app.page, app.subpage), (Page::Invoices, 1));
    }

    #[test]
    fn each_new_role_starts_on_a_page_it_may_open_and_all_its_pages_draw() {
        for (role, start, hidden) in [
            (Role::Bookkeeper, Page::Dashboard, Page::Team),
            (Role::Hr, Page::Tasks, Page::Invoices),
            (Role::TaxAdviser, Page::Dashboard, Page::Tasks),
        ] {
            let mut app = SmbCraftApp::new_headless();
            app.ctx.set_role(role);
            app.ensure_allowed_page();
            assert_eq!(app.page, start, "{role:?}");
            assert!(!app.can_view_page(hidden), "{role:?}");
            for s in app.visible_subpages() {
                app.goto(s.page, s.sub);
                draw_once(&mut app);
                assert_eq!(app.page, s.page, "{role:?}");
            }
        }
    }

    #[test]
    fn step_page_wraps_and_skips_pages_the_role_cannot_open() {
        let mut app = SmbCraftApp::new_headless();
        app.ctx.engine.set_role(Role::Stockroom);
        app.ensure_allowed_page();
        let n = app.visible_subpages().len();
        let start = (app.page, app.subpage);
        for _ in 0..n {
            app.step_page(1);
            assert!(app.can_view_page(app.page));
        }
        assert_eq!(
            (app.page, app.subpage),
            start,
            "a full cycle returns to the start"
        );
        app.step_page(-1);
        app.step_page(1);
        assert_eq!((app.page, app.subpage), start);
    }

    #[test]
    fn demo_seed_waits_for_a_yes_and_keeps_a_copy_of_the_data() {
        use egui_kittest::kittest::Queryable as _;

        let dir = std::env::temp_dir().join(format!("smbcraft_seed_{}", uuid::Uuid::new_v4()));
        assert!(std::fs::create_dir_all(&dir).is_ok());
        let mut app = SmbCraftApp::new_headless();
        app.ctx.db_path = Some(dir.join("smbcraft.db"));
        app.ctx.run_cmd(Command::AddClient {
            id: Some("c_mine".into()),
            name: "Mine".into(),
            company: None,
            email: None,
            notes: None,
        });
        let mine =
            |ws: &smbcraft_core::model::SmbWorkspace| ws.clients.iter().any(|c| c.id == "c_mine");
        for (button, survives) in [("Cancel", true), ("Replace with demo data", false)] {
            app.confirm = Some(Confirm::ResetDemo);
            {
                let mut harness = Harness::builder()
                    .with_size(vec2(1000.0, 700.0))
                    .build_ui(|ui| app.render_modals(ui.ctx()));
                harness.run_steps(3);
                harness.get_by_label(button).click();
                harness.run_steps(3);
            }
            assert_eq!(app.confirm, None);
            assert_eq!(mine(&app.ctx.engine.ws), survives, "after {button}");
        }
        let copies: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        let copy = copies
            .iter()
            .find(|p| p.to_string_lossy().contains("backup"));
        let restored = copy.and_then(|p| SmbEngine::open_or_seed(p).ok());
        assert!(restored.is_some_and(|e| mine(&e.ws)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A company without a name gets the first-run choice; each answer does
    /// what it says and the choice does not come back.
    #[test]
    fn first_run_offers_own_company_or_demo() {
        use egui::vec2;
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;

        for (button, demo) in [("Explore the demo", true), ("Start my company", false)] {
            let mut app = SmbCraftApp::with_engine(SmbEngine::new_empty());
            assert!(app.needs_welcome());
            {
                let mut harness = Harness::builder()
                    .with_size(vec2(1000.0, 700.0))
                    .build_ui(|ui| app.render_modals(ui.ctx()));
                harness.run_steps(3);
                harness.get_by_label(button).click();
                harness.run_steps(3);
            }
            assert!(!app.needs_welcome(), "after {button}");
            assert_eq!(app.ctx.engine.ws.demo, demo, "after {button}");
            assert_eq!(
                app.ctx.engine.ws.accounts.is_empty(),
                !demo,
                "after {button}"
            );
            assert_eq!(app.page == Page::Founding, !demo, "after {button}");
        }
        // The demo company is never asked.
        assert!(!SmbCraftApp::new_headless().needs_welcome());
    }

    /// The ARR / receivables / overdue readout sits right-aligned in the menu bar. At 1280 px
    /// it used to run left over the Help menu ("HeARR: EUR ..." in the v0.3.0 screenshots).
    /// It must stay right of the menus at every width, and still be there when there is room.
    #[test]
    fn top_bar_readout_never_runs_into_the_menus() {
        use egui_kittest::kittest::Queryable as _;

        let tmp_dir =
            std::env::temp_dir().join(format!("smbcraft_topbar_{}", uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let smb_db = tmp_dir.join("smbcraft.db");
        let _ = crate::live_metrics::seed_all_suite_apps(Some(&smb_db));

        let mut app = SmbCraftApp::new_headless();
        app.ctx.db_path = Some(smb_db);
        app.ctx.refresh_live_metrics();
        assert!(
            !app.ctx.live.online.is_empty(),
            "the seeded craft databases must be online, or the readout is never drawn"
        );

        const BAR_BOTTOM: f32 = 48.0;
        let mut readout_seen_at_widest = false;
        for width in [900.0_f32, 1280.0, 1920.0] {
            let mut harness = Harness::builder()
                .with_size(vec2(width, 760.0))
                .with_context_setup(craft_biz_ui::theme::install_fonts)
                .build_ui(|ui| app.draw(ui));
            harness.run_steps(2);

            let menus_right = harness
                .query_all_by_label("Help")
                .map(|n| n.rect())
                .filter(|r| r.top() < BAR_BOTTOM)
                .map(|r| r.right())
                .fold(f32::NEG_INFINITY, f32::max);
            assert!(
                menus_right.is_finite(),
                "no Help menu found in the top bar at {width} px"
            );

            let mut readouts = 0;
            for needle in ["ARR:", "Overdue:", "Net:"] {
                for rect in harness
                    .query_all_by_label_contains(needle)
                    .map(|n| n.rect())
                    .filter(|r| r.top() < BAR_BOTTOM)
                {
                    readouts += 1;
                    assert!(
                        rect.left() >= menus_right - 0.5,
                        "{needle} readout starts at x={} but the menus end at x={menus_right} \
                         ({width} px wide)",
                        rect.left()
                    );
                }
            }
            if width >= 1900.0 {
                readout_seen_at_widest = readouts > 0;
            }
        }
        assert!(
            readout_seen_at_widest,
            "at 1920 px there is room: the readout must be shown, not just hidden everywhere"
        );
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    #[ignore = "Manual GPU screenshot capture for docs/screenshots/"]
    fn capture_doc_screenshots() {
        use smbcraft_core::backup_state::{path_for, BackupState, Place, Target};
        // For a look at other sizes and languages without touching the docs:
        // SMBCRAFT_SHOT_DIR, _WIDTH, _HEIGHT and SMBCRAFT_SHOT_LANG=de.
        let var = |name: &str| std::env::var(name).unwrap_or_default();
        let docs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/screenshots");
        let out_dir = Some(var("SMBCRAFT_SHOT_DIR"))
            .filter(|d| !d.is_empty())
            .map_or(docs, PathBuf::from);
        let width: f32 = var("SMBCRAFT_SHOT_WIDTH").parse().unwrap_or(1280.0);
        let height: f32 = var("SMBCRAFT_SHOT_HEIGHT").parse().unwrap_or(760.0);
        let _ = std::fs::create_dir_all(&out_dir);

        // Relative, because some crafts print the path of their database.
        let tmp_dir =
            PathBuf::from("../../target").join(format!("doc_shots_{}", uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let smb_db = tmp_dir.join("smbcraft.db");
        let _ = crate::live_metrics::seed_all_suite_apps(Some(&smb_db));

        let shots: &[(&str, Skin, Page, usize)] = &[
            (
                "00_overview_midnight.png",
                Skin::Midnight,
                Page::Dashboard,
                0,
            ),
            (
                "00_overview_daylight.png",
                Skin::Daylight,
                Page::Dashboard,
                0,
            ),
            (
                "00_overview_starship.png",
                Skin::StarshipConsole,
                Page::Dashboard,
                0,
            ),
            (
                "00_overview_baroque.png",
                Skin::BaroqueGold,
                Page::Dashboard,
                0,
            ),
            (
                "00_overview_synthwave.png",
                Skin::SynthwaveOutrun,
                Page::Dashboard,
                0,
            ),
            (
                "00_overview_carbon.png",
                Skin::CarbonStudio,
                Page::Dashboard,
                0,
            ),
            (
                "01_helmcraft_studio.png",
                Skin::Midnight,
                Page::Dashboard,
                1,
            ),
            ("02_billcraft.png", Skin::Midnight, Page::Invoices, 0),
            ("03_buchcraft.png", Skin::Midnight, Page::Bookkeeping, 0),
            ("04_spendcraft.png", Skin::Midnight, Page::Expenses, 0),
            ("05_moneycraft.png", Skin::Midnight, Page::Accounts, 0),
            ("06_gaincraft.png", Skin::Midnight, Page::Clients, 0),
            ("07_contractcraft.png", Skin::Midnight, Page::Contracts, 0),
            ("08_assetcraft.png", Skin::Midnight, Page::Assets, 0),
            ("09_stockcraft.png", Skin::Midnight, Page::Catalog, 0),
            ("10_taskcraft.png", Skin::Midnight, Page::Tasks, 0),
            ("11_deskcraft.png", Skin::Midnight, Page::Helpdesk, 0),
            ("12_teamcraft.png", Skin::Midnight, Page::Team, 0),
            ("13_hirecraft.png", Skin::Midnight, Page::Hiring, 0),
            ("14_wikicraft.png", Skin::Midnight, Page::Wiki, 0),
            ("15_formcraft.png", Skin::Midnight, Page::Forms, 0),
            ("16_workflows.png", Skin::Midnight, Page::Workflows, 0),
            ("17_assistant.png", Skin::Midnight, Page::Chat, 0),
            ("18_setupcraft.png", Skin::Midnight, Page::Founding, 0),
            ("19_command_palette.png", Skin::Midnight, Page::Dashboard, 0),
            ("20_treasury.png", Skin::Daylight, Page::Cockpit, 0),
            ("23_backup.png", Skin::Midnight, Page::Backup, 0),
        ];

        // One copy that works and one that was unplugged for days.
        let now = chrono::Utc::now();
        let mut device = Target::new(Place::SecondDevice, "E:\\SMBCraft-Backup");
        device.last_backup = Some(now - chrono::Duration::days(4));
        device.last_test = Some(now - chrono::Duration::days(5));
        let mut server = Target::new(Place::OffSite, "https://backup.example.com/office/");
        server.last_backup = Some(now);
        server.last_test = Some(now);
        let state = BackupState {
            targets: vec![device, server],
            key_confirmed: false,
        };
        assert_eq!(
            state.save(&path_for(&smb_db)).map_err(|e| e.to_string()),
            Ok(())
        );

        let mut engine = SmbEngine::new_with_demo();
        // Linked as in the running app, but to a bus folder of its own.
        engine.set_craft_links(Some(smbcraft_core::CraftLinks {
            bus_root: tmp_dir.join("bus"),
            ..smbcraft_core::CraftLinks::for_smb_db(&smb_db)
        }));
        let mut app = SmbCraftApp::with_engine(engine);
        app.ctx.db_path = Some(smb_db);
        app.ctx.refresh_live_metrics();
        // SMBCRAFT_SHOTS=overview limits the run to matching names.
        let only = var("SMBCRAFT_SHOTS");
        if var("SMBCRAFT_SHOT_LANG") == "de" {
            app.ctx.locale = AppLocale::Deutsch;
        }

        let size = vec2(width, height);
        let details = DETAIL_SHOTS
            .iter()
            .map(|&(name, page, sub, click)| (name, Skin::Midnight, page, sub, click));
        let wanted: Vec<_> = shots
            .iter()
            .map(|&(name, skin, page, sub)| (name, skin, page, sub, ""))
            .chain(details)
            .filter(|s| s.0.contains(&only))
            .collect();

        // These load demo data on a first visit or by button, and say so in a
        // toast. Do it before the real shots.
        let mut loaded = false;
        for (page, click) in [
            (Page::Tasks, ""),
            (Page::Deals, "Load demo data"),
            (Page::Shop, "Seed demo items"),
        ] {
            if wanted.iter().any(|s| s.2 == page) {
                drop(doc_shot(&mut app, size, Skin::Midnight, page, 0, click));
                loaded = true;
            }
        }
        if loaded {
            // A toast stays for 4 seconds.
            std::thread::sleep(std::time::Duration::from_millis(4500));
        }

        for (filename, skin, page, sub, click) in wanted {
            app.show_command_palette = filename.contains("palette");
            app.palette_filter = String::from(if app.show_command_palette { "in" } else { "" });
            let saved = doc_shot(&mut app, size, skin, page, sub, click)
                .render()
                .and_then(|img| img.save(out_dir.join(filename)).map_err(|e| e.to_string()));
            assert_eq!(saved, Ok(()), "{filename}");
        }

        // Closes the databases, or Windows keeps the folder.
        drop(app);
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    /// Closer looks at the embedded crafts: file, page, sub-page and the label
    /// of a tab or button to press first (empty for none).
    const DETAIL_SHOTS: &[(&str, Page, usize, &str)] = &[
        (
            "02b_billcraft_board.png",
            Page::Invoices,
            0,
            "Pipeline Board",
        ),
        ("03b_buchcraft_bank_inbox.png", Page::Bookkeeping, 1, ""),
        ("03c_buchcraft_journal.png", Page::Bookkeeping, 3, ""),
        ("03d_buchcraft_vat.png", Page::Bookkeeping, 6, ""),
        ("04b_spendcraft_trips.png", Page::Expenses, 1, ""),
        ("04c_spendcraft_travel.png", Page::Expenses, 2, ""),
        ("04d_spendcraft_sepa.png", Page::Expenses, 3, ""),
        ("06b_gaincraft_accounts.png", Page::Clients, 0, "Accounts ("),
        ("06c_gaincraft_actions.png", Page::Clients, 0, "CTA cockpit"),
        (
            "07b_contractcraft_list.png",
            Page::Contracts,
            0,
            "All contracts",
        ),
        (
            "07c_contractcraft_templates.png",
            Page::Contracts,
            0,
            "Templates",
        ),
        ("08b_assetcraft_depreciation.png", Page::Assets, 1, ""),
        ("08c_assetcraft_expiries.png", Page::Assets, 3, ""),
        (
            "09b_stockcraft_movements.png",
            Page::Catalog,
            0,
            "Movements",
        ),
        (
            "09c_stockcraft_low_stock.png",
            Page::Catalog,
            0,
            "Low stock (",
        ),
        ("10b_taskcraft_table.png", Page::Tasks, 1, ""),
        ("10c_taskcraft_milestones.png", Page::Tasks, 2, ""),
        ("11b_deskcraft_board.png", Page::Helpdesk, 0, "Board"),
        ("12b_teamcraft_absences.png", Page::Team, 0, "Absences"),
        ("12c_teamcraft_leave.png", Page::Team, 0, "Leave requests"),
        (
            "12d_teamcraft_working_time.png",
            Page::Team,
            0,
            "AZG checks",
        ),
        (
            "13b_hirecraft_candidates.png",
            Page::Hiring,
            0,
            "Candidates Table",
        ),
        ("14b_wikicraft_decisions.png", Page::Wiki, 2, ""),
        ("14c_wikicraft_graph.png", Page::Wiki, 3, ""),
        ("15b_formcraft_nps.png", Page::Forms, 2, ""),
        ("16b_workflow_templates.png", Page::Workflows, 2, ""),
        ("21_dealcraft.png", Page::Deals, 0, ""),
        ("21b_dealcraft_activities.png", Page::Deals, 6, ""),
        ("22_shopcraft.png", Page::Shop, 0, "Register"),
    ];

    /// One settled frame of a page in an egui context of its own.
    fn doc_shot<'a>(
        app: &'a mut SmbCraftApp,
        size: egui::Vec2,
        skin: Skin,
        page: Page,
        sub: usize,
        click: &str,
    ) -> Harness<'a> {
        app.set_skin(skin);
        // Every shot has a new egui context, which has no style yet. The app
        // styles a context only when the skin changes, so make it do so again.
        app.applied_skin = None;
        app.goto(page, sub);
        let mut harness = Harness::builder()
            .with_size(size)
            .with_context_setup(craft_biz_ui::theme::install_fonts)
            .wgpu()
            .build_ui(|ui| app.draw(ui));
        harness.run_steps(6);
        if !click.is_empty() {
            let body = egui::pos2(230.0, 60.0);
            let target = harness
                .query_all_by_label_contains(click)
                .find(|n| n.rect().left() > body.x && n.rect().top() > body.y);
            assert!(target.is_some(), "no {click:?} on {page:?}");
            if let Some(target) = target {
                target.click();
            }
            harness.run_steps(2);
            harness.remove_cursor();
        }
        harness.run_steps(24);
        harness
    }
}
