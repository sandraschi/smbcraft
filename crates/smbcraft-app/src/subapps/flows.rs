//! FlowCraft: workflows built from SMBCraft's tools, with approval gates.
//!
//! The editor works on a copy of a workflow and saves it through
//! `Command::SaveWorkflow`, so the same validation and role rules apply as
//! over the CLI and MCP. Runs that reach an AI step are answered on a worker
//! thread by the configured provider (or typed in by hand); runs that reach
//! an approval step wait here until someone with the right role approves.

use super::{sp, SubApp, SubPage};
use crate::context::{AppLocale, Page, SmbContext};
use crate::ui::theme::Palette;
use crate::ui::widgets;
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::{json, Value};
use smbcraft_core::auth::{Permission, Role};
use smbcraft_core::tools::{self, ArgKind, Group};
use smbcraft_core::workflows::{
    covers, templates, validate, Cmp, Metric, RunStatus, Source, Step, Trigger, Workflow,
    WorkflowRun,
};
use smbcraft_core::Command;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

const PAGES: &[SubPage] = &[
    sp(Page::Workflows, 0, "Workflows"),
    sp(Page::Workflows, 1, "Runs"),
    sp(Page::Workflows, 2, "Templates"),
    sp(Page::Workflows, 3, "Craft bus"),
];

/// Context entries the runner fills in; not shown as outputs.
const HIDDEN: &[&str] = &[
    "today", "company", "workflow", "metrics", "event", "context", "last",
];

/// Editor display state: JSON shown, which step is open.
#[derive(Default)]
pub struct EditorView {
    pub show_json: bool,
    pub selected_step: Option<usize>,
}

type AiReply = Receiver<Result<Vec<String>, String>>;

#[derive(Default)]
pub struct FlowCraft {
    pub draft: Option<Workflow>,
    pub selected_run: Option<String>,
    pub answers: Vec<String>,
    pub filter: String,
    pub view: EditorView,
    ai: Option<(String, AiReply)>,
    shop_report: Option<Value>,
    settings_path: Option<PathBuf>,
}

enum Act {
    Edit(String),
    New,
    Run(String, bool),
    RunDue,
    Save,
    Delete(String),
    Enable(String, bool),
    Approve(String),
    Reject(String),
    AskAi(String),
    Answer(String),
    AddTemplate(&'static str),
    OpenRun(String),
    BusWatch(bool),
}

impl SubApp for FlowCraft {
    fn id(&self) -> &'static str {
        "flowcraft"
    }
    fn monogram(&self) -> &'static str {
        "Fl"
    }
    fn title(&self, _locale: AppLocale) -> &'static str {
        "FlowCraft"
    }
    fn subpages(&self) -> &'static [SubPage] {
        PAGES
    }
    fn badge(&self, ctx: &SmbContext) -> usize {
        waiting_runs(ctx)
    }
    fn render(&mut self, ui: &mut Ui, _page: Page, sub: usize, ctx: &mut SmbContext) {
        if self.ai.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
        let mut acts = Vec::new();
        match sub {
            1 => self.runs_page(ui, ctx, &mut acts),
            2 => templates_page(ui, ctx, &mut acts),
            3 => shop_page(ui, ctx, self.shop_report.as_ref(), &mut acts),
            _ => self.workflows_page(ui, ctx, &mut acts),
        }
        for a in acts {
            self.apply(a, ctx);
        }
    }
}

/// Runs waiting for approval or the AI that the active role may act on.
pub fn waiting_runs(ctx: &SmbContext) -> usize {
    let role = ctx.engine.role();
    if !role.has(Permission::EditWorkflows) {
        return 0;
    }
    ctx.engine
        .ws
        .workflow_runs
        .iter()
        .filter(|r| {
            matches!(
                r.status,
                RunStatus::AwaitingApproval | RunStatus::AwaitingAi
            ) && covers(role, r.workflow.run_as)
        })
        .count()
}

/// Colour and one-word name of a step kind.
fn step_style(pal: &Palette, step: &Step) -> (Color32, &'static str) {
    match step {
        Step::Query { .. } => (pal.info, "Query"),
        Step::Condition { .. } => (pal.series(5), "Condition"),
        Step::Ai { .. } => (pal.series(3), "AI"),
        Step::Compose { .. } => (pal.series(4), "Compose"),
        Step::Approval { .. } => (pal.warn, "Approval"),
        Step::Tool { tool, .. } => {
            if tools::find(tool).is_some_and(|t| t.writes) {
                (pal.bad, "Writes")
            } else {
                (pal.series(1), "Tool")
            }
        }
    }
}

fn one_line(
    ui: &Ui,
    text: String,
    size: f32,
    color: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        text,
        egui::TextFormat::simple(egui::FontId::proportional(size), color),
    );
    job.wrap = egui::text::TextWrapping {
        max_width: width.max(10.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: None,
    };
    ui.painter().layout_job(job)
}

/// One step of the chain: a numbered marker on a vertical line (a diamond
/// for approval gates), its kind and a one-line summary. Click to open.
fn step_node(
    ui: &mut Ui,
    pal: &Palette,
    i: usize,
    n: usize,
    step: &Step,
    selected: bool,
    failing: bool,
) -> egui::Response {
    let height = 46.0;
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::click(),
    );
    let summary = step.describe();
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            format!("Step {}: {summary}", i + 1),
        )
    });
    let painter = ui.painter();
    let (colour, kind) = step_style(pal, step);
    if selected || resp.hovered() {
        painter.rect_filled(
            rect.shrink2(egui::vec2(0.0, 2.0)),
            egui::CornerRadius::same(8),
            if selected { pal.selection() } else { pal.card },
        );
    }
    let cx = rect.left() + 22.0;
    let cy = rect.center().y;
    let line = egui::Stroke::new(2.0, pal.border);
    if i > 0 {
        painter.line_segment(
            [egui::pos2(cx, rect.top()), egui::pos2(cx, cy - 13.0)],
            line,
        );
    }
    if i + 1 < n {
        painter.line_segment(
            [egui::pos2(cx, cy + 13.0), egui::pos2(cx, rect.bottom())],
            line,
        );
    }
    let marker_text = if failing { pal.bad } else { pal.bg };
    if matches!(step, Step::Approval { .. }) {
        let r = 14.0;
        let pts = vec![
            egui::pos2(cx, cy - r),
            egui::pos2(cx + r, cy),
            egui::pos2(cx, cy + r),
            egui::pos2(cx - r, cy),
        ];
        painter.add(egui::Shape::convex_polygon(pts, colour, egui::Stroke::NONE));
    } else {
        painter.circle_filled(egui::pos2(cx, cy), 12.0, colour);
    }
    if failing {
        painter.circle_stroke(egui::pos2(cx, cy), 16.0, egui::Stroke::new(2.0, pal.bad));
    }
    painter.text(
        egui::pos2(cx, cy),
        egui::Align2::CENTER_CENTER,
        format!("{}", i + 1),
        egui::FontId::proportional(12.5),
        if failing { pal.bad } else { marker_text },
    );
    let x = rect.left() + 46.0;
    let width = rect.right() - x - 8.0;
    let k = one_line(ui, kind.to_uppercase(), 10.5, colour, width);
    ui.painter()
        .galley(egui::pos2(x, rect.top() + 7.0), k, colour);
    let text_colour = if failing { pal.bad } else { pal.text };
    let g = one_line(ui, summary, 13.5, text_colour, width);
    ui.painter()
        .galley(egui::pos2(x, rect.top() + 22.0), g, text_colour);
    resp
}

