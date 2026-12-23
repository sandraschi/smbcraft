//! The shell's part of the backup: run what is due, and close every embedded
//! craft around a restore.

use super::SmbCraftApp;
use crate::subapps::backup::Event;
use crate::subapps::Crafts;
use eframe::egui;
use smbcraft_backup::job::Restored;
use smbcraft_backup::repo::Snapshot;

impl SmbCraftApp {
    /// Called once per frame, also while another page is open.
    pub(super) fn tick_backup(&mut self, ectx: &egui::Context) {
        if let Event::Restored(restored) = self.crafts.setup.backup.tick(ectx, &mut self.ctx) {
            self.after_restore(&restored);
        }
        let Some(snapshot) = self.crafts.setup.backup.ask(ectx, &self.ctx) else {
            return;
        };
        self.begin_restore(ectx, snapshot);
    }

    fn begin_restore(&mut self, ectx: &egui::Context, snapshot: Snapshot) {
        if let Some(smb_db) = self.ctx.db_path.clone() {
            self.close_crafts();
            self.crafts
                .setup
                .backup
                .start_restore(ectx, smb_db, snapshot);
        }
    }

    /// Drop every embedded craft and with it its open database. They open
    /// again when their page is shown.
    fn close_crafts(&mut self) {
        let backup = std::mem::take(&mut self.crafts.setup.backup);
        self.crafts = Crafts::default();
        self.crafts.setup.backup = backup;
        if let Some(smb_db) = &self.ctx.db_path {
            let settings = smbcraft_ai::settings_path(smb_db);
            self.crafts.assistant.attach_settings(settings.clone());
            self.crafts.flows.attach_settings(settings);
        }
    }

    fn after_restore(&mut self, restored: &Restored) {
        let Some(smb_db) = self.ctx.db_path.clone() else {
            return;
        };
        if let Err(e) = self.ctx.engine.reload_db(&smb_db) {
            let text = self.ctx.t(
                "The data was restored but cannot be loaded. Nothing is saved until SMBCraft is restarted.",
            );
            self.ctx.save_error = Some(format!("{text} ({e})"));
            return;
        }
        self.ctx.save_error = None;
        self.ctx.refresh_live_metrics();
        let mut text = format!("{}: {}", self.ctx.t("Restored"), restored.title);
        if let Some(kept) = &restored.safety_copy {
            let label = self.ctx.t("Your data before that");
            text = format!("{text}. {label}: {}", kept.display());
        }
        self.ctx.status(text);
    }

    /// All there is to see while the databases are replaced.
    pub(super) fn show_restoring(&self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() / 3.0);
                ui.spinner();
                ui.heading(self.ctx.t("Restoring your data..."));
                ui.label(self.ctx.t("Please leave SMBCraft open."));
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::Page;
    use smbcraft_backup::repo::Access;
    use smbcraft_backup::{key, stage, BackupError};
    use smbcraft_core::SmbEngine;

    /// BillCraft was shown, so SMBCraft itself holds its database open.
    #[test]
    fn a_restore_closes_the_open_crafts_and_loads_the_old_data() -> Result<(), BackupError> {
        let root = std::env::temp_dir().join(format!("smb_app_{}", uuid::Uuid::new_v4().simple()));
        let (db, copy) = (root.join("data").join("smbcraft.db"), root.join("copy"));
        std::fs::create_dir_all(&copy)?;
        let mut app = SmbCraftApp::with_engine(SmbEngine::open(&db)?);
        app.ctx.db_path = Some(db.clone());
        app.ctx.engine.ws.title = "Before".into();
        app.ctx.engine.save_db(&db)?;
        let mut harness = egui_kittest::Harness::builder()
            .with_context_setup(craft_biz_ui::theme::install_fonts)
            .build_ui_state(|ui, app: &mut SmbCraftApp| app.render_page(ui), app);
        harness.state_mut().goto(Page::Invoices, 0);
        harness.step();
        assert!(root.join("data").join("billcraft.db").is_file());

        let access = Access {
            location: root.join("device").display().to_string(),
            login: None,
            key: key::new_key(),
        };
        stage::stage(&db, &copy, chrono::Utc::now())?;
        let snapshot = access.open_or_create()?.backup(&copy)?;
        let ectx = harness.ctx.clone();
        let app = harness.state_mut();
        app.ctx.engine.ws.title = "After".into();
        app.ctx.engine.save_db(&db)?;

        app.crafts.setup.backup.list = Some((access, vec![snapshot.clone()]));
        app.begin_restore(&ectx, snapshot);
        assert!(app.crafts.setup.backup.restoring());
        for _ in 0..600 {
            app.tick_backup(&ectx);
            if !app.crafts.setup.backup.restoring() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(!app.ctx.status_error, "{}", app.ctx.status_message);
        assert_eq!(app.ctx.engine.ws.title, "Before");
        // The window works on the restored data and can save it.
        app.ctx.engine.save_db(&db)?;
        drop(harness);
        let _ = std::fs::remove_dir_all(&root);
        Ok(())
    }
}
