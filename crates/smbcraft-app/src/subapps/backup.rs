//! Backup page: set up two copies, see their state, test and restore them. The
//! jobs run on a thread of their own; [`BackupPage::tick`] starts the ones
//! that are due and collects results, whatever page is open.

use crate::context::SmbContext;
use crate::ui::theme::Palette;
use crate::ui::widgets;
use chrono::{DateTime, Local, Utc};
use eframe::egui::{self, RichText, TextEdit, Ui};
use smbcraft_backup::job::{self, Restored, Which};
use smbcraft_backup::key::{self, Login};
use smbcraft_backup::repo::{is_server, Access, Snapshot};
use smbcraft_backup::BackupError;
use smbcraft_core::backup_state::{path_for, BackupState, Place, Target};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// How often the runner looks whether a backup or test is due.
const CHECK_EVERY: Duration = Duration::from_secs(60);
/// Wait after a scheduled run that failed, for example without the USB drive.
const RETRY_AFTER: Duration = Duration::from_secs(3600);
/// Time for the window to open before the first scheduled run.
const FIRST_CHECK: Duration = Duration::from_secs(15);
const SHEET: &str = "recovery-sheet.html";

/// What a finished job hands back.
enum Done {
    Worked(&'static str),
    Connected,
    Listed(Access, Vec<Snapshot>),
    Restored(Box<Restored>),
}

struct Running {
    result: Receiver<Result<Done, BackupError>>,
    label: &'static str,
    scheduled: bool,
    /// The databases are being replaced: nothing else may open them.
    restore: bool,
}

/// Fields of the setup and restore forms.
#[derive(Default)]
struct Form {
    location: String,
    user: String,
    password: String,
    key: String,
}

#[derive(Default)]
pub struct BackupPage {
    running: Option<Running>,
    next_check: Option<Instant>,
    state: Option<Result<BackupState, String>>,
    key: Option<String>,
    show_key: bool,
    typed_end: String,
    device: Form,
    server: Form,
    other: Form,
    pub list: Option<(Access, Vec<Snapshot>)>,
    /// The backup the user is asked about before it replaces the data.
    pub asked: Option<Snapshot>,
    note: Option<Result<String, String>>,
}

/// What the app must do after a job.
pub enum Event {
    None,
    /// The databases were replaced: load them again.
    Restored(Box<Restored>),
}

fn local(at: DateTime<Utc>) -> String {
    at.with_timezone(&Local)
        .format("%Y-%m-%d %H:%M")
        .to_string()
}

fn html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

impl Form {
    fn access(&self, stored_key: Option<&str>) -> Result<Access, BackupError> {
        let location = self.location.trim().to_string();
        let typed = self.key.trim();
        let key = match (typed.is_empty(), stored_key) {
            (false, _) => key::normalise(typed).ok_or(BackupError::BadTarget(
                "This is not a recovery key: it has 48 digits and letters from A to F.",
            ))?,
            (true, Some(key)) => key.to_string(),
            (true, None) => key::new_key(),
        };
        let login = (is_server(&location) && !self.user.trim().is_empty()).then(|| Login {
            user: self.user.trim().to_string(),
            password: self.password.clone(),
        });
        Ok(Access {
            location,
            login,
            key,
        })
    }

    fn fields(&mut self, ui: &mut Ui, ctx: &SmbContext, id: &str, server: bool, with_key: bool) {
        let row = |ui: &mut Ui, label: &'static str, text: &mut String, hint: &str, secret| {
            let label = ui.label(ctx.t(label));
            ui.add(
                TextEdit::singleline(text)
                    .hint_text(hint)
                    .password(secret)
                    .desired_width(380.0),
            )
            .labelled_by(label.id);
            ui.end_row();
        };
        let key_hint = if id == "restore_other" {
            ""
        } else {
            ctx.t("Only if this place already holds your backups")
        };
        egui::Grid::new(id).num_columns(2).show(ui, |ui| {
            let (label, hint) = if server {
                ("Server address", "https://")
            } else {
                ("Folder or server address", "E:\\SMBCraft-Backup")
            };
            row(ui, label, &mut self.location, hint, false);
            if server || is_server(&self.location) {
                row(ui, "User name", &mut self.user, "", false);
                row(ui, "Password", &mut self.password, "", true);
            }
            if with_key {
                row(ui, "Recovery key", &mut self.key, key_hint, false);
            }
        });
    }
}

