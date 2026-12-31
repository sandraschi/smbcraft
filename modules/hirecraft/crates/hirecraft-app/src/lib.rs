#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]

use craft_biz::bus::Bus;
use craft_biz_ui::bookend::{self, Bar, Spec};
use craft_biz_ui::kanban::{self, Board, Card, Column};
use craft_biz_ui::menu::Item;
use craft_biz_ui::theme::{self, tokens, Tone};
use craft_biz_ui::widgets;
use eframe::egui::{self, RichText};
use hirecraft_core::*;
use std::path::PathBuf;

pub fn resolve_db(path: Option<PathBuf>) -> PathBuf {
    if let Some(p) = path {
        return p;
    }
    if let Ok(p) = std::env::var("HIRECRAFT_DB") {
        return PathBuf::from(p);
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let dir = PathBuf::from(local).join("hirecraft");
        let _ = std::fs::create_dir_all(&dir);
        return dir.join("hirecraft.db");
    }
    PathBuf::from("hirecraft.db")
}

pub fn default_db() -> PathBuf {
    resolve_db(None)
}

/// Seed the Northwind Traders hiring demo dataset into `path` if no requisitions
/// exist yet. Safe to call repeatedly (idempotent).
pub fn seed_demo_at(path: &std::path::Path) -> Result<usize, String> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let store = HireStore::open(path).map_err(|e| e.to_string())?;
    let existing = store.list_reqs().map_err(|e| e.to_string())?;
    if !existing.is_empty() {
        return Ok(0);
    }
    store.seed_northwind_demo().map_err(|e| e.to_string())
}

/// The craft-biz bus every craft shares: `CRAFT_BIZ_BUS`, else
/// `%LOCALAPPDATA%\craft-biz\bus` (craft-biz `Bus::default_root`), where
/// ShopCraft, BillCraft, StockCraft and TaskCraft read and write.
/// `CRAFT_BUS_DIR`, the variable used here before, still wins when set.
fn resolve_bus() -> Option<Bus> {
    if let Ok(dir) = std::env::var("CRAFT_BUS_DIR") {
        if !dir.trim().is_empty() {
            return Some(Bus::new(PathBuf::from(dir)));
        }
    }
    Some(Bus::new(Bus::default_root()))
}

pub fn run_smoke_checks() -> Result<(), Box<dyn std::error::Error>> {
    let store = HireStore::open_in_memory()?;
    let req = store.create_req("REQ-SMOKE", "Smoke Engineer", "QA", 1, 60000, 80000)?;
    let cand = store.create_candidate(
        "CAND-SMOKE",
        &req.id,
        "Smoke Candidate",
        "smoke@test.at",
        None,
    )?;
    store.add_scorecard(&cand.id, "Interviewer", 5, 5, "strong_hire", "Perfect fit")?;
    let service = HireService::new(store, None);
    service.hire_candidate(&cand.id, 75000)?;
    let hired = service.store().get_candidate(&cand.id)?;
    if hired.stage != CandidateStage::Hired {
        return Err("Candidate stage update failed".into());
    }
    bookend::smoke("HireCraft", env!("CARGO_PKG_VERSION"), "hiring")?;
    println!("smoke: ok (hirecraft-app)");
    Ok(())
}

pub mod suite;

pub struct HireCraftApp {
    service: HireService,
    reqs: Vec<JobRequisition>,
    candidates: Vec<Candidate>,
    stats: HireStats,
    selected: Option<String>,
    notice: String,
    bar: Bar,
    dark: bool,
    lang_de: bool,
    zoom: f32,
    req_id: String,
    req_title: String,
    req_dept: String,
    req_headcount: String,
    req_min: String,
    req_max: String,
    cand_id: String,
    cand_req: String,
    cand_name: String,
    cand_email: String,
    sc_who: String,
    sc_tech: String,
    sc_culture: String,
    sc_rec: String,
    sc_notes: String,
    salary: String,
    show_kanban: bool,
    show_forms: bool,
    /// On the suite shell: no own header and toggle row (the shell has the
    /// rail, the menus and the status bar).
    suite: bool,
}

type HireApp = HireCraftApp;

impl HireCraftApp {
    pub fn open(db_path: PathBuf) -> Result<Self, String> {
        if let Some(parent) = db_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let store = HireStore::open(&db_path)
            .map_err(|e| format!("Failed to open hirecraft DB at {}: {e}", db_path.display()))?;
        Ok(Self::new(HireService::new(store, resolve_bus())))
    }

