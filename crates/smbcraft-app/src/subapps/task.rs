//! Embedded full TaskCraft Workstation (`taskcraft-app` + `taskcraft-core` + `taskcraft-store`).
//!
//! No miniature CRUD stub: this mounts the real, standalone TaskCraft application
//! (Kanban board with swimlanes & filters, sortable Issues table, Milestones & burn-up,
//! Git Sync & commit linking, Project Audit Log, Inspector drawer with comments/labels/
//! relations/blockers, and fleet Signals Dock) directly inside the SMBCraft shell.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use eframe::egui::{RichText, Ui};
use std::path::PathBuf;
use taskcraft_app::{TaskCraftApp, TaskView};

const PAGES: &[SubPage] = &[
    sp(Page::Tasks, 0, "Task Board"),
    sp(Page::Tasks, 1, "Issues Table"),
    sp(Page::Tasks, 2, "Milestones"),
    sp(Page::Tasks, 3, "Git Sync"),
    sp(Page::Tasks, 4, "Audit Log"),
];

#[derive(Default)]
pub struct TaskCraft {
    inner: Option<TaskCraftApp>,
    init_error: Option<String>,
    last_sub: Option<usize>,
}

impl TaskCraft {
    fn resolve_db_path(ctx: &SmbContext) -> PathBuf {
        match &ctx.db_path {
            None => {
                std::env::temp_dir().join(format!("smbcraft_task_test_{}.db", uuid::Uuid::new_v4()))
            }
            Some(smb_db) => {
                let default_smb_dir = std::env::var("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("smbcraft");
                if smb_db.parent() == Some(default_smb_dir.as_path()) {
                    taskcraft_app::default_db()
                } else {
                    smb_db
                        .parent()
                        .map(|p| p.join("taskcraft.db"))
                        .unwrap_or_else(taskcraft_app::default_db)
                }
            }
        }
    }

    fn ensure_open(&mut self, ctx: &SmbContext) {
        if self.inner.is_some() || self.init_error.is_some() {
            return;
        }
        let db_path = Self::resolve_db_path(ctx);
        match TaskCraftApp::open(db_path) {
            Ok(app) => self.inner = Some(app),
            Err(err) => self.init_error = Some(err),
        }
    }

    fn sub_to_view(sub: usize) -> TaskView {
        match sub {
            1 => TaskView::Table,
            2 => TaskView::Milestones,
            3 => TaskView::GitSync,
            4 => TaskView::History,
            _ => TaskView::Board,
        }
    }
}

impl SubApp for TaskCraft {
    fn id(&self) -> &'static str {
        "taskcraft"
    }

    fn monogram(&self) -> &'static str {
        "Ta"
    }

    fn title(&self, _locale: AppLocale) -> &'static str {
        "TaskCraft"
    }

    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }

    fn render(&mut self, ui: &mut Ui, _page: Page, sub: usize, ctx: &mut SmbContext) {
        self.ensure_open(ctx);
        if let Some(ref err) = self.init_error {
            ui.label(RichText::new(format!("TaskCraft failed to open: {err}")).color(ctx.pal.bad));
            return;
        }
        if let Some(ref mut app) = self.inner {
            if self.last_sub != Some(sub) {
                app.set_view(Self::sub_to_view(sub));
                self.last_sub = Some(sub);
            }
            app.set_lang_de(ctx.locale == AppLocale::Deutsch);
            app.render_embedded(ui);
        }
    }

    fn badge(&self, ctx: &SmbContext) -> usize {
        ctx.live.task_open_issues
    }
}