/// Open or create the copy, remember it, then back up to it and test it.
fn connect(smb_db: &Path, place: Place, access: &Access, typed: bool) -> Result<(), BackupError> {
    job::validate_target(smb_db, place, &access.location)?;
    access.open_or_create()?;
    let known = key::load_key(smb_db)?.as_deref() == Some(access.key.as_str());
    if !known {
        key::store_key(smb_db, &access.key)?;
    }
    if let Some(login) = &access.login {
        key::store_login(&access.location, login)?;
    }
    let path = path_for(smb_db);
    let mut state = BackupState::load(&path)?;
    state.targets.retain(|t| t.place != place);
    state.targets.push(Target::new(place, &access.location));
    state.targets.sort_by_key(|t| t.place);
    // Whoever types the key has the sheet.
    state.key_confirmed = typed || (known && state.key_confirmed);
    state.save(&path)?;
    back_up_and_test(smb_db, Which::Due)
}

fn back_up_and_test(smb_db: &Path, which: Which) -> Result<(), BackupError> {
    let access = |location: &str| job::stored_access(smb_db, location);
    let backup = job::run_backup(smb_db, which, &access, Utc::now()).map(|_| ());
    // Test what is there also when one of the copies failed.
    let test = job::run_test(smb_db, Which::Due, &access, Utc::now());
    backup.and(test)
}

impl BackupPage {
    pub fn restoring(&self) -> bool {
        self.running.as_ref().is_some_and(|r| r.restore)
    }

    fn start(
        &mut self,
        ectx: &egui::Context,
        label: &'static str,
        work: impl FnOnce() -> Result<Done, BackupError> + Send + 'static,
    ) {
        if self.running.is_some() {
            return;
        }
        let (send, result) = channel();
        let ectx = ectx.clone();
        std::thread::spawn(move || {
            let _ = send.send(work());
            ectx.request_repaint();
        });
        self.note = None;
        self.running = Some(Running {
            result,
            label,
            scheduled: false,
            restore: false,
        });
    }

    /// Replace the data with the backup the user said yes to. The caller has
    /// closed the embedded crafts.
    pub fn start_restore(&mut self, ectx: &egui::Context, smb_db: PathBuf, snapshot: Snapshot) {
        let Some((access, _)) = self.list.clone() else {
            return;
        };
        self.start(ectx, "Restoring your data...", move || {
            job::restore(&smb_db, &access, &snapshot, Utc::now())
                .map(|r| Done::Restored(Box::new(r)))
        });
        if let Some(running) = &mut self.running {
            running.restore = true;
        }
    }