    pub fn open_default() -> Result<Self, String> {
        Self::open(default_db())
    }

    pub fn set_lang_de(&mut self, de: bool) {
        self.lang_de = de;
    }

    pub fn render_embedded(&mut self, ui: &mut egui::Ui) {
        self.dark = ui.visuals().dark_mode;
        self.render_body(ui, false);
    }

    fn new(service: HireService) -> Self {
        let mut app = Self {
            service,
            reqs: Vec::new(),
            candidates: Vec::new(),
            stats: empty_stats(),
            selected: None,
            notice: String::new(),
            bar: Bar::new(),
            dark: true,
            lang_de: false,
            zoom: 1.0,
            req_id: String::new(),
            req_title: String::new(),
            req_dept: String::new(),
            req_headcount: "1".into(),
            req_min: String::new(),
            req_max: String::new(),
            cand_id: String::new(),
            cand_req: String::new(),
            cand_name: String::new(),
            cand_email: String::new(),
            sc_who: String::new(),
            sc_tech: "4".into(),
            sc_culture: "4".into(),
            sc_rec: "hire".into(),
            sc_notes: String::new(),
            salary: "42000".into(),
            show_kanban: true,
            show_forms: false,
            suite: false,
        };
        app.refresh();
        app
    }

    fn paint_menu(&mut self, ui: &mut egui::Ui) {
        let docs = bookend::repo_docs(env!("CARGO_MANIFEST_DIR"));
        let spec = Spec {
            name: "HireCraft",
            version: env!("CARGO_PKG_VERSION"),
            description: "Requisitions, candidates, scorecards, and the hire cascade.",
            repository: "https://github.com/sandraschi/hirecraft",
            docs: &docs,
            dark: self.dark,
            zoom: self.zoom,
            lang_de: self.lang_de,
            file: vec![
                Item::action(
                    bookend::t(self.lang_de, "Northwind-Demo laden", "Load Northwind demo"),
                    "app.demo",
                ),
                Item::action(
                    bookend::t(self.lang_de, "Aktualisieren", "Refresh"),
                    "app.refresh",
                ),
            ],
            view: Vec::new(),
            middle: Vec::new(),
        };
        let change = self.bar.show(ui, &spec);
        if let Some(dark) = change.dark {
            self.dark = dark;
        }
        if let Some(zoom) = change.zoom {
            self.zoom = zoom;
        }
        if let Some(lang_de) = change.lang_de {
            self.lang_de = lang_de;
        }
        match change.action.as_deref() {
            Some("app.refresh") => {
                self.refresh();
                self.notice = "Refreshed.".into();
            }
            Some("app.demo") => self.load_demo(),
            _ => {}
        }
    }

    fn refresh(&mut self) {
        let store = self.service.store();
        self.reqs = store.list_reqs().unwrap_or_default();
        self.candidates = store.list_candidates(None).unwrap_or_default();
        self.stats = store.stats().unwrap_or_else(|_| empty_stats());
        if self.selected.is_none() {
            self.selected = self.candidates.first().map(|c| c.id.clone());
        }
    }

    fn load_demo(&mut self) {
        match self.service.store().seed_northwind_demo() {
            Ok(n) => {
                self.notice =
                    format!("Loaded {n} labelled Northwind Traders candidates. Nobody is hired.");
                self.refresh();
                if self.selected.is_none() {
                    self.selected = self.candidates.first().map(|c| c.id.clone());
                }
            }
            Err(e) => self.notice = e.to_string(),
        }
    }

    fn create_req(&mut self) {
        let id = self.req_id.trim().to_string();
        let title = self.req_title.trim().to_string();
        let dept = self.req_dept.trim().to_string();
        if id.is_empty() || title.is_empty() || dept.is_empty() {
            self.notice = "Requisition id, title, and department are required.".into();
            return;
        }
        let head = match parse_positive(&self.req_headcount, "headcount") {
            Ok(n) => n,
            Err(e) => {
                self.notice = e;
                return;
            }
        };
        let min = match parse_euros(&self.req_min, "salary min") {
            Ok(n) => n,
            Err(e) => {
                self.notice = e;
                return;
            }
        };
        let max = match parse_euros(&self.req_max, "salary max") {
            Ok(n) => n,
            Err(e) => {
                self.notice = e;
                return;
            }
        };
        if min > max {
            self.notice = "Salary min cannot be above salary max.".into();
            return;
        }
        match self
            .service
            .store()
            .create_req(&id, &title, &dept, head, min, max)
        {
            Ok(_) => {
                self.notice = format!("Requisition {id} opened.");
                self.cand_req = id;
                self.req_id.clear();
                self.req_title.clear();
                self.req_dept.clear();
                self.refresh();
            }
            Err(e) => self.notice = e.to_string(),
        }
    }