/// Where each step of a run stands.
#[derive(Clone, Copy, PartialEq)]
enum StepState {
    Done,
    Current,
    Halted,
    Pending,
}

fn step_states(run: &WorkflowRun) -> Vec<StepState> {
    let n = run.workflow.steps.len();
    (0..n)
        .map(|i| match run.status {
            RunStatus::Completed => StepState::Done,
            _ if i < run.next_step => StepState::Done,
            RunStatus::AwaitingApproval | RunStatus::AwaitingAi | RunStatus::Running
                if i == run.next_step =>
            {
                StepState::Current
            }
            RunStatus::Failed | RunStatus::Stopped | RunStatus::Rejected if i == run.next_step => {
                StepState::Halted
            }
            _ => StepState::Pending,
        })
        .collect()
}

/// The run's steps as a horizontal strip: done, current, halted, pending.
fn run_strip(ui: &mut Ui, pal: &Palette, run: &WorkflowRun) {
    let states = step_states(run);
    let n = states.len().max(1);
    let height = 58.0;
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let done = states.iter().filter(|s| **s == StepState::Done).count();
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::ProgressIndicator,
            true,
            format!(
                "Run progress: {done} of {} steps done, {}",
                states.len(),
                run.status.label()
            ),
        )
    });
    let painter = ui.painter();
    let gap = rect.width() / n as f32;
    let cy = rect.top() + 16.0;
    let halt_colour = if run.status == RunStatus::Failed {
        pal.bad
    } else {
        pal.muted
    };
    for (i, (state, step)) in states.iter().zip(&run.workflow.steps).enumerate() {
        let cx = rect.left() + gap * (i as f32 + 0.5);
        if i + 1 < states.len() {
            let next = rect.left() + gap * (i as f32 + 1.5);
            let c = if *state == StepState::Done {
                pal.good
            } else {
                pal.border
            };
            painter.line_segment(
                [egui::pos2(cx + 11.0, cy), egui::pos2(next - 11.0, cy)],
                egui::Stroke::new(2.0, c),
            );
        }
        let centre = egui::pos2(cx, cy);
        match state {
            StepState::Done => {
                painter.circle_filled(centre, 10.0, pal.good);
                let tick = vec![
                    egui::pos2(cx - 4.5, cy),
                    egui::pos2(cx - 1.0, cy + 3.5),
                    egui::pos2(cx + 5.0, cy - 3.5),
                ];
                painter.add(egui::Shape::line(tick, egui::Stroke::new(2.0, pal.bg)));
            }
            StepState::Current => {
                painter.circle_filled(centre, 10.0, pal.warn);
                painter.circle_stroke(centre, 14.0, egui::Stroke::new(2.0, pal.warn));
            }
            StepState::Halted => {
                painter.circle_filled(centre, 10.0, halt_colour);
                let s = 4.0;
                painter.line_segment(
                    [egui::pos2(cx - s, cy - s), egui::pos2(cx + s, cy + s)],
                    egui::Stroke::new(2.0, pal.bg),
                );
                painter.line_segment(
                    [egui::pos2(cx - s, cy + s), egui::pos2(cx + s, cy - s)],
                    egui::Stroke::new(2.0, pal.bg),
                );
            }
            StepState::Pending => {
                painter.circle_stroke(centre, 9.0, egui::Stroke::new(2.0, pal.border));
            }
        }
        let (_, kind) = step_style(pal, step);
        let label_colour = match state {
            StepState::Pending => pal.muted,
            StepState::Halted => halt_colour,
            _ => pal.text,
        };
        let g = one_line(ui, kind.to_string(), 11.5, label_colour, gap - 6.0);
        let w = g.size().x;
        ui.painter()
            .galley(egui::pos2(cx - w / 2.0, cy + 18.0), g, label_colour);
    }
}

fn status_colour(pal: &Palette, s: RunStatus) -> Color32 {
    match s {
        RunStatus::Completed => pal.good,
        RunStatus::AwaitingApproval | RunStatus::AwaitingAi | RunStatus::Running => pal.warn,
        RunStatus::Failed => pal.bad,
        RunStatus::Stopped | RunStatus::Rejected => pal.muted,
    }
}

fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// A labelled one-line text field; true when edited.
fn text_field(ui: &mut Ui, label: &str, value: &mut String, hint: &str) -> bool {
    ui.horizontal(|ui| {
        let l = ui.label(label);
        ui.add(
            egui::TextEdit::singleline(value)
                .hint_text(hint)
                .desired_width(280.0),
        )
        .labelled_by(l.id)
        .changed()
    })
    .inner
}

/// A labelled multi-line text field; true when edited.
fn text_area(ui: &mut Ui, label: &str, value: &mut String, rows: usize) -> bool {
    let l = ui.label(label);
    ui.add(
        egui::TextEdit::multiline(value)
            .desired_rows(rows)
            .desired_width(f32::INFINITY),
    )
    .labelled_by(l.id)
    .changed()
}

/// A labelled drop-down; true when a different option was picked.
fn pick<T: Clone + PartialEq>(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    value: &mut T,
    options: &[(T, String)],
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let l = ui.label(label);
        let current = options
            .iter()
            .find(|(v, _)| v == value)
            .map(|(_, s)| s.clone())
            .unwrap_or_default();
        egui::ComboBox::from_id_salt(id)
            .selected_text(current)
            .show_ui(ui, |ui| {
                for (v, s) in options {
                    if ui.selectable_label(v == value, s).clicked() && v != value {
                        *value = v.clone();
                        changed = true;
                    }
                }
            })
            .response
            .labelled_by(l.id);
    });
    changed
}

fn int_field(ui: &mut Ui, label: &str, value: &mut i64, range: std::ops::RangeInclusive<i64>) {
    ui.horizontal(|ui| {
        let l = ui.label(label);
        ui.add(egui::DragValue::new(value).range(range))
            .labelled_by(l.id);
    });
}

fn role_options() -> Vec<(Role, String)> {
    Role::all()
        .iter()
        .map(|r| (*r, r.label().to_string()))
        .collect()
}

fn list_options(names: &[String]) -> Vec<(Option<String>, String)> {
    let mut v = vec![(None, "once".to_string())];
    v.extend(
        names
            .iter()
            .map(|n| (Some(n.clone()), format!("for each item of {n}"))),
    );
    v
}

