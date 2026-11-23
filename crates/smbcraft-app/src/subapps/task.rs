//! TaskCraft: operations tasks as a priority board.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use crate::insights;
use crate::ui::charts;
use crate::ui::widgets;
use eframe::egui::{self, RichText, Ui};
use smbcraft_core::model::TaskPriority;
use smbcraft_core::Command;

const PAGES: &[SubPage] = &[sp(Page::Tasks, 0, "Task Board", "Aufgabenboard")];

pub struct TaskCraft {
    pub title: String,
    pub project: String,
    pub priority: TaskPriority,
    pub show_done: bool,
}

impl Default for TaskCraft {
    fn default() -> Self {
        Self {
            title: String::new(),
            project: "Operations".into(),
            priority: TaskPriority::Medium,
            show_done: true,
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
    fn render(&mut self, ui: &mut Ui, _page: Page, _sub: usize, ctx: &mut SmbContext) {
        self.board(ui, ctx);
    }
}

impl TaskCraft {
    fn board(&mut self, ui: &mut Ui, ctx: &mut SmbContext) {
        let pal = ctx.pal;
        let mut add = false;
        widgets::two_up(
            ui,
            |ui| {
                widgets::panel(ui, &pal, ctx.tr("New task", "Neue Aufgabe"), None, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.title)
                                .hint_text(ctx.tr("Task title", "Titel")),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.project)
                                .desired_width(120.0)
                                .hint_text(ctx.tr("Project", "Projekt")),
                        );
                        egui::ComboBox::from_label(ctx.tr("Priority", "Priorität"))
                            .selected_text(self.priority.label())
                            .show_ui(ui, |ui| {
                                for p in
                                    [TaskPriority::High, TaskPriority::Medium, TaskPriority::Low]
                                {
                                    ui.selectable_value(&mut self.priority, p, p.label());
                                }
                            });
                        if widgets::primary(ui, &pal, ctx.tr("Add Task", "Hinzufügen")).clicked() {
                            add = true;
                        }
                    });
                    ui.checkbox(
                        &mut self.show_done,
                        ctx.tr("Show completed", "Erledigte anzeigen"),
                    );
                });
            },
            |ui| {
                widgets::panel(ui, &pal, ctx.tr("Progress", "Fortschritt"), None, |ui| {
                    ui.horizontal(|ui| {
                        charts::ring(
                            ui,
                            &pal,
                            insights::task_completion(&ctx.engine.ws),
                            pal.accent,
                            110.0,
                            ctx.tr("done", "erledigt"),
                        );
                        ui.vertical(|ui| {
                            let by = insights::tasks_by_priority(&ctx.engine.ws);
                            for (i, (name, col)) in
                                [("High", pal.bad), ("Medium", pal.warn), ("Low", pal.good)]
                                    .into_iter()
                                    .enumerate()
                            {
                                ui.horizontal(|ui| {
                                    widgets::badge(ui, &pal, name, col);
                                    ui.label(format!("{} open · {} done", by[i].0, by[i].1));
                                });
                            }
                        });
                    });
                });
            },
        );
        if add {
            let cmd = Command::AddTask {
                id: None,
                title: self.title.clone(),
                project: Some(self.project.clone()),
                priority: Some(self.priority),
            };
            if ctx.run_ok(cmd, "Added task and saved to DB.") {
                self.title.clear();
            }
        }
        ui.add_space(10.0);

        let mut toggle: Option<String> = None;
        let q = ctx.search_query.clone();
        let show_done = self.show_done;
        let lanes = [
            (
                TaskPriority::High,
                ctx.tr("High priority", "Hohe Priorität"),
                pal.bad,
            ),
            (TaskPriority::Medium, ctx.tr("Medium", "Mittel"), pal.warn),
            (TaskPriority::Low, ctx.tr("Low", "Niedrig"), pal.good),
        ];
        let ws = &ctx.engine.ws;
        ui.columns(3, |cols| {
            for (col, (prio, title, color)) in cols.iter_mut().zip(lanes) {
                widgets::card(col, &pal, |ui| {
                    ui.horizontal(|ui| {
                        widgets::badge(ui, &pal, title, color);
                    });
                    ui.add_space(6.0);
                    let mut any = false;
                    for t in ws.tasks.iter().filter(|t| {
                        t.priority == prio
                            && (show_done || !t.done)
                            && widgets::matches(&q, &[&t.title, &t.project])
                    }) {
                        any = true;
                        egui::Frame::new()
                            .fill(pal.tint(color, if t.done { 0.04 } else { 0.10 }))
                            .stroke(egui::Stroke::new(1.0, pal.border))
                            .corner_radius(egui::CornerRadius::same(8))
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let mut done = t.done;
                                    if ui
                                        .checkbox(&mut done, "")
                                        .on_hover_text("Toggle done")
                                        .clicked()
                                    {
                                        toggle = Some(t.id.clone());
                                    }
                                    ui.vertical(|ui| {
                                        let mut txt = RichText::new(&t.title).color(pal.text);
                                        if t.done {
                                            txt = txt.strikethrough().color(pal.muted);
                                        }
                                        ui.label(txt);
                                        ui.label(
                                            RichText::new(&t.project).size(12.0).color(pal.muted),
                                        );
                                    });
                                });
                            });
                        ui.add_space(4.0);
                    }
                    if !any {
                        widgets::empty_state(ui, &pal, "-");
                    }
                });
            }
        });
        if let Some(id) = toggle {
            ctx.run_ok(Command::ToggleTask { id }, "Updated task.");
        }
    }
}