    fn create_candidate(&mut self) {
        let id = self.cand_id.trim().to_string();
        let req = self.cand_req.trim().to_string();
        let name = self.cand_name.trim().to_string();
        let email = self.cand_email.trim().to_string();
        if id.is_empty() || req.is_empty() || name.is_empty() || email.is_empty() {
            self.notice = "Candidate id, requisition, name, and email are required.".into();
            return;
        }
        match self
            .service
            .store()
            .create_candidate(&id, &req, &name, &email, None)
        {
            Ok(_) => {
                self.notice = format!("Candidate {id} added at applied.");
                self.cand_id.clear();
                self.cand_name.clear();
                self.cand_email.clear();
                self.selected = Some(id);
                self.refresh();
            }
            Err(e) => self.notice = e.to_string(),
        }
    }

    fn add_scorecard(&mut self) {
        let Some(id) = self.selected.clone() else {
            self.notice = "Select a candidate first.".into();
            return;
        };
        let who = self.sc_who.trim().to_string();
        if who.is_empty() {
            self.notice = "Scorecard needs an interviewer name.".into();
            return;
        }
        let tech = match parse_score(&self.sc_tech) {
            Ok(n) => n,
            Err(e) => {
                self.notice = e;
                return;
            }
        };
        let culture = match parse_score(&self.sc_culture) {
            Ok(n) => n,
            Err(e) => {
                self.notice = e;
                return;
            }
        };
        let rec = self.sc_rec.trim().to_string();
        let notes = self.sc_notes.trim().to_string();
        match self
            .service
            .store()
            .add_scorecard(&id, &who, tech, culture, &rec, &notes)
        {
            Ok(_) => {
                self.notice = format!("Scorecard saved for {id}.");
                self.sc_notes.clear();
                self.refresh();
            }
            Err(e) => self.notice = e.to_string(),
        }
    }

    fn set_stage(&mut self, stage: CandidateStage, salary: Option<i64>) {
        let Some(id) = self.selected.clone() else {
            self.notice = "Select a candidate first.".into();
            return;
        };
        match self
            .service
            .store()
            .update_candidate_stage(&id, stage, salary)
        {
            Ok(()) => {
                self.notice = format!("{id} moved to {}.", stage.as_str());
                self.refresh();
            }
            Err(e) => self.notice = e.to_string(),
        }
    }