fn source_default(kind: usize) -> Source {
    match kind {
        1 => Source::DraftInvoices,
        2 => Source::LowStock { at_most: 5 },
        3 => Source::RenewingContracts { within_days: 30 },
        4 => Source::OpenTasks { project: None },
        5 => Source::WikiLines {
            page_id: String::new(),
        },
        6 => Source::OpenOnboarding,
        7 => Source::UnbilledTime,
        8 => Source::ContractBudget { at_least_pct: 80 },
        _ => Source::OverdueInvoices {
            min_days: 1,
            rest_days: 7,
        },
    }
}

fn source_kind(s: &Source) -> usize {
    match s {
        Source::OverdueInvoices { .. } => 0,
        Source::DraftInvoices => 1,
        Source::LowStock { .. } => 2,
        Source::RenewingContracts { .. } => 3,
        Source::OpenTasks { .. } => 4,
        Source::WikiLines { .. } => 5,
        Source::OpenOnboarding => 6,
        Source::UnbilledTime => 7,
        Source::ContractBudget { .. } => 8,
    }
}

fn trigger_kind(t: &Trigger) -> usize {
    match t {
        Trigger::Manual => 0,
        Trigger::Schedule { .. } => 1,
        Trigger::Condition { .. } => 2,
        Trigger::Event { .. } => 3,
    }
}

fn new_step(kind: &str) -> Step {
    match kind {
        "query" => Step::Query {
            source: source_default(0),
            into: "items".into(),
        },
        "condition" => Step::Condition {
            value: "{{items.count}}".into(),
            op: Cmp::Gt,
            threshold: 0.0,
        },
        "ai" => Step::Ai {
            prompt: "{{context}}\n\n".into(),
            into: "answer".into(),
            for_each: None,
        },
        "compose" => Step::Compose {
            template: String::new(),
            into: "text".into(),
            for_each: None,
            separator: "\n".into(),
        },
        "approval" => Step::Approval {
            message: "Go ahead?".into(),
        },
        _ => Step::Tool {
            tool: "smb_request_task".into(),
            args: json!({ "title": "" }),
            for_each: None,
        },
    }
}

impl FlowCraft {
    pub fn attach_settings(&mut self, path: PathBuf) {
        self.settings_path = Some(path);
    }