    /// Once per frame: collect a finished job, start a due one.
    pub fn tick(&mut self, ectx: &egui::Context, ctx: &mut SmbContext) -> Event {
        let mut event = Event::None;
        if let Some(running) = &self.running {
            let (scheduled, restore) = (running.scheduled, running.restore);
            let result = match running.result.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err(BackupError::Io(
                    "The job stopped without a result.".into(),
                ))),
            };
            if let Some(result) = result {
                self.running = None;
                self.state = None;
                self.next_check = Some(
                    Instant::now()
                        + if result.is_err() {
                            RETRY_AFTER
                        } else {
                            CHECK_EVERY
                        },
                );
                self.finish(result, scheduled, &mut event, ctx);
                if !restore {
                    ctx.recompute();
                }
            }
            return event;
        }
        // The demo is not the user's data; without a database there is none.
        let Some(smb_db) = ctx.db_path.clone().filter(|_| !ctx.engine.ws.demo) else {
            return event;
        };
        let now = Instant::now();
        let due_at = *self.next_check.get_or_insert(now + FIRST_CHECK);
        ectx.request_repaint_after(due_at.saturating_duration_since(now).min(CHECK_EVERY));
        if now >= due_at {
            self.next_check = Some(now + CHECK_EVERY);
            let state = BackupState::load(&path_for(&smb_db)).unwrap_or_default();
            if state.backup_due(Utc::now()) || state.test_due(Utc::now()) {
                self.start(ectx, "Backing up and testing...", move || {
                    back_up_and_test(&smb_db, Which::Due)
                        .map(|()| Done::Worked("Backup made and tested."))
                });
                if let Some(running) = &mut self.running {
                    running.scheduled = true;
                }
            }
        }
        event
    }

    fn finish(
        &mut self,
        result: Result<Done, BackupError>,
        scheduled: bool,
        event: &mut Event,
        ctx: &mut SmbContext,
    ) {
        match result {
            Ok(Done::Worked(text)) => {
                self.note = Some(Ok(ctx.t(text).to_string()));
                if !scheduled {
                    ctx.status(ctx.t(text));
                }
            }
            Ok(Done::Connected) => {
                (self.device, self.server) = (Form::default(), Form::default());
                self.note = Some(Ok(ctx
                    .t("Set up. The first backup is made and tested.")
                    .to_string()));
            }
            Ok(Done::Listed(access, list)) => self.list = Some((access, list)),
            Ok(Done::Restored(restored)) => {
                self.list = None;
                *event = Event::Restored(restored);
            }
            Err(e) => {
                let text = e.to_string();
                ctx.fail(format!("{}: {text}", ctx.t("Backup")));
                self.note = Some(Err(text));
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        let Some(smb_db) = ctx.db_path.clone() else {
            widgets::empty_state(
                ui,
                &pal,
                ctx.t("There is nothing to back up: SMBCraft has no database open."),
            );
            return;
        };
        if self.state.is_none() {
            self.state = Some(BackupState::load(&path_for(&smb_db)).map_err(|e| e.to_string()));
            self.key = key::load_key(&smb_db).ok().flatten();
        }
        let state = match self.state.clone() {
            Some(Ok(state)) => state,
            Some(Err(e)) => {
                widgets::panel(ui, &pal, ctx.t("Backup"), None, |ui| {
                    ui.label(
                        RichText::new(
                            ctx.t("The backup settings cannot be read. No backup is made."),
                        )
                        .color(pal.text),
                    );
                    ui.label(RichText::new(e).color(pal.muted));
                    ui.label(path_for(&smb_db).display().to_string());
                });
                return;
            }
            None => return,
        };
        self.status_panel(ui, ctx, &pal, &smb_db, &state);
        ui.add_space(10.0);
        if self.key.is_some() && !state.targets.is_empty() {
            self.key_panel(ui, ctx, &pal, &smb_db, &state);
            ui.add_space(10.0);
        }
        self.setup_panels(ui, ctx, &pal, &smb_db, &state);
        self.restore_panel(ui, ctx, &pal, &smb_db, &state);
        ui.add_space(6.0);
        ui.label(
            RichText::new(ctx.t(
                "Not in the backup: WikiCraft notes folders, window settings and AI provider settings. SMBCraft backs up while it is open.",
            ))
            .small()
            .color(pal.muted),
        );
    }

    fn status_panel(
        &mut self,
        ui: &mut Ui,
        ctx: &mut SmbContext,
        pal: &Palette,
        smb_db: &Path,
        state: &BackupState,
    ) {
        let now = Utc::now();
        let idle = self.running.is_none();
        widgets::panel(ui, pal, ctx.t("Is the data safe?"), None, |ui| {
            if ctx.engine.ws.demo {
                ui.label(ctx.t("This is the demo company. It is not backed up on its own."));
                ui.add_space(4.0);
            }
            let problems = state.problems(now);
            if problems.is_empty() {
                widgets::badge(ui, pal, ctx.t("Backup OK"), pal.good);
            }
            for problem in &problems {
                let color = if problem.kind.urgent() {
                    pal.bad
                } else {
                    pal.warn
                };
                let text = match problem.place {
                    Some(place) => {
                        format!("{}: {}", ctx.t(place.text()), ctx.t(problem.kind.text()))
                    }
                    None => ctx.t(problem.kind.text()).to_string(),
                };
                widgets::badge(ui, pal, &text, color);
            }
            for target in &state.targets {
                ui.add_space(8.0);
                ui.label(RichText::new(ctx.t(target.place.text())).strong());
                ui.label(RichText::new(&target.location).monospace().color(pal.muted));
                let when = |at: Option<DateTime<Utc>>| at.map_or("-".to_string(), local);
                ui.label(format!(
                    "{}: {}   {}: {}",
                    ctx.t("Last backup"),
                    when(target.last_backup),
                    ctx.t("Last passed restore test"),
                    when(target.last_test),
                ));
                for error in [&target.backup_error, &target.test_error]
                    .into_iter()
                    .flatten()
                {
                    ui.label(RichText::new(error).color(pal.text));
                }
            }
            ui.add_space(8.0);
            if let Some(running) = &self.running {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(ctx.t(running.label));
                });
            } else if let Some(note) = &self.note {
                let (Ok(text) | Err(text)) = note;
                ui.label(RichText::new(text).color(pal.text));
            }
            if !state.targets.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(idle, |ui| {
                        if widgets::primary(ui, pal, ctx.t("Back up now")).clicked() {
                            let db = smb_db.to_path_buf();
                            self.start(ui.ctx(), "Backing up and testing...", move || {
                                back_up_and_test(&db, Which::All)
                                    .map(|()| Done::Worked("Backup made and tested."))
                            });
                        }
                        if ui.button(ctx.t("Test the backups now")).clicked() {
                            let db = smb_db.to_path_buf();
                            self.start(ui.ctx(), "Testing the backups...", move || {
                                let access = |l: &str| job::stored_access(&db, l);
                                job::run_test(&db, Which::All, &access, Utc::now())
                                    .map(|()| Done::Worked("Restore test passed."))
                            });
                        }
                    });
                });
            }
        });
    }

    fn key_panel(
        &mut self,
        ui: &mut Ui,
        ctx: &mut SmbContext,
        pal: &Palette,
        smb_db: &Path,
        state: &BackupState,
    ) {
        let Some(key) = self.key.clone() else {
            return;
        };
        let title = ctx.t("Recovery key");
        let why = ctx.t(
            "Without this key nobody can open the backups, not even you. If this PC is lost, the printed sheet is the only way back.",
        );
        widgets::panel(ui, pal, title, Some(why), |ui| {
            if state.key_confirmed && !self.show_key {
                if ui.button(ctx.t("Show the recovery key")).clicked() {
                    self.show_key = true;
                }
                return;
            }
            ui.add(
                egui::Label::new(RichText::new(&key).monospace().size(16.0).color(pal.text)).wrap(),
            );
            let sheet = smb_db.with_file_name(SHEET);
            ui.horizontal(|ui| {
                if ui.button(ctx.t("Print the recovery sheet")).clicked() {
                    match std::fs::write(&sheet, sheet_html(ctx, &key, state)) {
                        Ok(()) => {
                            let url = format!("file:///{}", sheet.display()).replace('\\', "/");
                            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                            ctx.status(format!("{}: {}", ctx.t("Opened"), sheet.display()));
                        }
                        Err(e) => ctx.fail(e.to_string()),
                    }
                }
                if state.key_confirmed && ui.button(ctx.t("Hide")).clicked() {
                    self.show_key = false;
                    let _ = std::fs::remove_file(&sheet);
                }
            });
            if state.key_confirmed {
                return;
            }
            ui.add_space(6.0);
            let ask = ui.label(ctx.t(
                "Keep the sheet away from this PC. Then type the last 8 characters from the paper:",
            ));
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut self.typed_end).desired_width(120.0))
                    .labelled_by(ask.id);
                if ui.button(ctx.t("Confirm")).clicked() {
                    if key::confirms(&key, &self.typed_end) {
                        self.typed_end.clear();
                        let _ = std::fs::remove_file(&sheet);
                        let mut state = state.clone();
                        state.key_confirmed = true;
                        match state.save(&path_for(smb_db)) {
                            Ok(()) => ctx.status(ctx.t("Recovery key confirmed.")),
                            Err(e) => ctx.fail(e.to_string()),
                        }
                        self.state = None;
                        ctx.recompute();
                    } else {
                        ctx.fail(ctx.t("That is not the end of the key."));
                    }
                }
            });
        });
    }

    fn setup_panels(
        &mut self,
        ui: &mut Ui,
        ctx: &mut SmbContext,
        pal: &Palette,
        smb_db: &Path,
        state: &BackupState,
    ) {
        for (place, title, why) in [
            (
                Place::SecondDevice,
                "1. Copy on a second device",
                "A USB drive or a network storage. It helps when this PC breaks.",
            ),
            (
                Place::OffSite,
                "2. Copy outside your premises",
                "A restic REST server elsewhere, started with --append-only so that this PC cannot delete backups. It helps after fire, theft or ransomware.",
            ),
        ] {
            let server = place == Place::OffSite;
            // On a new PC the old backups may be used further.
            let no_key = self.key.is_none();
            let missing = state.targets.iter().all(|t| t.place != place);
            let body = |page: &mut Self, ui: &mut Ui, ctx: &mut SmbContext| {
                ui.label(RichText::new(ctx.t(why)).color(pal.muted));
                let form = if server {
                    &mut page.server
                } else {
                    &mut page.device
                };
                form.fields(ui, ctx, title, server, no_key);
                let ready = page.running.is_none()
                    && !if server { &page.server } else { &page.device }
                        .location
                        .trim()
                        .is_empty();
                let click = ui.add_enabled(ready, egui::Button::new(ctx.t("Set up and back up")));
                if click.clicked() {
                    let form = if server { &page.server } else { &page.device };
                    let typed = !form.key.trim().is_empty();
                    match form.access(page.key.as_deref()) {
                        Ok(access) => {
                            let db = smb_db.to_path_buf();
                            page.start(ui.ctx(), "Setting up the backup...", move || {
                                connect(&db, place, &access, typed).map(|()| Done::Connected)
                            });
                        }
                        Err(e) => page.note = Some(Err(e.to_string())),
                    }
                }
            };
            if missing {
                widgets::panel(ui, pal, ctx.t(title), None, |ui| body(self, ui, ctx));
            } else {
                egui::CollapsingHeader::new(format!(
                    "{}: {}",
                    ctx.t("Change"),
                    ctx.t(place.text())
                ))
                .id_salt(title)
                .show(ui, |ui| body(self, ui, ctx));
            }
            ui.add_space(10.0);
        }
    }

    fn restore_panel(
        &mut self,
        ui: &mut Ui,
        ctx: &mut SmbContext,
        pal: &Palette,
        smb_db: &Path,
        state: &BackupState,
    ) {
        let title = ctx.t("Restore");
        let why = ctx.t(
            "Replaces the data of all crafts with a backup. The backup is checked first and the present data is kept in a folder next to it.",
        );
        let idle = self.running.is_none();
        widgets::panel(ui, pal, title, Some(why), |ui| {
            for target in &state.targets {
                let label = format!("{}: {}", ctx.t("Show backups"), ctx.t(target.place.text()));
                if ui.add_enabled(idle, egui::Button::new(label)).clicked() {
                    let (db, location) = (smb_db.to_path_buf(), target.location.clone());
                    self.start(ui.ctx(), "Reading the list of backups...", move || {
                        let access = job::stored_access(&db, &location)?;
                        let list = access.open()?.list()?;
                        Ok(Done::Listed(access, list))
                    });
                }
            }
            egui::CollapsingHeader::new(ctx.t("From another PC, with the recovery sheet"))
                .default_open(state.targets.is_empty())
                .show(ui, |ui| {
                    self.other.fields(ui, ctx, "restore_other", false, true);
                    let ready = idle
                        && !self.other.location.trim().is_empty()
                        && !self.other.key.trim().is_empty();
                    let click = ui.add_enabled(ready, egui::Button::new(ctx.t("Find backups")));
                    if click.clicked() {
                        match self.other.access(None) {
                            Ok(access) => {
                                self.start(ui.ctx(), "Reading the list of backups...", move || {
                                    let list = access.open()?.list()?;
                                    Ok(Done::Listed(access, list))
                                });
                            }
                            Err(e) => self.note = Some(Err(e.to_string())),
                        }
                    }
                });
            let Some((_, list)) = &self.list else {
                return;
            };
            ui.add_space(6.0);
            if list.is_empty() {
                widgets::empty_state(ui, pal, ctx.t("There are no backups in this place."));
            }
            egui::ScrollArea::vertical()
                .id_salt("backup_list")
                .max_height(220.0)
                .show(ui, |ui| {
                    for snapshot in list {
                        ui.horizontal(|ui| {
                            ui.label(local(snapshot.time));
                            let button = egui::Button::new(ctx.t("Restore this backup"));
                            if ui.add_enabled(idle, button).clicked() {
                                self.asked = Some(snapshot.clone());
                            }
                        });
                    }
                });
        });
    }

    /// The question before the data is replaced. Returns the backup on a yes.
    pub fn ask(&mut self, ectx: &egui::Context, ctx: &SmbContext) -> Option<Snapshot> {
        let snapshot = self.asked.clone()?;
        let mut answer = None;
        let shown = egui::Modal::new(egui::Id::unique("confirm_restore")).show(ectx, |ui| {
            ui.set_max_width(440.0);
            ui.heading(ctx.t("Replace all data with this backup?"));
            ui.add_space(6.0);
            ui.label(RichText::new(local(snapshot.time)).strong());
            ui.label(ctx.t(
                "Everything entered since then disappears from SMBCraft and all crafts. A copy of the present data is kept. Close the crafts that run in their own window first.",
            ));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let cancel = ui.button(ctx.t("Cancel"));
                if cancel.clicked() {
                    answer = Some(false);
                }
                if ui.memory(|m| m.focused().is_none()) {
                    cancel.request_focus();
                }
                let go = RichText::new(ctx.t("Replace the data")).color(ctx.pal.bad);
                if ui.button(go).clicked() {
                    answer = Some(true);
                }
            });
        });
        if shown.should_close() {
            answer = answer.or(Some(false));
        }
        let yes = answer?;
        self.asked = None;
        yes.then_some(snapshot)
    }
}