    fn paint_detail(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.selected.clone() else {
            ui.heading(bookend::t(self.lang_de, "Bewerber", "Candidate"));
            ui.label("Add or open a candidate. Hire writes the cascade to contract, team, and asset inboxes.");
            return;
        };
        let Ok(c) = self.service.store().get_candidate(&id) else {
            ui.label("That candidate is no longer in the file.");
            return;
        };
        ui.heading(&c.name);
        ui.label(&c.email);
        ui.label(format!("{}  req {}", c.stage.as_str(), c.req_id));
        ui.label(format!("Scorecard average {:.1} / 5", c.scorecard_avg));
        if let Some(note) = &c.notes {
            ui.label(note);
        }
        if let Some(sal) = c.offered_salary_eur {
            ui.label(format!("Offered {sal} EUR"));
        }
        ui.separator();
        ui.label(RichText::new("Stage").strong());
        ui.horizontal(|ui| {
            if ui.button("Screening").clicked() {
                self.set_stage(CandidateStage::Screening, None);
            }
            if ui.button("Interview").clicked() {
                self.set_stage(CandidateStage::Interview, None);
            }
            if ui.button("Offer").clicked() {
                let salary = parse_euros(&self.salary, "salary").ok();
                self.set_stage(CandidateStage::Offer, salary);
            }
            if ui.button("Reject").clicked() {
                self.set_stage(CandidateStage::Rejected, None);
            }
        });
        ui.separator();
        ui.label(RichText::new("Scorecard (1 to 5)").strong());
        ui.horizontal_wrapped(|ui| {
            field(ui, "Interviewer", &mut self.sc_who, 100.0);
            field(ui, "Tech", &mut self.sc_tech, 28.0);
            field(ui, "Culture", &mut self.sc_culture, 28.0);
        });
        ui.horizontal_wrapped(|ui| {
            field(ui, "Recommendation", &mut self.sc_rec, 84.0);
            field(ui, "Notes", &mut self.sc_notes, 130.0);
            if ui.button("Save scorecard").clicked() {
                self.add_scorecard();
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            field(ui, "Salary EUR", &mut self.salary, 80.0);
            if ui.button("Hire").clicked() {
                self.hire();
            }
        });
        ui.label("Hire notifies contractcraft, teamcraft, and assetcraft. Stage buttons do not.");
    }

    fn hire(&mut self) {
        let Some(id) = self.selected.clone() else {
            self.notice = "Select a candidate first.".into();
            return;
        };
        let salary = match parse_euros(&self.salary, "salary") {
            Ok(n) => n,
            Err(e) => {
                self.notice = e;
                return;
            }
        };
        match self.service.hire_candidate(&id, salary) {
            Ok(_) => {
                self.notice = format!("{id} hired at {salary} EUR. Contract, team, and asset inboxes were notified when the bus is available.");
                self.refresh();
            }
            Err(e) => self.notice = e.to_string(),
        }
    }
}

impl eframe::App for HireApp {
    /// This window has no central panel, so the clear colour is its background.
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        theme::apply(ui.ctx(), self.dark);
        self.paint_menu(ui);
        self.render_body(ui, true);
    }
}