    /// Collect AI answers from the worker thread and hand them to the run.
    pub fn poll(&mut self, ctx: &mut SmbContext) {
        let Some((run_id, rx)) = &self.ai else {
            return;
        };
        let msg = match rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("The AI worker stopped.".to_string()),
            Ok(r) => r,
        };
        let run_id = run_id.clone();
        self.ai = None;
        match msg {
            Ok(answers) => {
                let res = ctx.run_cmd(Command::AnswerRun {
                    id: run_id.clone(),
                    answers,
                });
                if res["ok"] == true {
                    let status = res["data"]["run"]["status"].as_str().unwrap_or_default();
                    ctx.status(format!(
                        "AI answered; run is now {}",
                        status.replace('_', " ")
                    ));
                    if status == "awaiting_ai" {
                        self.ask_ai(&run_id, ctx);
                    }
                }
            }
            Err(e) => ctx.status(format!("AI step still waiting: {e}")),
        }
    }

    fn ask_ai(&mut self, run_id: &str, ctx: &mut SmbContext) {
        let Some(run) = ctx.engine.ws.workflow_runs.iter().find(|r| r.id == run_id) else {
            return;
        };
        if run.status != RunStatus::AwaitingAi || self.ai.is_some() {
            return;
        }
        let settings = self
            .settings_path
            .as_deref()
            .map(smbcraft_ai::load)
            .unwrap_or_default();
        if settings.model.trim().is_empty() {
            ctx.status(
                "Choose a model under Assistant > AI Provider, or type the answers yourself.",
            );
            return;
        }
        let rx = smbcraft_ai::spawn_complete_all(settings, run.prompts.clone());
        self.ai = Some((run_id.to_string(), rx));
        ctx.status("Asking the AI...");
    }

    /// After a command that may have left a run waiting on the AI.
    fn follow_run(&mut self, res: &Value, ctx: &mut SmbContext) {
        let run = &res["data"]["run"];
        if let Some(id) = run["id"].as_str() {
            self.selected_run = Some(id.to_string());
            self.answers.clear();
            if run["status"] == "awaiting_ai" {
                self.ask_ai(id, ctx);
            }
        }
    }

    fn apply(&mut self, act: Act, ctx: &mut SmbContext) {
        match act {
            Act::Edit(id) => {
                self.view.selected_step = None;
                self.draft = ctx.engine.ws.workflows.iter().find(|w| w.id == id).cloned();
            }
            Act::New => {
                self.view.selected_step = None;
                self.draft = Some(Workflow {
                    id: String::new(),
                    name: "New workflow".into(),
                    description: String::new(),
                    run_as: ctx.engine.role(),
                    trigger: Trigger::Manual,
                    steps: Vec::new(),
                    enabled: true,
                    created_at: String::new(),
                });
            }
            Act::Run(id, dry_run) => {
                let res = ctx.run_cmd(Command::RunWorkflow { id, dry_run });
                if res["ok"] == true {
                    ctx.status(format!(
                        "Run {}",
                        res["data"]["run"]["status"]
                            .as_str()
                            .unwrap_or_default()
                            .replace('_', " ")
                    ));
                    self.follow_run(&res, ctx);
                    ctx.navigate(Page::Workflows, 1);
                }
            }
            Act::RunDue => {
                let res = ctx.run_cmd(Command::RunDueWorkflows);
                let n = res["data"]["started"].as_array().map_or(0, Vec::len);
                let skipped = res["data"]["skipped"].as_array().map_or(0, Vec::len);
                ctx.status(format!("Started {n} due workflow(s); {skipped} skipped"));
                if let Some(first) = res["data"]["started"]
                    .as_array()
                    .and_then(|a| a.first())
                    .and_then(|r| r["id"].as_str())
                {
                    self.selected_run = Some(first.to_string());
                }
            }
            Act::Save => {
                if let Some(w) = self.draft.clone() {
                    let res = ctx.run_cmd(Command::SaveWorkflow { workflow: w });
                    if res["ok"] == true {
                        self.draft = serde_json::from_value(res["data"]["workflow"].clone()).ok();
                        ctx.status("Workflow saved");
                    }
                }
            }
            Act::Delete(id) => {
                if ctx.run_ok(Command::DeleteWorkflow { id }, "Workflow deleted") {
                    self.draft = None;
                }
            }
            Act::Enable(id, enabled) => {
                ctx.run_ok(
                    Command::SetWorkflowEnabled { id, enabled },
                    if enabled { "Trigger on" } else { "Trigger off" },
                );
            }
            Act::Approve(id) => {
                let res = ctx.run_cmd(Command::ApproveRun { id });
                if res["ok"] == true {
                    ctx.status("Approved");
                    self.follow_run(&res, ctx);
                }
            }
            Act::Reject(id) => {
                ctx.run_ok(Command::RejectRun { id }, "Run rejected");
            }
            Act::AskAi(id) => self.ask_ai(&id, ctx),
            Act::Answer(id) => {
                let answers = std::mem::take(&mut self.answers);
                let res = ctx.run_cmd(Command::AnswerRun { id, answers });
                if res["ok"] == true {
                    ctx.status("Answers handed in");
                    self.follow_run(&res, ctx);
                }
            }
            Act::AddTemplate(key) => {
                let res = ctx.run_cmd(Command::AddWorkflowFromTemplate {
                    template: key.into(),
                });
                if res["ok"] == true {
                    self.draft = serde_json::from_value(res["data"]["workflow"].clone()).ok();
                    ctx.status("Template added; review it and save changes");
                    ctx.navigate(Page::Workflows, 0);
                }
            }
            Act::BusWatch(dry_run) => {
                let res = ctx.run_cmd(Command::WatchBus {
                    root: None,
                    dry_run,
                });
                if res["ok"] == true {
                    let n = res["data"]["events"].as_array().map_or(0, Vec::len);
                    let runs = res["data"]["workflow_runs"].as_array().map_or(0, Vec::len);
                    ctx.status(if dry_run {
                        format!("Preview: {n} new event(s) on the bus")
                    } else {
                        format!("Recorded {n} event(s); {runs} workflow run(s) started")
                    });
                    self.shop_report = Some(res["data"].clone());
                }
            }
            Act::OpenRun(id) => {
                self.selected_run = Some(id);
                self.answers.clear();
            }
        }
    }

    fn workflows_page(&mut self, ui: &mut Ui, ctx: &mut SmbContext, acts: &mut Vec<Act>) {
        let pal = ctx.pal;
        let role = ctx.engine.role();
        let can_edit = role.has(Permission::EditWorkflows);
        let due: Vec<String> = ctx
            .engine
            .due_workflows()
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        let list: Vec<Workflow> = ctx.engine.ws.workflows.clone();
        let last: Vec<Option<RunStatus>> = list
            .iter()
            .map(|w| {
                ctx.engine
                    .ws
                    .workflow_runs
                    .iter()
                    .rev()
                    .find(|r| r.workflow_id == w.id)
                    .map(|r| r.status)
            })
            .collect();
        let wiki: Vec<(String, String)> = ctx
            .engine
            .ws
            .wiki_pages
            .iter()
            .map(|p| (p.id.clone(), p.title.clone()))
            .collect();
        let selected_id = self.draft.as_ref().map(|d| d.id.clone());
        let draft = &mut self.draft;
        let filter = &mut self.filter;
        let view = &mut self.view;
        let mut left = Vec::new();
        let mut right = Vec::new();
        widgets::two_up_at(
            ui,
            1100.0,
            |ui| {
                widgets::panel(
                    ui,
                    &pal,
                    ctx.t("Workflows"),
                    Some(
                        ctx.t(
                            "Each runs as a role; anything that changes data waits for approval.",
                        ),
                    ),
                    |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if can_edit
                                && widgets::primary(ui, &pal, ctx.t("New workflow")).clicked()
                            {
                                left.push(Act::New);
                            }
                            let label = format!("{} ({})", ctx.t("Run due now"), due.len());
                            if ui
                                .add_enabled(can_edit && !due.is_empty(), egui::Button::new(label))
                                .clicked()
                            {
                                left.push(Act::RunDue);
                            }
                        });
                        text_field(ui, ctx.t("Filter"), filter, "name or description");
                        ui.add_space(6.0);
                        if list.is_empty() {
                            widgets::empty_state(
                                ui,
                                &pal,
                                ctx.t("No workflows yet. Start from a template."),
                            );
                        }
                        for (w, last) in list.iter().zip(&last) {
                            if !widgets::matches(filter, &[&w.name, &w.description]) {
                                continue;
                            }
                            let mine = covers(role, w.run_as);
                            widgets::card(ui, &pal, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    let selected = selected_id.as_deref() == Some(w.id.as_str());
                                    if ui
                                        .selectable_label(selected, RichText::new(&w.name).strong())
                                        .clicked()
                                    {
                                        left.push(Act::Edit(w.id.clone()));
                                    }
                                    widgets::badge(ui, &pal, &w.trigger.describe(), pal.info);
                                    widgets::badge(
                                        ui,
                                        &pal,
                                        &format!("as {}", w.run_as.label()),
                                        pal.accent,
                                    );
                                    if !w.enabled {
                                        widgets::badge(ui, &pal, "off", pal.muted);
                                    }
                                    if due.contains(&w.id) {
                                        widgets::badge(ui, &pal, "due", pal.warn);
                                    }
                                    if let Some(s) = last {
                                        widgets::badge(
                                            ui,
                                            &pal,
                                            s.label(),
                                            status_colour(&pal, *s),
                                        );
                                    }
                                });
                                if !w.description.is_empty() {
                                    ui.label(
                                        RichText::new(&w.description).size(12.5).color(pal.muted),
                                    );
                                }
                                ui.horizontal(|ui| {
                                    let ok = can_edit && mine;
                                    if ui
                                        .add_enabled(ok, egui::Button::new(ctx.t("Run")))
                                        .clicked()
                                    {
                                        left.push(Act::Run(w.id.clone(), false));
                                    }
                                    if ui
                                        .add_enabled(ok, egui::Button::new(ctx.t("Dry run")))
                                        .clicked()
                                    {
                                        left.push(Act::Run(w.id.clone(), true));
                                    }
                                    let toggle = if w.enabled {
                                        "Turn trigger off"
                                    } else {
                                        "Turn trigger on"
                                    };
                                    if ui.add_enabled(ok, egui::Button::new(toggle)).clicked() {
                                        left.push(Act::Enable(w.id.clone(), !w.enabled));
                                    }
                                    if !mine {
                                        ui.label(
                                            RichText::new(format!(
                                                "needs a role covering {}",
                                                w.run_as.label()
                                            ))
                                            .size(12.0)
                                            .color(pal.muted),
                                        );
                                    }
                                });
                            });
                            ui.add_space(6.0);
                        }
                    },
                );
            },
            |ui| match draft {
                Some(d) => edit_workflow(ui, ctx, d, &wiki, view, can_edit, &mut right),
                None => {
                    widgets::panel(ui, &pal, ctx.t("Editor"), None, |ui| {
                        widgets::empty_state(
                            ui,
                            &pal,
                            ctx.t("Pick a workflow to edit it, start a new one, or add one from Templates."),
                        );
                    });
                }
            },
        );
        acts.extend(left);
        acts.extend(right);
    }

    fn runs_page(&mut self, ui: &mut Ui, ctx: &mut SmbContext, acts: &mut Vec<Act>) {
        let pal = ctx.pal;
        let role = ctx.engine.role();
        let runs: Vec<WorkflowRun> = ctx
            .engine
            .ws
            .workflow_runs
            .iter()
            .rev()
            .take(60)
            .cloned()
            .collect();
        if self.selected_run.is_none() {
            self.selected_run = runs
                .iter()
                .find(|r| r.status.is_open())
                .map(|r| r.id.clone());
        }
        let selected = self.selected_run.clone();
        let asking = self.ai.as_ref().map(|(id, _)| id.clone());
        let answers = &mut self.answers;
        let mut left = Vec::new();
        let mut right = Vec::new();
        widgets::two_up_at(
            ui,
            1100.0,
            |ui| {
                widgets::panel(
                    ui,
                    &pal,
                    ctx.t("Runs"),
                    Some(ctx.t("Newest first. Waiting runs need you.")),
                    |ui| {
                        if runs.is_empty() {
                            widgets::empty_state(ui, &pal, ctx.t("No runs yet."));
                        }
                        for r in &runs {
                            ui.horizontal_wrapped(|ui| {
                                let sel = selected.as_deref() == Some(r.id.as_str());
                                let text = format!("{}  {}", r.started_at, r.workflow.name);
                                if ui.selectable_label(sel, text).clicked() {
                                    left.push(Act::OpenRun(r.id.clone()));
                                }
                                widgets::badge(
                                    ui,
                                    &pal,
                                    r.status.label(),
                                    status_colour(&pal, r.status),
                                );
                                if r.dry_run {
                                    widgets::badge(ui, &pal, "dry run", pal.muted);
                                }
                            });
                        }
                    },
                );
            },
            |ui| {
                let Some(run) = selected
                    .as_deref()
                    .and_then(|id| runs.iter().find(|r| r.id == id))
                else {
                    widgets::panel(ui, &pal, ctx.t("Run"), None, |ui| {
                        widgets::empty_state(ui, &pal, ctx.t("Select a run."));
                    });
                    return;
                };
                run_detail(ui, ctx, run, role, asking.as_deref(), answers, &mut right);
            },
        );
        acts.extend(left);
        acts.extend(right);
    }
}