/// The sheet to print. It is deleted once the key is confirmed.
fn sheet_html(ctx: &SmbContext, key: &str, state: &BackupState) -> String {
    let places: String = state
        .targets
        .iter()
        .map(|t| format!("<li>{}: {}</li>", ctx.t(t.place.text()), html(&t.location)))
        .collect();
    format!(
        "<!doctype html><meta charset=\"utf-8\"><title>SMBCraft</title>\
         <body style=\"font-family:sans-serif;max-width:42em;margin:3em auto\" onload=\"print()\">\
         <h1>{}</h1><p>{} - {}</p>\
         <p style=\"font:bold 20px monospace;border:2px solid;padding:1em\">{key}</p>\
         <ul>{places}</ul><p>{}</p><p>{}</p>",
        ctx.t("Recovery sheet for the SMBCraft backup"),
        html(&ctx.engine.ws.title),
        Local::now().format("%Y-%m-%d"),
        ctx.t("To restore: install SMBCraft on a PC, open Backup, choose \"From another PC, with the recovery sheet\" and enter one of the places above and this key. The server also needs its user name and password: write them here."),
        ctx.t("The backups are in the restic format. The free program restic opens them too, with the key including the dashes as password."),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use smbcraft_core::SmbEngine;

    #[test]
    fn the_sheet_escapes_names_and_carries_the_key() {
        let mut engine = SmbEngine::new_with_demo();
        engine.ws.title = "A<b> & Co".into();
        let ctx = SmbContext::new(engine);
        let state = BackupState {
            targets: vec![Target::new(Place::SecondDevice, "E:/x<y")],
            key_confirmed: false,
        };
        let sheet = sheet_html(&ctx, "1111-2222", &state);
        assert!(sheet.contains("1111-2222") && sheet.contains("E:/x&lt;y"));
        assert!(!sheet.contains("A<b>"));
    }

    #[test]
    fn a_job_that_is_not_due_does_not_start_and_the_demo_is_left_alone() {
        let ectx = egui::Context::default();
        let mut ctx = SmbContext::new(SmbEngine::new_with_demo());
        ctx.db_path = Some(std::env::temp_dir().join("smb_none").join("smbcraft.db"));
        let mut page = BackupPage {
            next_check: Some(Instant::now()),
            ..Default::default()
        };
        page.tick(&ectx, &mut ctx);
        assert!(page.running.is_none());
        ctx.engine.ws.demo = false;
        page.tick(&ectx, &mut ctx);
        assert!(page.running.is_none());
    }
}