impl HireApp {
    fn render_body(&mut self, ui: &mut egui::Ui, standalone: bool) {
        let accent = tokens(self.dark).accent;
        if !self.suite {
            ui.horizontal(|ui| {
            ui.heading(RichText::new("HireCraft").strong().color(accent));
            ui.separator();
            ui.label("Open a requisition, add a candidate, score them, then hire. Demo people are labelled DEMO.");
            if standalone {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if self.dark { "Light theme" } else { "Dark theme" };
                    if ui.button(label).clicked() {
                        self.dark = !self.dark;
                        theme::apply(ui.ctx(), self.dark);
                    }
                });
            }
        });
        }
        if !self.notice.is_empty() {
            ui.label(RichText::new(&self.notice).color(accent));
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            widgets::kpi(
                ui,
                "Open Reqs",
                &self.stats.open_reqs.to_string(),
                Some(("Active roles", Tone::Info)),
            );
            widgets::kpi(
                ui,
                "Pipeline",
                &self.stats.total_candidates.to_string(),
                Some(("Total candidates", Tone::Info)),
            );
            widgets::kpi(
                ui,
                "Interviewing",
                &self.stats.interviewing_count.to_string(),
                Some(("In review", Tone::Warn)),
            );
            widgets::kpi(
                ui,
                "Offers",
                &self.stats.offer_count.to_string(),
                Some(("Pending sign", Tone::Ok)),
            );
            widgets::kpi(
                ui,
                "Hired",
                &self.stats.hired_count.to_string(),
                Some(("Onboarded", Tone::Ok)),
            );
        });
        ui.add_space(4.0);
        if !self.suite {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(self.show_kanban, "Pipeline Board")
                    .clicked()
                {
                    self.show_kanban = true;
                }
                if ui
                    .selectable_label(!self.show_kanban, "Candidates Table")
                    .clicked()
                {
                    self.show_kanban = false;
                }
                ui.separator();
                if ui
                    .selectable_label(self.show_forms, "+ New Req / Candidate")
                    .clicked()
                {
                    self.show_forms = !self.show_forms;
                }
                if ui.button("Load Northwind demo").clicked() {
                    self.load_demo();
                }
            });
            ui.separator();
        }
        ui.columns(2, |cols| {
            cols[0].vertical(|ui| {
                if self.show_forms || self.candidates.is_empty() {
                    widgets::card(ui, |ui| {
                        ui.heading(bookend::t(self.lang_de, "Neue Stelle", "New requisition"));
                        ui.horizontal_wrapped(|ui| {
                            field(ui, "Id", &mut self.req_id, 72.0);
                            field(ui, "Title", &mut self.req_title, 130.0);
                            field(ui, "Department", &mut self.req_dept, 90.0);
                        });
                        ui.horizontal_wrapped(|ui| {
                            field(ui, "Headcount", &mut self.req_headcount, 40.0);
                            field(ui, "Min EUR", &mut self.req_min, 64.0);
                            field(ui, "Max EUR", &mut self.req_max, 64.0);
                            if ui.button("Open requisition").clicked() {
                                self.create_req();
                            }
                        });
                        ui.add_space(4.0);
                        ui.heading(bookend::t(self.lang_de, "Neuer Bewerber", "New candidate"));
                        ui.horizontal_wrapped(|ui| {
                            field(ui, "Id", &mut self.cand_id, 72.0);
                            field(ui, "Req", &mut self.cand_req, 72.0);
                            field(ui, "Name", &mut self.cand_name, 120.0);
                            field(ui, "Email", &mut self.cand_email, 130.0);
                        });
                        if ui.button("Add candidate").clicked() {
                            self.create_candidate();
                        }
                    });
                    ui.add_space(6.0);
                }

                if self.candidates.is_empty() {
                    widgets::empty_state(
                        ui,
                        "No Candidates in Pipeline",
                        "Add a requisition and candidate above, or click 'Load Northwind demo' to inspect the recruiting pipeline.",
                    );
                } else if self.show_kanban {
                    widgets::card(ui, |ui| {
                        ui.heading(bookend::t(
                            self.lang_de,
                            "Recruiting-Pipeline",
                            "Recruiting Pipeline",
                        ));
                        ui.add_space(4.0);
                        let columns = vec![
                            Column::new("applied", "Applied", Tone::Info),
                            Column::new("screening", "Screening", Tone::Info),
                            Column::new("interview", "Interview", Tone::Warn),
                            Column::new("offer", "Offer", Tone::Ok),
                            Column::new("hired", "Hired", Tone::Ok),
                        ];
                        let cards: Vec<Card> = self
                            .candidates
                            .iter()
                            .filter(|c| c.stage != CandidateStage::Rejected)
                            .map(|c| {
                                let (col, accent) = match c.stage {
                                    CandidateStage::Applied => ("applied", Tone::Info),
                                    CandidateStage::Screening => ("screening", Tone::Info),
                                    CandidateStage::Interview => ("interview", Tone::Warn),
                                    CandidateStage::Offer => ("offer", Tone::Ok),
                                    CandidateStage::Hired => ("hired", Tone::Ok),
                                    CandidateStage::Rejected => ("applied", Tone::Danger),
                                };
                                Card {
                                    id: c.id.clone(),
                                    column: col.into(),
                                    lane: String::new(),
                                    key: c.req_id.clone(),
                                    title: c.name.clone(),
                                    tags: Vec::new(),
                                    accent,
                                    badge: Some((format!("{:.1}/5", c.scorecard_avg), accent)),
                                    assignee: None,
                                    meta: vec![c.email.clone()],
                                    blocked: None,
                                    done: c.stage == CandidateStage::Hired,
                                }
                            })
                            .collect();
                        let rule = |_c: &Card, to: &str| -> Result<(), String> {
                            if to == "hired" {
                                Err("Use the Hire button with salary to trigger the contract/team/asset cascade.".into())
                            } else {
                                Ok(())
                            }
                        };
                        let events = {
                            let r: kanban::Rule = &rule;
                            Board::new("hirecraft_pipeline", &columns, &cards)
                                .rule(r)
                                .add_buttons(false)
                                .selected(self.selected.as_deref())
                                .show(ui)
                        };
                        for ev in events {
                            match ev {
                                kanban::Event::Select(id) | kanban::Event::Open(id) => {
                                    self.selected = Some(id);
                                }
                                kanban::Event::Moved { card, to, from, .. } if to != from => {
                                    let st = match to.as_str() {
                                        "applied" => Some(CandidateStage::Applied),
                                        "screening" => Some(CandidateStage::Screening),
                                        "interview" => Some(CandidateStage::Interview),
                                        "offer" => Some(CandidateStage::Offer),
                                        _ => None,
                                    };
                                    if let Some(stage) = st {
                                        self.selected = Some(card);
                                        let salary = parse_euros(&self.salary, "salary").ok();
                                        self.set_stage(stage, salary);
                                    }
                                }
                                kanban::Event::Refused { reason, card, .. } => {
                                    self.notice = format!("{card}: {reason}");
                                }
                                _ => {}
                            }
                        }
                    });
                } else {
                    widgets::card(ui, |ui| {
                        ui.heading(bookend::t(self.lang_de, "Bewerber", "Candidates"));
                        egui::ScrollArea::both().max_height(240.0).show(ui, |ui| {
                            egui::Grid::new("cand_grid")
                                .striped(true)
                                .min_col_width(64.0)
                                .show(ui, |ui| {
                                    ui.label(RichText::new("Id").strong());
                                    ui.label(RichText::new("Name").strong());
                                    ui.label(RichText::new("Req").strong());
                                    ui.label(RichText::new("Stage").strong());
                                    ui.label(RichText::new("Score").strong());
                                    ui.label("");
                                    ui.end_row();
                                    let mut pick = None;
                                    for c in &self.candidates {
                                        ui.label(&c.id);
                                        ui.label(&c.name);
                                        ui.label(&c.req_id);
                                        let tone = match c.stage {
                                            CandidateStage::Hired | CandidateStage::Offer => Tone::Ok,
                                            CandidateStage::Interview => Tone::Warn,
                                            CandidateStage::Rejected => Tone::Danger,
                                            _ => Tone::Info,
                                        };
                                        widgets::pill(ui, c.stage.as_str(), tone);
                                        ui.label(format!("{:.1}", c.scorecard_avg));
                                        if ui.button("Open").clicked() {
                                            pick = Some(c.id.clone());
                                        }
                                        ui.end_row();
                                    }
                                    if let Some(id) = pick {
                                        self.selected = Some(id);
                                    }
                                });
                        });
                    });
                }

                ui.add_space(6.0);
                widgets::card(ui, |ui| {
                    ui.heading(bookend::t(
                        self.lang_de,
                        "Offene Stellen",
                        "Open requisitions",
                    ));
                    for r in &self.reqs {
                        ui.horizontal_wrapped(|ui| {
                            widgets::pill(ui, &r.id, Tone::Info);
                            ui.label(RichText::new(&r.title).strong());
                            ui.label(format!(
                                "{} | {} seats | {}-{} EUR",
                                r.department, r.target_headcount, r.salary_min_eur, r.salary_max_eur
                            ));
                        });
                    }
                });
            });
            cols[1].vertical(|ui| {
                widgets::card(ui, |ui| {
                    self.paint_detail(ui);
                });
            });
        });
    }
}