fn run_detail(
    ui: &mut Ui,
    ctx: &SmbContext,
    run: &WorkflowRun,
    role: Role,
    asking: Option<&str>,
    answers: &mut Vec<String>,
    acts: &mut Vec<Act>,
) {
    let pal = ctx.pal;
    let mine = covers(role, run.workflow.run_as) && role.has(Permission::EditWorkflows);
    widgets::panel(ui, &pal, &run.workflow.name, Some(&run.id), |ui| {
        ui.horizontal_wrapped(|ui| {
            widgets::badge(
                ui,
                &pal,
                run.status.label(),
                status_colour(&pal, run.status),
            );
            widgets::badge(
                ui,
                &pal,
                &format!("as {}", run.workflow.run_as.label()),
                pal.accent,
            );
            widgets::badge(ui, &pal, &run.started_by, pal.info);
            if run.dry_run {
                widgets::badge(ui, &pal, "dry run", pal.muted);
            }
        });
        ui.label(
            RichText::new(format!(
                "Started {}{}",
                run.started_at,
                if run.finished_at.is_empty() {
                    String::new()
                } else {
                    format!(", ended {}", run.finished_at)
                }
            ))
            .size(12.0)
            .color(pal.muted),
        );
        if !covers(role, run.workflow.run_as) {
            ui.label(
                ctx.t("Details are shown to roles that can do everything this run's role can."),
            );
            return;
        }
        ui.add_space(8.0);
        run_strip(ui, &pal, run);
        ui.add_space(6.0);
        match run.status {
            RunStatus::AwaitingApproval => {
                widgets::card(ui, &pal, |ui| {
                    ui.label(
                        RichText::new(ctx.t("Waiting for approval"))
                            .strong()
                            .color(pal.warn),
                    );
                    ui.label(RichText::new(&run.waiting).size(14.5));
                    ui.label(
                        RichText::new(
                            ctx.t("Check the outputs below first. Nothing has been written yet."),
                        )
                        .size(12.0)
                        .color(pal.muted),
                    );
                    ui.horizontal(|ui| {
                        let approve = egui::Button::new(
                            RichText::new(ctx.t("Approve"))
                                .color(pal.on_accent)
                                .strong(),
                        )
                        .fill(pal.accent);
                        if ui.add_enabled(mine, approve).clicked() {
                            acts.push(Act::Approve(run.id.clone()));
                        }
                        if ui
                            .add_enabled(mine, egui::Button::new(ctx.t("Reject")))
                            .clicked()
                        {
                            acts.push(Act::Reject(run.id.clone()));
                        }
                    });
                });
            }
            RunStatus::AwaitingAi => {
                widgets::card(ui, &pal, |ui| {
                    ui.label(
                        RichText::new(ctx.t("Waiting for the AI"))
                            .strong()
                            .color(pal.warn),
                    );
                    let busy = asking == Some(run.id.as_str());
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(mine && !busy, egui::Button::new(ctx.t("Ask the AI")))
                            .clicked()
                        {
                            acts.push(Act::AskAi(run.id.clone()));
                        }
                        if busy {
                            ui.spinner();
                            ui.label(ctx.t("Asking..."));
                        }
                        if ui
                            .add_enabled(mine, egui::Button::new(ctx.t("Reject")))
                            .clicked()
                        {
                            acts.push(Act::Reject(run.id.clone()));
                        }
                    });
                    answers.resize(run.prompts.len(), String::new());
                    for (i, p) in run.prompts.iter().enumerate() {
                        egui::CollapsingHeader::new(format!("Prompt {}", i + 1))
                            .id_salt(("prompt", &run.id, i))
                            .show(ui, |ui| {
                                ui.label(RichText::new(p).size(12.5).monospace());
                            });
                        text_area(
                            ui,
                            &format!("Answer {} (or let the AI write it)", i + 1),
                            &mut answers[i],
                            3,
                        );
                    }
                    let filled =
                        !answers.is_empty() && answers.iter().all(|a| !a.trim().is_empty());
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                mine && filled && !busy,
                                egui::Button::new(ctx.t("Hand in my answers")),
                            )
                            .clicked()
                        {
                            acts.push(Act::Answer(run.id.clone()));
                        }
                    });
                });
            }
            _ => {}
        }
        ui.add_space(8.0);
        ui.label(RichText::new(ctx.t("Outputs")).strong());
        let mut any = false;
        if let Some(obj) = run.context.as_object() {
            for (k, v) in obj.iter().filter(|(k, _)| !HIDDEN.contains(&k.as_str())) {
                any = true;
                match v {
                    Value::Object(o) if o.contains_key("items") => {
                        let n = o.get("count").map(text_of).unwrap_or_default();
                        egui::CollapsingHeader::new(format!("{k}: {n} item(s)"))
                            .id_salt(("out", &run.id, k))
                            .show(ui, |ui| {
                                for it in o["items"].as_array().into_iter().flatten().take(30) {
                                    ui.label(RichText::new(it.to_string()).size(11.5).monospace());
                                }
                            });
                    }
                    other => {
                        let text = text_of(other);
                        egui::CollapsingHeader::new(k.as_str())
                            .id_salt(("out", &run.id, k))
                            .default_open(text.len() < 4000)
                            .show(ui, |ui| {
                                if ui.small_button(ctx.t("Copy")).clicked() {
                                    ui.ctx().copy_text(text.clone());
                                }
                                ui.add(
                                    egui::Label::new(RichText::new(&text).size(12.5))
                                        .selectable(true),
                                );
                            });
                    }
                }
            }
        }
        if !any {
            ui.label(RichText::new(ctx.t("No outputs yet.")).color(pal.muted));
        }
        ui.add_space(8.0);
        egui::CollapsingHeader::new(RichText::new(ctx.t("Log")).strong())
            .id_salt(("log", &run.id))
            .default_open(matches!(run.status, RunStatus::Failed))
            .show(ui, |ui| {
                for e in &run.log {
                    let c = if e.ok { pal.text } else { pal.bad };
                    ui.label(
                        RichText::new(format!("{:>2}  {:<9} {}", e.step, e.kind, e.text))
                            .size(12.0)
                            .monospace()
                            .color(c),
                    );
                }
            });
    });
}

