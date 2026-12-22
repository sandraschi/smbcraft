//! The SMBCraft shell: menus, the four navigation layouts, command palette,
//! keyboard shortcuts, status bar and preference persistence. Page content is
//! drawn by the crafts in `subapps`.

use crate::context::{AppLocale, Page, SmbContext};
use crate::prefs::{self, Layout, UiPrefs};
use crate::subapps::{Crafts, SubPage};
use crate::ui::theme::{self, Skin};
use crate::ui::widgets;
use eframe::egui::{
    self, vec2, CornerRadius, Key, KeyboardShortcut, Margin, Modifiers, RichText, Stroke,
};
use smbcraft_core::auth::{Permission, Role};
use smbcraft_core::model::InvoiceStatus;
use smbcraft_core::{Command, SmbEngine};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq)]
enum PaletteAction {
    Go(Page, usize),
    Layout(Layout),
    Skin(Skin),
    Locale(AppLocale),
}

/// An action that replaces data, waiting for the user's yes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Confirm {
    ResetDemo,
    SeedAll,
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
    zoom: f32,
    prefs_path: Option<PathBuf>,
    saved_prefs: Option<UiPrefs>,
    applied_skin: Option<Skin>,
    palette_focus: bool,
    reveal_active: bool,
}

impl SmbCraftApp {
    pub fn new_with_db(
        cc: &eframe::CreationContext<'_>,
        db_path: PathBuf,
        role: Role,
        role_locked: bool,
    ) -> Self {
        let (mut engine, status) = match SmbEngine::open_or_seed(&db_path) {
            // Workflows read and write the embedded crafts' data next to it.
            Ok(mut eng) => {
                eng.set_craft_links(Some(smbcraft_core::CraftLinks::for_smb_db(&db_path)));
                (
                    eng,
                    format!("Ready ({}) - DB: {}", role.label(), db_path.display()),
                )
            }
            Err(err) => (
                SmbEngine::new_with_demo(),
                format!("DB open error ({err}); running in-memory"),
            ),
        };
        engine.set_role(role);
        let mut app = Self::with_engine(engine);
        app.ctx.status_message = status;
        app.ctx.db_path = Some(db_path.clone());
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
        cc.egui_ctx.set_zoom_factor(app.zoom);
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
            zoom: 1.0,
            prefs_path: None,
            saved_prefs: None,
            applied_skin: None,
            palette_focus: false,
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
        if wheel.abs() > 0.1 {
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
            self.show_command_palette = !self.show_command_palette;
            self.palette_focus = self.show_command_palette;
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
            });
            ui.menu_button(loc.t("Edit"), |ui| {
                if ui
                    .add_enabled(self.ctx.engine.can_undo(), egui::Button::new(loc.t("Undo")))
                    .clicked()
                {
                    let _ = self.ctx.run_cmd(Command::Undo);
                    ui.close();
                }
                if ui
                    .add_enabled(self.ctx.engine.can_redo(), egui::Button::new(loc.t("Redo")))
                    .clicked()
                {
                    let _ = self.ctx.run_cmd(Command::Redo);
                    ui.close();
                }
            });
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
            });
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
            });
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
            });
            ui.menu_button(loc.t("Commands"), |ui| {
                if ui.button(loc.t("Command Palette (Ctrl+K)")).clicked() {
                    self.show_command_palette = true;
                    self.palette_focus = true;
                    ui.close();
                }
                if ui.button(loc.t("Refresh P&L Summary")).clicked() {
                    let _ = self.ctx.run_cmd(Command::Summary);
                    let net = self.ctx.money(self.ctx.summary.net_cashflow_cents);
                    self.ctx.status(format!("Net Cashflow: {net}"));
                    ui.close();
                }
            });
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
            });
            ui.menu_button(loc.t("Help"), |ui| {
                if ui.button(loc.t("Command Palette (Ctrl+K)")).clicked() {
                    self.show_command_palette = true;
                    self.palette_focus = true;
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
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::theme_toggle_button(ui, &self.ctx.pal) {
                    let target = if self.ctx.pal.dark {
                        Skin::Daylight
                    } else {
                        Skin::Midnight
                    };
                    self.set_skin(target);
                }
                let mut skin = self.ctx.skin;
                let skin_resp = egui::ComboBox::from_id_salt("top_skin_pick")
                    .selected_text(skin.label())
                    .width(148.0)
                    .show_ui(ui, |ui| {
                        for s in Skin::ALL {
                            ui.selectable_value(&mut skin, s, s.label());
                        }
                    })
                    .response;
                skin_resp
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Skin"));
                if skin != self.ctx.skin {
                    self.set_skin(skin);
                }
                if ui
                    .button(self.layout.label())
                    .on_hover_text(loc.t("Next layout (Ctrl+Shift+L)"))
                    .clicked()
                {
                    self.set_layout(self.layout.next());
                }
                if self.role_locked {
                    ui.small(format!("Role: {} (locked)", self.ctx.engine.role().label()));
                } else {
                    let mut role = self.ctx.engine.role();
                    egui::ComboBox::from_label("Role")
                        .selected_text(role.label())
                        .show_ui(ui, |ui| {
                            for &r in Role::all() {
                                ui.selectable_value(&mut role, r, r.label());
                            }
                        });
                    if role != self.ctx.engine.role() {
                        self.ctx.set_role(role);
                        self.ensure_allowed_page();
                        self.ctx
                            .status(format!("Switched active role to {}", role.label()));
                    }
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
                    if self.ctx.live.sources_online > 0 {
                        let overdue = format!(
                            "Overdue: {}",
                            smbcraft_core::model::format_money(
                                self.ctx.live.bill_overdue_cents,
                                cur
                            )
                        );
                        if self.ctx.live.bill_overdue_cents > 0 && fits_in_bar(ui, &overdue) {
                            ui.label(RichText::new(overdue).color(self.ctx.pal.bad).strong());
                        }
                        let readout = format!(
                            "ARR: {} | Recv: {}",
                            smbcraft_core::model::format_money(self.ctx.live.gain_arr_cents, cur),
                            smbcraft_core::model::format_money(
                                self.ctx.live.bill_receivables_cents,
                                cur
                            ),
                        );
                        if fits_in_bar(ui, &readout) {
                            ui.label(readout);
                        }
                    } else {
                        let net = format!(
                            "Net: {}",
                            smbcraft_core::model::format_money(
                                self.ctx.summary.net_cashflow_cents,
                                cur
                            )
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
        let pal = self.ctx.pal;
        let loc = self.ctx.locale;
        ui.horizontal(|ui| {
            let problem = self
                .ctx
                .save_error
                .as_ref()
                .or(self.ctx.status_error.then_some(&self.ctx.status_message));
            match problem {
                Some(text) => {
                    widgets::badge(ui, &pal, loc.t("Problem"), pal.bad);
                    ui.label(RichText::new(text).color(pal.text));
                }
                None => {
                    ui.label(RichText::new(&self.ctx.status_message).color(pal.text));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} · {} · {} · {:.0}%",
                        self.ctx.engine.role().label(),
                        self.ctx.skin.label(),
                        self.layout.label(),
                        self.zoom * 100.0
                    ))
                    .size(12.0)
                    .color(pal.muted),
                );
            });
        });
    }

    fn search_box(&mut self, ui: &mut egui::Ui, width: f32) {
        let loc = self.ctx.locale;
        let hint = self.ctx.t("Filter this page...");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.ctx.search_query)
                    .desired_width(width)
                    .hint_text(hint),
            );
            if !self.ctx.search_query.is_empty() && ui.small_button(loc.t("Clear")).clicked() {
                self.ctx.search_query.clear();
            }
        });
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui) {
        let pal = self.ctx.pal;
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
        self.search_box(ui, ui.available_width() - 60.0);
        ui.add_space(6.0);
        let entries = self.entries();
        let reveal = std::mem::take(&mut self.reveal_active);
        let mut nav: Option<(Page, usize)> = None;
        egui::ScrollArea::vertical()
            .id_salt("sidebar_scroll")
            .show(ui, |ui| {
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
                    let header = if e.badge > 0 {
                        RichText::new(format!("{}  ({})", e.title, e.badge))
                            .strong()
                            .color(pal.warn)
                    } else {
                        RichText::new(e.title).strong().color(if has_active {
                            pal.text
                        } else {
                            pal.muted
                        })
                    };
                    let mut ch = egui::CollapsingHeader::new(header)
                        .id_salt(e.id)
                        .default_open(has_active);
                    if reveal {
                        ch = ch.open(Some(has_active));
                    }
                    ch.show(ui, |ui| {
                        for s in &e.pages {
                            let resp =
                                ui.selectable_label(self.is_active(s), s.label(self.ctx.locale));
                            if resp.clicked() {
                                nav = Some((s.page, s.sub));
                            }
                        }
                    });
                }
                ui.add_space(8.0);
                ui.separator();
                let s = &self.ctx.summary;
                ui.label(
                    RichText::new(format!("Role: {}", self.ctx.engine.role().label())).strong(),
                );
                let role = self.ctx.engine.role();
                if self.ctx.live.sources_online > 0 {
                    let live = &self.ctx.live;
                    if role.has(Permission::ViewInvoices) {
                        ui.label(
                            RichText::new(format!(
                                "{} accounts | {} open inv",
                                live.gain_active_accounts, live.bill_open_invoices
                            ))
                            .size(12.0)
                            .color(pal.muted),
                        );
                    }
                    if role.has(Permission::ViewTasks) {
                        ui.label(
                            RichText::new(format!(
                                "{} open issues | {} tickets",
                                live.task_open_issues, live.desk_open_tickets
                            ))
                            .size(12.0)
                            .color(pal.muted),
                        );
                    }
                    if role.has(Permission::ViewCatalog) {
                        ui.label(
                            RichText::new(format!(
                                "{} low SKU | {} assets",
                                live.stock_low_items, live.asset_total
                            ))
                            .size(12.0)
                            .color(pal.muted),
                        );
                    }
                } else {
                    if role.has(Permission::ViewInvoices) {
                        ui.label(
                            RichText::new(format!(
                                "{} clients | {} invoices",
                                s.client_count, s.invoice_count
                            ))
                            .size(12.0)
                            .color(pal.muted),
                        );
                    }
                    if role.has(Permission::ViewTasks) {
                        ui.label(
                            RichText::new(format!("{} open tasks", s.open_task_count))
                                .size(12.0)
                                .color(pal.muted),
                        );
                    }
                    if role.has(Permission::ViewCatalog) {
                        ui.label(
                            RichText::new(format!("{} SKUs in catalog", s.product_count))
                                .size(12.0)
                                .color(pal.muted),
                        );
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
                if ui.add(btn).on_hover_text(e.title).clicked() {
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
        widgets::page_header(ui, &pal, craft, title, accent);
        if !self.ctx.can_view(page) {
            widgets::empty_state(ui, &pal, self.ctx.t("Your role cannot open this page."));
            return;
        }
        self.crafts
            .owner_mut(page)
            .render(ui, page, sub, &mut self.ctx);
    }

    fn palette_actions(&self) -> Vec<(String, PaletteAction)> {
        let locale = self.ctx.locale;
        let mut out: Vec<(String, PaletteAction)> = self
            .visible_subpages()
            .into_iter()
            .map(|s| {
                let (c, t) = self.crafts.titles(s.page, s.sub, locale);
                (format!("Go to {c} / {t}"), PaletteAction::Go(s.page, s.sub))
            })
            .collect();
        out.extend(
            Layout::ALL
                .iter()
                .map(|l| (format!("Layout: {}", l.label()), PaletteAction::Layout(*l))),
        );
        out.extend(
            Skin::ALL
                .iter()
                .map(|s| (format!("Skin: {}", s.label()), PaletteAction::Skin(*s))),
        );
        out.push((
            "Language: English".into(),
            PaletteAction::Locale(AppLocale::English),
        ));
        out.push((
            "Sprache: Deutsch".into(),
            PaletteAction::Locale(AppLocale::Deutsch),
        ));
        out
    }

    fn run_palette(&mut self, a: PaletteAction) {
        match a {
            PaletteAction::Go(p, s) => self.goto(p, s),
            PaletteAction::Layout(l) => self.set_layout(l),
            PaletteAction::Skin(s) => self.set_skin(s),
            PaletteAction::Locale(l) => self.ctx.locale = l,
        }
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
        let shown = egui::Modal::new(egui::Id::new("confirm_action")).show(ectx, |ui| {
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

    fn render_modals(&mut self, ectx: &egui::Context) {
        let loc = self.ctx.locale;
        self.render_confirm(ectx);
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
        if self.show_command_palette {
            let mut open = true;
            let mut chosen: Option<PaletteAction> = None;
            let actions = self.palette_actions();
            egui::Window::new(loc.t("Command Palette"))
                .collapsible(false)
                .resizable(false)
                .default_width(420.0)
                .anchor(egui::Align2::CENTER_TOP, vec2(0.0, 80.0))
                .open(&mut open)
                .show(ectx, |ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.palette_filter)
                            .desired_width(f32::INFINITY)
                            .hint_text(loc.t("Type to filter, Enter runs the first match")),
                    );
                    if std::mem::take(&mut self.palette_focus) {
                        resp.request_focus();
                    }
                    ui.separator();
                    let f = self.palette_filter.to_lowercase();
                    let matches: Vec<_> = actions
                        .iter()
                        .filter(|(l, _)| f.is_empty() || l.to_lowercase().contains(&f))
                        .collect();
                    let fleet_hits: Vec<_> = if f.len() >= 2 {
                        crate::live_metrics::search_live_fleet(self.ctx.db_path.as_deref(), &f, 10)
                            .into_iter()
                            .filter(|h| self.ctx.can_view(h.page))
                            .collect()
                    } else {
                        Vec::new()
                    };
                    if ui.input(|i| i.key_pressed(Key::Enter)) {
                        chosen = matches.first().map(|m| m.1).or_else(|| {
                            fleet_hits.first().map(|h| PaletteAction::Go(h.page, h.sub))
                        });
                    }
                    egui::ScrollArea::vertical()
                        .max_height(320.0)
                        .show(ui, |ui| {
                            for (label, a) in &matches {
                                if ui.selectable_label(false, label.as_str()).clicked() {
                                    chosen = Some(*a);
                                }
                            }
                            if !fleet_hits.is_empty() {
                                ui.add_space(6.0);
                                ui.separator();
                                ui.label(
                                    RichText::new(loc.t("LIVE CRAFT RECORDS"))
                                        .size(10.5)
                                        .strong()
                                        .color(self.ctx.pal.muted),
                                );
                                for h in &fleet_hits {
                                    let row = format!("[{}] {} ({})", h.craft, h.title, h.detail);
                                    if ui.selectable_label(false, row).clicked() {
                                        self.ctx.search_query = self.palette_filter.clone();
                                        chosen = Some(PaletteAction::Go(h.page, h.sub));
                                    }
                                }
                            }
                            if matches.is_empty() && fleet_hits.is_empty() {
                                ui.label(loc.t("No matching command or record."));
                            }
                        });
                });
            if ectx.input(|i| i.key_pressed(Key::Escape)) {
                open = false;
            }
            if let Some(a) = chosen {
                self.run_palette(a);
                open = false;
            }
            if !open {
                self.palette_filter.clear();
            }
            self.show_command_palette = open;
        }
    }
}

impl eframe::App for SmbCraftApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.ctx.maybe_refresh_live_metrics();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::parse_eur_cents;
    use egui_kittest::Harness;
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
            app.ctx.live.sources_online > 0,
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
        let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("docs")
            .join("screenshots");
        let _ = std::fs::create_dir_all(&out_dir);

        let tmp_dir =
            std::env::temp_dir().join(format!("smbcraft_doc_shots_{}", uuid::Uuid::new_v4()));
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
                "00_overview_lcars.png",
                Skin::LcarsStarfleet,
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
        ];

        let mut app = SmbCraftApp::new_headless();
        app.ctx.db_path = Some(smb_db);
        app.ctx.refresh_live_metrics();

        for &(filename, skin, page, sub) in shots {
            app.set_skin(skin);
            app.goto(page, sub);
            let mut harness = Harness::builder()
                .with_size(vec2(1280.0, 760.0))
                .with_context_setup(craft_biz_ui::theme::install_fonts)
                .wgpu()
                .build_ui(|ui| app.draw(ui));
            harness.run_steps(2);
            if let Ok(img) = harness.render() {
                let _ = img.save(out_dir.join(filename));
            }
        }

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