fn empty_stats() -> HireStats {
    HireStats {
        open_reqs: 0,
        total_candidates: 0,
        interviewing_count: 0,
        offer_count: 0,
        hired_count: 0,
    }
}

fn field(ui: &mut egui::Ui, name: &str, value: &mut String, width: f32) {
    let lbl = ui.label(name);
    ui.add(egui::TextEdit::singleline(value).desired_width(width))
        .labelled_by(lbl.id);
}

fn parse_positive(raw: &str, label: &str) -> Result<usize, String> {
    let n: usize = raw
        .trim()
        .parse()
        .map_err(|_| format!("{label} must be a whole number"))?;
    if n == 0 {
        return Err(format!("{label} must be at least 1"));
    }
    Ok(n)
}

fn parse_euros(raw: &str, label: &str) -> Result<i64, String> {
    let n: i64 = raw
        .trim()
        .parse()
        .map_err(|_| format!("{label} must be a whole number of euros"))?;
    if n <= 0 {
        return Err(format!("{label} must be greater than zero"));
    }
    Ok(n)
}

fn parse_score(raw: &str) -> Result<i32, String> {
    let n: i32 = raw
        .trim()
        .parse()
        .map_err(|_| "score must be a whole number".to_string())?;
    if !(1..=5).contains(&n) {
        return Err("score must be from 1 to 5".into());
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn salary_and_score_parse() -> Result<(), String> {
        if parse_euros("42000", "salary")? != 42000 {
            return Err("euros".into());
        }
        if parse_score("4")? != 4 || parse_score("6").is_ok() {
            return Err("score".into());
        }
        if parse_positive("2", "headcount")? != 2 || parse_positive("0", "headcount").is_ok() {
            return Err("headcount".into());
        }
        Ok(())
    }
}