fn templates_page(ui: &mut Ui, ctx: &mut SmbContext, acts: &mut Vec<Act>) {
    let pal = ctx.pal;
    let role = ctx.engine.role();
    let can_edit = role.has(Permission::EditWorkflows);
    widgets::panel(
        ui,
        &pal,
        ctx.t("Templates"),
        Some(ctx.t("Ready-made workflows by role. Adding one gives you a copy to adjust.")),
        |ui| {
            for (key, suits, w) in templates() {
                widgets::card(ui, &pal, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&w.name).strong().size(15.0));
                        widgets::badge(ui, &pal, suits, pal.info);
                        widgets::badge(ui, &pal, &format!("as {}", w.run_as.label()), pal.accent);
                        widgets::badge(ui, &pal, &w.trigger.describe(), pal.muted);
                    });
                    ui.label(&w.description);
                    for (i, s) in w.steps.iter().enumerate() {
                        ui.label(
                            RichText::new(format!("{}. {}", i + 1, s.describe()))
                                .size(12.5)
                                .color(pal.muted),
                        );
                    }
                    let ok = can_edit && covers(role, w.run_as);
                    if ui
                        .add_enabled(ok, egui::Button::new(ctx.t("Add to my workflows")))
                        .clicked()
                    {
                        acts.push(Act::AddTemplate(key));
                    }
                });
                ui.add_space(6.0);
            }
        },
    );
}

fn edit_workflow(
    ui: &mut Ui,
    ctx: &SmbContext,
    d: &mut Workflow,
    wiki: &[(String, String)],
    view: &mut EditorView,
    can_edit: bool,
    acts: &mut Vec<Act>,
) {
    let EditorView {
        show_json,
        selected_step: sel,
    } = view;
    let pal = ctx.pal;
    let role = ctx.engine.role();
    let subtitle = (!d.id.is_empty()).then(|| d.id.clone());
    let title = if d.id.is_empty() {
        ctx.t("New workflow")
    } else {
        ctx.t("Edit workflow")
    };
    widgets::panel(ui, &pal, title, subtitle.as_deref(), |ui| {
        text_field(ui, ctx.t("Name"), &mut d.name, "");
        text_area(ui, ctx.t("Description"), &mut d.description, 2);
        pick(
            ui,
            "wf_run_as",
            ctx.t("Runs as"),
            &mut d.run_as,
            &role_options(),
        );
        ui.checkbox(&mut d.enabled, ctx.t("Trigger enabled"));

        let mut kind = trigger_kind(&d.trigger);
        let kinds = vec![
            (0usize, "Manual".to_string()),
            (1, "Schedule".to_string()),
            (2, "Condition".to_string()),
            (3, "Event".to_string()),
        ];
        if pick(ui, "wf_trigger", ctx.t("Trigger"), &mut kind, &kinds) {
            d.trigger = match kind {
                1 => Trigger::Schedule { every_days: 7 },
                2 => Trigger::Condition {
                    metric: Metric::RunwayMonths,
                    op: Cmp::Lt,
                    threshold: 4.0,
                },
                3 => Trigger::Event {
                    event: "order.paid".into(),
                },
                _ => Trigger::Manual,
            };
        }
        match &mut d.trigger {
            Trigger::Manual => {}
            Trigger::Schedule { every_days } => {
                let mut n = i64::from(*every_days);
                int_field(ui, ctx.t("Every (days)"), &mut n, 1..=365);
                *every_days = u32::try_from(n).unwrap_or(1);
            }
            Trigger::Condition {
                metric,
                op,
                threshold,
            } => {
                let metrics: Vec<(Metric, String)> = Metric::ALL
                    .iter()
                    .map(|m| (*m, m.label().to_string()))
                    .collect();
                pick(ui, "wf_metric", ctx.t("When"), metric, &metrics);
                let ops: Vec<(Cmp, String)> = Cmp::ALL
                    .iter()
                    .map(|c| (*c, c.symbol().to_string()))
                    .collect();
                pick(ui, "wf_op", ctx.t("is"), op, &ops);
                ui.horizontal(|ui| {
                    let l = ui.label(ctx.t("Threshold"));
                    ui.add(egui::DragValue::new(threshold).speed(0.5))
                        .labelled_by(l.id);
                });
            }
            Trigger::Event { event } => {
                text_field(ui, ctx.t("Event"), event, "order.paid, stock.low, ...");
            }
        }
        ui.label(
            RichText::new(d.trigger.describe())
                .size(12.0)
                .color(pal.muted),
        );

        ui.add_space(8.0);
        ui.label(RichText::new(ctx.t("Steps")).strong());
        ui.label(
            RichText::new(ctx.t("Values: {{today}}, {{company}}, {{context}}, {{metrics.runway_months}}, {{list.count}}, and {{item.field}} inside a for-each step."))
                .size(12.0)
                .color(pal.muted),
        );
        let failing = validate(d)
            .err()
            .and_then(|e| {
                e.strip_prefix("Step ")
                    .and_then(|r| r.split(':').next())
                    .and_then(|n| n.parse::<usize>().ok())
            })
            .map(|n| n.saturating_sub(1));
        let mut op: Option<(usize, i8)> = None;
        let n = d.steps.len();
        if n == 0 {
            widgets::empty_state(ui, &pal, ctx.t("No steps yet. Add one below."));
        }
        for i in 0..n {
            let lists: Vec<String> = d.steps[..i]
                .iter()
                .filter_map(|s| match s {
                    Step::Query { into, .. } => Some(into.clone()),
                    _ => None,
                })
                .collect();
            let selected = *sel == Some(i);
            let resp = step_node(ui, &pal, i, n, &d.steps[i], selected, failing == Some(i));
            if resp.clicked() {
                *sel = if selected { None } else { Some(i) };
            }
            if selected {
                let step = &mut d.steps[i];
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 44,
                        right: 8,
                        top: 4,
                        bottom: 10,
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(i > 0, egui::Button::new(ctx.t("Move up")).small())
                                .clicked()
                            {
                                op = Some((i, -1));
                            }
                            if ui
                                .add_enabled(
                                    i + 1 < n,
                                    egui::Button::new(ctx.t("Move down")).small(),
                                )
                                .clicked()
                            {
                                op = Some((i, 1));
                            }
                            if ui.small_button(ctx.t("Remove")).clicked() {
                                op = Some((i, 0));
                            }
                        });
                        edit_step(ui, ctx, step, i, &lists, wiki);
                    });
            }
        }
        if let Some((i, dir)) = op {
            match dir {
                0 => {
                    d.steps.remove(i);
                    *sel = None;
                }
                -1 => {
                    d.steps.swap(i, i - 1);
                    *sel = Some(i - 1);
                }
                _ => {
                    d.steps.swap(i, i + 1);
                    *sel = Some(i + 1);
                }
            }
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(match *sel {
                Some(i) => format!("{} {}:", ctx.t("Add after step"), i + 1),
                None => ctx.t("Add step:").to_string(),
            });
            for (k, label) in [
                ("query", "Query"),
                ("condition", "Condition"),
                ("ai", "AI"),
                ("compose", "Compose"),
                ("approval", "Approval"),
                ("tool", "Tool"),
            ] {
                if ui.button(label).clicked() {
                    let at = sel.map_or(d.steps.len(), |i| (i + 1).min(d.steps.len()));
                    d.steps.insert(at, new_step(k));
                    *sel = Some(at);
                }
            }
        });

        ui.add_space(8.0);
        let check = validate(d);
        let allowed = covers(role, d.run_as);
        match &check {
            Ok(()) if allowed => {
                ui.label(RichText::new(ctx.t("Ready to save.")).color(pal.good));
            }
            Ok(()) => {
                ui.label(
                    RichText::new(format!(
                        "Your role cannot save a workflow that runs as {}.",
                        d.run_as.label()
                    ))
                    .color(pal.bad),
                );
            }
            Err(e) => {
                ui.label(RichText::new(e).color(pal.bad));
            }
        }
        ui.horizontal(|ui| {
            let ok = can_edit && allowed && check.is_ok();
            if ui
                .add_enabled(ok, egui::Button::new(ctx.t("Save")))
                .clicked()
            {
                acts.push(Act::Save);
            }
            if !d.id.is_empty() {
                if ui
                    .add_enabled(can_edit && allowed, egui::Button::new(ctx.t("Revert")))
                    .clicked()
                {
                    acts.push(Act::Edit(d.id.clone()));
                }
                if ui
                    .add_enabled(can_edit && allowed, egui::Button::new(ctx.t("Delete")))
                    .clicked()
                {
                    acts.push(Act::Delete(d.id.clone()));
                }
            }
            ui.checkbox(show_json, ctx.t("Show JSON"));
        });
        if *show_json {
            let text = serde_json::to_string_pretty(d).unwrap_or_default();
            if ui.small_button(ctx.t("Copy JSON")).clicked() {
                ui.ctx().copy_text(text.clone());
            }
            ui.add(egui::Label::new(RichText::new(text).size(11.5).monospace()).selectable(true));
        }
    });
}

fn edit_step(
    ui: &mut Ui,
    ctx: &SmbContext,
    step: &mut Step,
    i: usize,
    lists: &[String],
    wiki: &[(String, String)],
) {
    let each = list_options(lists);
    match step {
        Step::Query { source, into } => {
            let mut kind = source_kind(source);
            let kinds: Vec<(usize, String)> = (0..9)
                .map(|k| (k, source_default(k).label().to_string()))
                .collect();
            if pick(ui, ("src", i), ctx.t("Load"), &mut kind, &kinds) {
                *source = source_default(kind);
            }
            match source {
                Source::OverdueInvoices {
                    min_days,
                    rest_days,
                } => {
                    int_field(ui, ctx.t("Overdue by at least (days)"), min_days, 1..=365);
                    int_field(
                        ui,
                        ctx.t("Skip if reminded within (days)"),
                        rest_days,
                        0..=90,
                    );
                }
                Source::LowStock { at_most } => {
                    int_field(ui, ctx.t("Stock at most"), at_most, 0..=100_000)
                }
                Source::RenewingContracts { within_days } => {
                    int_field(ui, ctx.t("Renewing within (days)"), within_days, 1..=365);
                }
                Source::OpenTasks { project } => {
                    let mut p = project.clone().unwrap_or_default();
                    if text_field(ui, ctx.t("Project"), &mut p, "all projects") {
                        *project = (!p.trim().is_empty()).then_some(p);
                    }
                }
                Source::WikiLines { page_id } => {
                    let pages: Vec<(String, String)> = wiki.to_vec();
                    pick(ui, ("wiki", i), ctx.t("Page"), page_id, &pages);
                }
                Source::ContractBudget { at_least_pct } => {
                    int_field(ui, ctx.t("Used at least (%)"), at_least_pct, 1..=500);
                }
                Source::DraftInvoices | Source::OpenOnboarding | Source::UnbilledTime => {}
            }
            text_field(ui, ctx.t("Into"), into, "list name");
        }
        Step::Condition {
            value,
            op,
            threshold,
        } => {
            text_field(ui, ctx.t("Value"), value, "{{overdue.count}}");
            let ops: Vec<(Cmp, String)> = Cmp::ALL
                .iter()
                .map(|c| (*c, c.symbol().to_string()))
                .collect();
            pick(ui, ("op", i), ctx.t("is"), op, &ops);
            ui.horizontal(|ui| {
                let l = ui.label(ctx.t("Threshold"));
                ui.add(egui::DragValue::new(threshold).speed(0.5))
                    .labelled_by(l.id);
            });
        }
        Step::Ai {
            prompt,
            into,
            for_each,
        } => {
            pick(ui, ("each", i), ctx.t("Run"), for_each, &each);
            text_area(ui, ctx.t("Prompt"), prompt, 4);
            text_field(ui, ctx.t("Answer into"), into, "name");
        }
        Step::Compose {
            template,
            into,
            for_each,
            separator,
        } => {
            pick(ui, ("each", i), ctx.t("Run"), for_each, &each);
            text_area(ui, ctx.t("Template"), template, 3);
            text_field(ui, ctx.t("Into"), into, "name");
            let mut sep = separator.replace('\n', "\\n");
            if text_field(ui, ctx.t("Join with"), &mut sep, "\\n") {
                *separator = sep.replace("\\n", "\n");
            }
        }
        Step::Approval { message } => {
            text_field(ui, ctx.t("Ask"), message, "what the person approves");
        }
        Step::Tool {
            tool,
            args,
            for_each,
        } => {
            let options: Vec<(String, String)> = tools::TOOLS
                .iter()
                .filter(|t| t.group != Group::Workflows)
                .map(|t| {
                    (
                        t.name.to_string(),
                        format!("{}{}", t.name, if t.writes { " (writes)" } else { "" }),
                    )
                })
                .collect();
            if pick(ui, ("tool", i), ctx.t("Tool"), tool, &options) {
                *args = json!({});
            }
            pick(ui, ("each", i), ctx.t("Run"), for_each, &each);
            let Some(spec) = tools::find(tool) else {
                return;
            };
            ui.label(
                RichText::new(spec.description)
                    .size(12.0)
                    .color(ctx.pal.muted),
            );
            if !args.is_object() {
                *args = json!({});
            }
            for a in spec.args {
                let mut buf = args.get(a.name).map(text_of).unwrap_or_default();
                let label = format!("{}{}", a.name, if a.required { " *" } else { "" });
                let changed = ui
                    .horizontal(|ui| {
                        let l = ui.label(label).on_hover_text(a.help);
                        ui.add(
                            egui::TextEdit::singleline(&mut buf)
                                .hint_text(a.help)
                                .desired_width(280.0),
                        )
                        .labelled_by(l.id)
                        .changed()
                    })
                    .inner;
                if changed {
                    if let Some(o) = args.as_object_mut() {
                        if buf.is_empty() {
                            o.remove(a.name);
                        } else {
                            let v = match a.kind {
                                ArgKind::Int => buf
                                    .trim()
                                    .parse::<i64>()
                                    .map(Value::from)
                                    .unwrap_or(Value::String(buf)),
                                ArgKind::Bool => match buf.trim() {
                                    "true" => Value::Bool(true),
                                    "false" => Value::Bool(false),
                                    _ => Value::String(buf),
                                },
                                _ => Value::String(buf),
                            };
                            o.insert(a.name.into(), v);
                        }
                    }
                }
            }
        }
    }
}

fn shop_page(ui: &mut Ui, ctx: &mut SmbContext, report: Option<&Value>, acts: &mut Vec<Act>) {
    let pal = ctx.pal;
    let root = ctx.engine.bus_root(None);
    let status = ctx.engine.bus_status(&root);
    widgets::panel(
        ui,
        &pal,
        ctx.t("Craft bus"),
        Some(ctx.t("Events between the embedded crafts on the craft-biz bus. Each craft drains its own inbox; SMBCraft watches what they did.")),
        |ui| {
            ui.label(
                RichText::new(format!(
                    "Bus folder: {}",
                    status["root"].as_str().unwrap_or_default()
                ))
                .size(12.0)
                .color(pal.muted),
            );
            if status["linked"] != true {
                ui.label(
                    RichText::new(ctx.t("Not linked to the embedded crafts: workflows use SMBCraft's own records."))
                        .size(12.5)
                        .color(pal.warn),
                );
            }
            for c in status["crafts"].as_array().cloned().unwrap_or_default() {
                let name = c["craft"].as_str().unwrap_or_default().to_string();
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&name).strong());
                    if c["can_view"] != true {
                        widgets::badge(ui, &pal, "not for your role", pal.muted);
                        return;
                    }
                    let waiting = c["waiting"].as_u64().unwrap_or(0);
                    let rejected = c["rejected"].as_u64().unwrap_or(0);
                    widgets::badge(
                        ui,
                        &pal,
                        &format!("{waiting} waiting"),
                        if waiting > 0 { pal.warn } else { pal.muted },
                    );
                    widgets::badge(
                        ui,
                        &pal,
                        &format!("{} applied", c["applied"].as_u64().unwrap_or(0)),
                        pal.good,
                    );
                    widgets::badge(
                        ui,
                        &pal,
                        &format!("{rejected} rejected"),
                        if rejected > 0 { pal.bad } else { pal.muted },
                    );
                });
                for f in c["recent_rejections"].as_array().cloned().unwrap_or_default() {
                    ui.label(
                        RichText::new(format!(
                            "    {} {}: {}",
                            f["source"].as_str().unwrap_or_default(),
                            f["kind"].as_str().unwrap_or_default(),
                            f["error"].as_str().unwrap_or_default()
                        ))
                        .size(12.0)
                        .color(pal.bad),
                    );
                }
            }
            ui.label(
                RichText::new(ctx.t("BillCraft books ShopCraft orders and approved time, StockCraft moves stock for shop sales and returns, TaskCraft files task requests. Open a craft and drain its inbox to apply waiting events; a rejected event keeps its reason here until it is fixed and retried."))
                    .size(12.5),
            );
            let may_watch = ctx.engine.role().has(Permission::EditWorkflows);
            ui.horizontal(|ui| {
                if !may_watch {
                    ui.disable();
                }
                if ui.button(ctx.t("Preview")).clicked() {
                    acts.push(Act::BusWatch(true));
                }
                if widgets::primary(ui, &pal, ctx.t("Watch now")).clicked() {
                    acts.push(Act::BusWatch(false));
                }
            });
            if let Some(r) = report {
                ui.add_space(8.0);
                let title = if r["dry_run"] == true {
                    ctx.t("Preview")
                } else {
                    ctx.t("Last watch")
                };
                ui.label(RichText::new(title).strong());
                let events = r["events"].as_array().cloned().unwrap_or_default();
                if events.is_empty() {
                    ui.label(RichText::new(ctx.t("Nothing new on the bus.")).color(pal.muted));
                }
                for e in events {
                    let c = match e["outcome"].as_str() {
                        Some("applied") => pal.good,
                        Some("rejected") => pal.bad,
                        _ => pal.muted,
                    };
                    ui.horizontal_wrapped(|ui| {
                        widgets::badge(ui, &pal, e["outcome"].as_str().unwrap_or_default(), c);
                        ui.label(format!(
                            "{} {}: {}",
                            e["source"].as_str().unwrap_or_default(),
                            e["kind"].as_str().unwrap_or_default(),
                            e["note"].as_str().unwrap_or_default()
                        ));
                    });
                }
            }
            ui.add_space(8.0);
            ui.label(RichText::new(ctx.t("History")).strong());
            let recent = status["recent"].as_array().cloned().unwrap_or_default();
            if recent.is_empty() {
                ui.label(RichText::new(ctx.t("No events seen yet.")).color(pal.muted));
            }
            for r in recent {
                ui.label(
                    RichText::new(format!(
                        "{}  {:<8} {} {} {}: {}",
                        r["at"].as_str().unwrap_or_default(),
                        r["outcome"].as_str().unwrap_or_default(),
                        r["inbox"].as_str().unwrap_or_default(),
                        r["source"].as_str().unwrap_or_default(),
                        r["kind"].as_str().unwrap_or_default(),
                        r["note"].as_str().unwrap_or_default()
                    ))
                    .size(12.0)
                    .monospace(),
                );
            }
        },
    );
}
