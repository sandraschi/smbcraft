//! Workflows: stored, role-bound automations built from the same tools as
//! the MCP server.
//!
//! A run is a small state machine kept in the workspace. It pauses at every
//! approval gate until a person approves it, and at every AI step until the
//! caller hands in the model's answers, so the core never blocks on a network
//! call and nothing writes data before a person said yes. Writing tool steps
//! must come after an approval step; validation refuses anything else.

use crate::auth::{Permission, Role};
use crate::model::{format_eur, format_money, ContractStatus, InvoiceStatus};
use crate::tools::{self, Group};
use crate::{SmbEngine, SmbError};
use chrono::{Local, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

/// Runs kept per workspace; older finished runs are dropped first.
pub const MAX_RUNS: usize = 200;
/// Names a step may not write to: they are filled in by the runner.
pub const RESERVED: &[&str] = &[
    "today", "company", "metrics", "event", "context", "item", "workflow", "last",
];
/// Runway reported when there is no burn, so conditions stay numeric.
pub const NO_BURN_RUNWAY: f64 = 999.0;

/// A craft and its records: `None` without a database, an error when it
/// cannot be read.
type LinkedRows = (&'static str, Result<Option<Vec<Value>>, SmbError>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cmp {
    Lt,
    Le,
    Gt,
    Ge,
}

impl Cmp {
    pub const ALL: [Cmp; 4] = [Cmp::Lt, Cmp::Le, Cmp::Gt, Cmp::Ge];

    pub fn symbol(self) -> &'static str {
        match self {
            Cmp::Lt => "<",
            Cmp::Le => "<=",
            Cmp::Gt => ">",
            Cmp::Ge => ">=",
        }
    }

    pub fn holds(self, a: f64, b: f64) -> bool {
        match self {
            Cmp::Lt => a < b,
            Cmp::Le => a <= b,
            Cmp::Gt => a > b,
            Cmp::Ge => a >= b,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Metric {
    RunwayMonths,
    CashCents,
    OutstandingCents,
    OverdueInvoices,
    LowStockItems,
    TopClientSharePct,
}

impl Metric {
    pub const ALL: [Metric; 6] = [
        Metric::RunwayMonths,
        Metric::CashCents,
        Metric::OutstandingCents,
        Metric::OverdueInvoices,
        Metric::LowStockItems,
        Metric::TopClientSharePct,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Metric::RunwayMonths => "runway_months",
            Metric::CashCents => "cash_cents",
            Metric::OutstandingCents => "outstanding_cents",
            Metric::OverdueInvoices => "overdue_invoices",
            Metric::LowStockItems => "low_stock_items",
            Metric::TopClientSharePct => "top_client_share_pct",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Metric::RunwayMonths => "Runway (months)",
            Metric::CashCents => "Cash (cents)",
            Metric::OutstandingCents => "Outstanding (cents)",
            Metric::OverdueInvoices => "Overdue invoices",
            Metric::LowStockItems => "Products at 5 or fewer",
            Metric::TopClientSharePct => "Top client share (%)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Trigger {
    /// Only when someone runs it.
    Manual,
    /// Due when the last real run started at least `every_days` ago.
    Schedule { every_days: u32 },
    /// Due when the metric comparison holds (at most once a day).
    Condition {
        metric: Metric,
        op: Cmp,
        threshold: f64,
    },
    /// Runs when another craft's event of this kind arrives.
    Event { event: String },
}

impl Trigger {
    pub fn describe(&self) -> String {
        match self {
            Trigger::Manual => "Manual".into(),
            Trigger::Schedule { every_days: 1 } => "Every day".into(),
            Trigger::Schedule { every_days } => format!("Every {every_days} days"),
            Trigger::Condition {
                metric,
                op,
                threshold,
            } => format!("When {} {} {threshold}", metric.label(), op.symbol()),
            Trigger::Event { event } => format!("On event {event}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    /// Sent invoices past due by `min_days`, skipping those reminded within
    /// `rest_days`.
    OverdueInvoices {
        min_days: i64,
        rest_days: i64,
    },
    DraftInvoices,
    LowStock {
        at_most: i64,
    },
    RenewingContracts {
        within_days: i64,
    },
    OpenTasks {
        #[serde(default)]
        project: Option<String>,
    },
    /// One item per line or numbered step of a wiki page.
    WikiLines {
        page_id: String,
    },
    /// Unfinished onboarding steps of active team members.
    OpenOnboarding,
    /// Billable, uninvoiced time per client.
    UnbilledTime,
    /// Contracts whose logged time is worth at least this share of their value.
    ContractBudget {
        at_least_pct: i64,
    },
}

impl Source {
    pub fn label(&self) -> &'static str {
        match self {
            Source::OverdueInvoices { .. } => "Overdue invoices",
            Source::DraftInvoices => "Draft invoices",
            Source::LowStock { .. } => "Low stock",
            Source::RenewingContracts { .. } => "Contracts up for renewal",
            Source::OpenTasks { .. } => "Open tasks",
            Source::WikiLines { .. } => "Wiki page lines",
            Source::OpenOnboarding => "Open onboarding steps",
            Source::UnbilledTime => "Unbilled time per client",
            Source::ContractBudget { .. } => "Contracts over budget share",
        }
    }

    /// What the run-as role needs to read this source.
    pub fn permissions(&self) -> &'static [Permission] {
        match self {
            Source::OverdueInvoices { .. } | Source::DraftInvoices => {
                &[Permission::ViewInvoices, Permission::ViewClients]
            }
            Source::LowStock { .. } => &[Permission::ViewCatalog],
            Source::RenewingContracts { .. } => {
                &[Permission::ViewContracts, Permission::ViewClients]
            }
            Source::OpenTasks { .. } => &[Permission::ViewTasks],
            Source::WikiLines { .. } => &[Permission::ViewWiki],
            Source::OpenOnboarding => &[Permission::ViewTeam],
            Source::UnbilledTime => &[Permission::ViewTime, Permission::ViewClients],
            Source::ContractBudget { .. } => &[Permission::ViewTime, Permission::ViewContracts],
        }
    }
}

fn default_separator() -> String {
    "\n\n".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Step {
    /// Load records into a named list: `{{into.count}}`, `{{into.items}}`.
    Query { source: Source, into: String },
    /// Stop the run (status Stopped) unless `value op threshold` holds.
    Condition {
        value: String,
        op: Cmp,
        threshold: f64,
    },
    /// Ask the model; once, or once per item of a list (answer stored on the
    /// item under `into`).
    Ai {
        prompt: String,
        into: String,
        #[serde(default)]
        for_each: Option<String>,
    },
    /// Fill a text template, or join one line per item.
    Compose {
        template: String,
        into: String,
        #[serde(default)]
        for_each: Option<String>,
        #[serde(default = "default_separator")]
        separator: String,
    },
    /// Wait for a person to approve; required before any writing tool.
    Approval { message: String },
    /// Call an MCP tool; once, or once per item of a list.
    Tool {
        tool: String,
        #[serde(default)]
        args: Value,
        #[serde(default)]
        for_each: Option<String>,
    },
}

impl Step {
    pub fn kind(&self) -> &'static str {
        match self {
            Step::Query { .. } => "query",
            Step::Condition { .. } => "condition",
            Step::Ai { .. } => "ai",
            Step::Compose { .. } => "compose",
            Step::Approval { .. } => "approval",
            Step::Tool { .. } => "tool",
        }
    }

    pub fn describe(&self) -> String {
        let each = |f: &Option<String>| {
            f.as_deref()
                .map(|l| format!(" for each item of {l}"))
                .unwrap_or_default()
        };
        match self {
            Step::Query { source, into } => format!("Load {} into {into}", source.label()),
            Step::Condition {
                value,
                op,
                threshold,
            } => format!("Continue only if {value} {} {threshold}", op.symbol()),
            Step::Ai { into, for_each, .. } => {
                format!("Ask the AI{} into {into}", each(for_each))
            }
            Step::Compose { into, for_each, .. } => {
                format!("Compose text{} into {into}", each(for_each))
            }
            Step::Approval { message } => format!("Approval: {message}"),
            Step::Tool { tool, for_each, .. } => format!("Call {tool}{}", each(for_each)),
        }
    }
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Workflow {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub run_as: Role,
    pub trigger: Trigger,
    pub steps: Vec<Step>,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Running,
    AwaitingApproval,
    AwaitingAi,
    Completed,
    Stopped,
    Failed,
    Rejected,
}

impl RunStatus {
    pub fn label(self) -> &'static str {
        match self {
            RunStatus::Running => "Running",
            RunStatus::AwaitingApproval => "Awaiting approval",
            RunStatus::AwaitingAi => "Awaiting AI",
            RunStatus::Completed => "Completed",
            RunStatus::Stopped => "Stopped",
            RunStatus::Failed => "Failed",
            RunStatus::Rejected => "Rejected",
        }
    }

    pub fn is_open(self) -> bool {
        matches!(
            self,
            RunStatus::Running | RunStatus::AwaitingApproval | RunStatus::AwaitingAi
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    pub step: usize,
    pub kind: String,
    pub text: String,
    pub ok: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkflowRun {
    pub id: String,
    pub workflow_id: String,
    /// The workflow as it was when the run started; edits do not change a
    /// run in flight.
    pub workflow: Workflow,
    pub started_at: String,
    #[serde(default)]
    pub finished_at: String,
    pub status: RunStatus,
    pub dry_run: bool,
    /// How the run started: manual, schedule, condition or event:<kind>.
    #[serde(default)]
    pub started_by: String,
    pub next_step: usize,
    #[serde(default)]
    pub approved: bool,
    /// Approval message while awaiting approval.
    #[serde(default)]
    pub waiting: String,
    /// Prompts while awaiting the AI.
    #[serde(default)]
    pub prompts: Vec<String>,
    #[serde(default)]
    pub answers: Vec<String>,
    pub context: Value,
    pub log: Vec<LogEntry>,
}

impl WorkflowRun {
    fn note(&mut self, step: usize, kind: &str, text: impl Into<String>, ok: bool) {
        self.log.push(LogEntry {
            step,
            kind: kind.into(),
            text: text.into(),
            ok,
        });
    }

    /// A short summary for lists.
    pub fn summary(&self) -> Value {
        json!({
            "id": self.id,
            "workflow_id": self.workflow_id,
            "workflow": self.workflow.name,
            "status": self.status,
            "status_label": self.status.label(),
            "dry_run": self.dry_run,
            "started_by": self.started_by,
            "started_at": self.started_at,
            "finished_at": self.finished_at,
            "waiting": self.waiting,
            "prompts": self.prompts.len(),
        })
    }
}

/// True when `a` holds every permission `b` holds.
pub fn covers(a: Role, b: Role) -> bool {
    Permission::ALL.iter().all(|p| !b.has(*p) || a.has(*p))
}

fn is_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !RESERVED.contains(&s)
}

/// Whether a step of undo or redo is one that starts the company over and so
/// clears its runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartOver {
    No,
    Undone,
    Again,
}

/// Runs are a record of what happened, so undo and redo leave them as they
/// are: going back to a run a person had just approved would let it write a
/// second time. One that comes back because starting over is undone loses its
/// approval and has to be started afresh. Any other run that is not there now
/// had finished and was dropped as too old, so it stays away.
pub(crate) fn keep_runs(restored: &mut Vec<WorkflowRun>, now: &[WorkflowRun], over: StartOver) {
    if over != StartOver::Undone {
        restored.retain(|run| now.iter().any(|r| r.id == run.id));
    }
    for run in restored.iter_mut() {
        match now.iter().find(|r| r.id == run.id) {
            Some(current) => *run = current.clone(),
            None if run.status.is_open() => run.approved = false,
            None => {}
        }
    }
    if over == StartOver::Again {
        return;
    }
    for run in now {
        if !restored.iter().any(|r| r.id == run.id) {
            restored.push(run.clone());
        }
    }
}

/// Check a workflow before it is saved.
pub fn validate(wf: &Workflow) -> Result<(), String> {
    if wf.name.trim().is_empty() {
        return Err("Give the workflow a name.".into());
    }
    if wf.steps.is_empty() {
        return Err("A workflow needs at least one step.".into());
    }
    if wf.steps.len() > 50 {
        return Err("A workflow can have at most 50 steps.".into());
    }
    match &wf.trigger {
        Trigger::Schedule { every_days: 0 } => {
            return Err("A schedule needs at least one day between runs.".into())
        }
        Trigger::Event { event } if event.trim().is_empty() => {
            return Err("An event trigger needs an event name, e.g. order.paid.".into())
        }
        _ => {}
    }
    let mut lists: Vec<&str> = Vec::new();
    let mut approved = false;
    for (i, step) in wf.steps.iter().enumerate() {
        let n = i + 1;
        let check_list = |f: &Option<String>| -> Result<(), String> {
            match f {
                Some(l) if !lists.contains(&l.as_str()) => Err(format!(
                    "Step {n}: '{l}' is not a list loaded by an earlier query step."
                )),
                _ => Ok(()),
            }
        };
        match step {
            Step::Query { source, into } => {
                if !is_name(into) {
                    return Err(format!(
                        "Step {n}: '{into}' must be a lowercase name (a-z, 0-9, _) and not one of {}.",
                        RESERVED.join(", ")
                    ));
                }
                if let Source::WikiLines { page_id } = source {
                    if page_id.trim().is_empty() {
                        return Err(format!("Step {n}: choose a wiki page."));
                    }
                }
                lists.push(into);
            }
            Step::Condition { value, .. } => {
                if !value.contains("{{") {
                    return Err(format!(
                        "Step {n}: the condition value should read a value, e.g. {{{{overdue.count}}}}."
                    ));
                }
            }
            Step::Ai {
                prompt,
                into,
                for_each,
            } => {
                if prompt.trim().is_empty() {
                    return Err(format!("Step {n}: write the prompt."));
                }
                if !is_name(into) {
                    return Err(format!("Step {n}: '{into}' is not a usable name."));
                }
                check_list(for_each)?;
            }
            Step::Compose {
                template,
                into,
                for_each,
                ..
            } => {
                if template.trim().is_empty() {
                    return Err(format!("Step {n}: write the template."));
                }
                if !is_name(into) {
                    return Err(format!("Step {n}: '{into}' is not a usable name."));
                }
                check_list(for_each)?;
            }
            Step::Approval { message } => {
                if message.trim().is_empty() {
                    return Err(format!("Step {n}: say what the person approves."));
                }
                approved = true;
            }
            Step::Tool {
                tool,
                args,
                for_each,
            } => {
                let spec = tools::find(tool).ok_or_else(|| format!("Step {n}: no tool {tool}."))?;
                if spec.group == Group::Workflows {
                    return Err(format!(
                        "Step {n}: workflow tools cannot run inside a workflow."
                    ));
                }
                if spec.writes && !approved {
                    return Err(format!(
                        "Step {n}: {tool} changes data, so an approval step must come before it."
                    ));
                }
                let obj = match args {
                    Value::Null => None,
                    Value::Object(o) => Some(o),
                    _ => return Err(format!("Step {n}: arguments must be a JSON object.")),
                };
                for a in spec.args.iter().filter(|a| a.required) {
                    if obj.is_none_or(|o| !o.contains_key(a.name)) {
                        return Err(format!("Step {n}: {tool} needs '{}'.", a.name));
                    }
                }
                if let Some(o) = obj {
                    for k in o.keys() {
                        if !spec.args.iter().any(|a| a.name == k) {
                            return Err(format!("Step {n}: {tool} has no argument '{k}'."));
                        }
                    }
                }
                check_list(for_each)?;
            }
        }
    }
    Ok(())
}

// ---- templates ({{path}} values) -----------------------------------------

fn lookup<'a>(ctx: &'a Value, item: Option<&'a Value>, path: &str) -> Option<&'a Value> {
    let mut parts = path.trim().split('.');
    let first = parts.next()?;
    let mut cur = if first == "item" {
        item?
    } else {
        ctx.get(first)?
    };
    for p in parts {
        cur = match cur {
            Value::Array(a) => a.get(p.parse::<usize>().ok()?)?,
            _ => cur.get(p)?,
        };
    }
    Some(cur)
}

fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Replace every `{{path}}` with its value as text.
pub fn render(tpl: &str, ctx: &Value, item: Option<&Value>) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = tpl;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after
            .find("}}")
            .ok_or_else(|| format!("A '{{{{' is not closed in: {tpl}"))?;
        let path = after[..end].trim();
        let v = lookup(ctx, item, path).ok_or_else(|| format!("Unknown value {{{{{path}}}}}"))?;
        out.push_str(&text_of(v));
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Render every string in a JSON value; a string that is exactly one
/// `{{path}}` keeps the value's type (a number stays a number).
pub fn render_value(v: &Value, ctx: &Value, item: Option<&Value>) -> Result<Value, String> {
    Ok(match v {
        Value::String(s) => {
            let t = s.trim();
            if t.starts_with("{{") && t.ends_with("}}") && t.matches("{{").count() == 1 {
                let path = t[2..t.len() - 2].trim();
                lookup(ctx, item, path)
                    .cloned()
                    .ok_or_else(|| format!("Unknown value {{{{{path}}}}}"))?
            } else {
                Value::String(render(s, ctx, item)?)
            }
        }
        Value::Array(a) => Value::Array(
            a.iter()
                .map(|x| render_value(x, ctx, item))
                .collect::<Result<_, _>>()?,
        ),
        Value::Object(o) => {
            let mut m = serde_json::Map::new();
            for (k, x) in o {
                m.insert(k.clone(), render_value(x, ctx, item)?);
            }
            Value::Object(m)
        }
        other => other.clone(),
    })
}

fn set_var(ctx: &mut Value, name: &str, v: Value) -> Result<(), String> {
    ctx.as_object_mut()
        .ok_or("The run context is damaged.")?
        .insert(name.into(), v);
    Ok(())
}

fn list_items(ctx: &Value, name: &str) -> Result<Vec<Value>, String> {
    ctx.get(name)
        .and_then(|v| v.get("items"))
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(|| format!("'{name}' is not a list from a query step."))
}

fn set_item_field(
    ctx: &mut Value,
    list: &str,
    k: usize,
    field: &str,
    v: Value,
) -> Result<(), String> {
    ctx.get_mut(list)
        .and_then(|l| l.get_mut("items"))
        .and_then(|i| i.get_mut(k))
        .and_then(Value::as_object_mut)
        .ok_or_else(|| format!("Item {k} of '{list}' is missing."))?
        .insert(field.into(), v);
    Ok(())
}

fn parse_day(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

/// Split a wiki body into steps: one per line, and numbered steps written on
/// one line ("1. a 2. b") become separate items.
pub fn wiki_lines(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in body.lines() {
        let chars: Vec<char> = line.chars().collect();
        let mut cuts = vec![0usize];
        for i in 1..chars.len() {
            let starts_number = chars[i].is_ascii_digit() && chars[i - 1] == ' ' && {
                let mut j = i;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    j += 1;
                }
                j + 1 < chars.len() && chars[j] == '.' && chars[j + 1] == ' '
            };
            if starts_number {
                cuts.push(i);
            }
        }
        cuts.push(chars.len());
        for w in cuts.windows(2) {
            let piece: String = chars[w[0]..w[1]].iter().collect();
            let piece = piece.trim();
            let piece = piece
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .trim_start_matches(['.', ')', '-', '*'])
                .trim();
            if !piece.is_empty() {
                out.push(piece.to_string());
            }
        }
    }
    out
}

fn level_tone(reminders: u32) -> (u32, &'static str) {
    match reminders {
        0 => (1, "friendly"),
        1 => (2, "firm"),
        _ => (3, "final notice"),
    }
}

impl SmbEngine {
    fn now_stamp() -> String {
        Local::now().format("%Y-%m-%d %H:%M").to_string()
    }

    /// Metric values as the workflow engine sees them.
    pub fn workflow_metrics(&self, today: NaiveDate) -> Value {
        let s = self.compute_summary();
        let runway = if s.monthly_burn_cents <= 0 {
            NO_BURN_RUNWAY
        } else {
            ((s.total_cash_cents as f64 / s.monthly_burn_cents as f64) * 10.0).round() / 10.0
        };
        let overdue = self
            .ws
            .invoices
            .iter()
            .filter(|i| {
                i.status == InvoiceStatus::Sent && parse_day(&i.due_date).is_some_and(|d| d < today)
            })
            .count();
        let low = self.ws.products.iter().filter(|p| p.stock_qty <= 5).count();
        let total: i64 = self.ws.invoices.iter().map(|i| i.amount_cents).sum();
        let mut top = 0i64;
        for c in &self.ws.clients {
            let v: i64 = self
                .ws
                .invoices
                .iter()
                .filter(|i| i.client_id == c.id)
                .map(|i| i.amount_cents)
                .sum();
            top = top.max(v);
        }
        let share = if total > 0 {
            ((top as f64 / total as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        let mut m = json!({
            "runway_months": runway,
            "cash_cents": s.total_cash_cents,
            "outstanding_cents": s.outstanding_cents,
            "overdue_invoices": overdue,
            "low_stock_items": low,
            "top_client_share_pct": share,
        });
        // Linked: receivables come from BillCraft and stock from StockCraft;
        // cash and runway stay on SMBCraft's own accounts. A figure whose
        // craft cannot be read is null, and no condition holds on it.
        if s.lacks(&["BuchCraft"]) {
            m["runway_months"] = Value::Null;
        }
        if let Some(links) = self.links.as_ref() {
            m["low_stock_items"] = crate::fleet::stock_low(links.db_dir.as_deref(), 5)
                .map_or(Value::Null, |rows| json!(rows.map_or(0, |rows| rows.len())));
        }
        if let Some(links) = self.book_links() {
            let dir = links.db_dir.as_deref();
            let Ok(bills) = crate::fleet::bill_invoices(dir, &["issued", "overdue", "paid"]) else {
                for key in [
                    "outstanding_cents",
                    "overdue_invoices",
                    "top_client_share_pct",
                ] {
                    m[key] = Value::Null;
                }
                return m;
            };
            let bills = bills.unwrap_or_default();
            let open: Vec<&crate::fleet::BillInvoiceRow> = bills
                .iter()
                .filter(|i| i.status == "issued" || i.status == "overdue")
                .collect();
            m["outstanding_cents"] = json!(open.iter().map(|i| i.gross_cents).sum::<i64>());
            m["overdue_invoices"] = json!(open
                .iter()
                .filter(
                    |i| i.status == "overdue" || parse_day(&i.due_date).is_some_and(|d| d < today)
                )
                .count());
            let total: i64 = bills.iter().map(|i| i.gross_cents).sum();
            let mut per_client: std::collections::BTreeMap<&str, i64> = Default::default();
            for i in &bills {
                *per_client.entry(i.customer_id.as_str()).or_default() += i.gross_cents;
            }
            let top = per_client.values().copied().max().unwrap_or(0);
            m["top_client_share_pct"] = json!(if total > 0 {
                ((top as f64 / total as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            });
        }
        m
    }

    /// `None` when the figure's craft cannot be read.
    fn metric_value(&self, m: Metric, today: NaiveDate) -> Option<f64> {
        self.workflow_metrics(today)[m.key()].as_f64()
    }

    fn client_name(&self, id: &str) -> (String, String) {
        self.ws
            .clients
            .iter()
            .find(|c| c.id == id)
            .map(|c| {
                let name = if c.company.trim().is_empty() {
                    c.name.clone()
                } else {
                    format!("{} ({})", c.name, c.company)
                };
                (name, c.email.clone())
            })
            .unwrap_or_else(|| (id.to_string(), String::new()))
    }

    /// Records of a source the embedded crafts own, read from their database
    /// when SMBCraft is linked to them: the craft and its rows (`None` when the
    /// craft has no database yet, an error when it cannot be read). `None` for
    /// sources SMBCraft keeps itself.
    fn linked_source(&self, source: &Source, today: NaiveDate) -> Option<LinkedRows> {
        let links = match source {
            Source::OverdueInvoices { .. } | Source::DraftInvoices => self.book_links()?,
            _ => self.links.as_ref()?,
        };
        let dir = links.db_dir.as_deref();
        Some(match source {
            Source::OverdueInvoices {
                min_days,
                rest_days,
            } => (
                "billcraft",
                crate::fleet::bill_invoices(dir, &["issued", "overdue"]).map(|rows| rows.map(|rows| {
                    rows.into_iter()
                        .filter_map(|i| {
                            let days = (today - parse_day(&i.due_date)?).num_days();
                            if days < (*min_days).max(1) {
                                return None;
                            }
                            let sent = self.ws.bill_reminders.iter().find(|r| r.invoice_id == i.id);
                            if let Some(last) = sent.and_then(|r| parse_day(&r.last)) {
                                if (today - last).num_days() < *rest_days {
                                    return None;
                                }
                            }
                            let count = sent.map(|r| r.count).unwrap_or(0);
                            let (level, tone) = level_tone(count);
                            let title = if i.notes.trim().is_empty() {
                                i.id.clone()
                            } else {
                                i.notes.clone()
                            };
                            Some(json!({
                                "id": i.id, "client_id": i.customer_id, "client_name": i.customer_name,
                                "client_email": i.customer_email, "title": title,
                                "amount_cents": i.gross_cents, "amount": format_eur(i.gross_cents),
                                "due_date": i.due_date, "days_overdue": days, "status": i.status,
                                "reminders_sent": count, "level": level, "tone": tone,
                            }))
                        })
                        .collect()
                })),
            ),
            Source::DraftInvoices => (
                "billcraft",
                crate::fleet::bill_invoices(dir, &["draft"]).map(|rows| rows.map(|rows| {
                    rows.into_iter()
                        .map(|i| {
                            json!({
                                "id": i.id, "client_name": i.customer_name, "client_email": i.customer_email,
                                "title": if i.notes.trim().is_empty() { i.id.clone() } else { i.notes.clone() },
                                "amount_cents": i.gross_cents, "amount": format_eur(i.gross_cents),
                                "due_date": i.due_date,
                            })
                        })
                        .collect()
                })),
            ),
            Source::LowStock { at_most } => (
                "stockcraft",
                crate::fleet::stock_low(dir, *at_most).map(|rows| rows.map(|rows| {
                    rows.into_iter()
                        .map(|p| {
                            json!({
                                "id": p.sku, "sku": p.sku, "name": p.name, "stock_qty": p.qty_on_hand,
                                "min_stock": p.min_stock, "unit_cost": format_eur(p.unit_cost_cents),
                            })
                        })
                        .collect()
                })),
            ),
            Source::OpenTasks { project } => (
                "taskcraft",
                crate::fleet::open_issues(dir).map(|rows| rows.map(|rows| {
                    rows.into_iter()
                        .filter(|t| {
                            project.as_deref().is_none_or(|p| {
                                p.trim().is_empty()
                                    || t.project_key.eq_ignore_ascii_case(p)
                                    || t.project_name.eq_ignore_ascii_case(p)
                            })
                        })
                        .map(|t| {
                            json!({
                                "id": t.key, "title": t.title, "project": t.project_name,
                                "priority": t.priority, "status": t.status, "due_date": t.due_date,
                            })
                        })
                        .collect()
                })),
            ),
            _ => return None,
        })
    }

    /// Records of a query source, with any extra top-level fields. Invoices,
    /// stock and tasks come from BillCraft, StockCraft and TaskCraft when
    /// SMBCraft is linked to them.
    pub fn workflow_source(&self, source: &Source, today: NaiveDate) -> Result<Value, String> {
        let mut extra = serde_json::Map::new();
        if let Some((craft, rows)) = self.linked_source(source, today) {
            extra.insert("from".into(), json!(craft));
            let items = rows.map_err(|e| e.to_string())?.unwrap_or_else(|| {
                extra.insert(
                    "note".into(),
                    json!(format!("{craft} has no database yet; nothing to read")),
                );
                Vec::new()
            });
            extra.insert("count".into(), json!(items.len()));
            extra.insert("items".into(), Value::Array(items));
            return Ok(Value::Object(extra));
        }
        let items: Vec<Value> = match source {
            Source::OverdueInvoices {
                min_days,
                rest_days,
            } => self
                .ws
                .invoices
                .iter()
                .filter(|i| i.status == InvoiceStatus::Sent)
                .filter_map(|i| {
                    let due = parse_day(&i.due_date)?;
                    let days = (today - due).num_days();
                    if days < (*min_days).max(1) {
                        return None;
                    }
                    if let Some(last) = parse_day(&i.last_reminder) {
                        if (today - last).num_days() < *rest_days {
                            return None;
                        }
                    }
                    let (name, email) = self.client_name(&i.client_id);
                    let (level, tone) = level_tone(i.reminder_count);
                    Some(json!({
                        "id": i.id, "client_id": i.client_id, "client_name": name,
                        "client_email": email, "title": i.title,
                        "amount_cents": i.amount_cents, "amount": format_money(i.amount_cents, self.ws.currency),
                        "due_date": i.due_date, "days_overdue": days,
                        "reminders_sent": i.reminder_count, "level": level, "tone": tone,
                    }))
                })
                .collect(),
            Source::DraftInvoices => self
                .ws
                .invoices
                .iter()
                .filter(|i| i.status == InvoiceStatus::Draft)
                .map(|i| {
                    let (name, email) = self.client_name(&i.client_id);
                    json!({
                        "id": i.id, "client_name": name, "client_email": email,
                        "title": i.title, "amount_cents": i.amount_cents,
                        "amount": format_money(i.amount_cents, self.ws.currency), "due_date": i.due_date,
                    })
                })
                .collect(),
            Source::LowStock { at_most } => self
                .ws
                .products
                .iter()
                .filter(|p| p.stock_qty <= *at_most)
                .map(|p| {
                    json!({
                        "id": p.id, "sku": p.sku, "name": p.name, "stock_qty": p.stock_qty,
                        "unit_price": format_money(p.unit_price_cents, self.ws.currency),
                    })
                })
                .collect(),
            Source::RenewingContracts { within_days } => self
                .contracts_view()
                .iter()
                .filter(|c| c.status == ContractStatus::Active)
                .filter_map(|c| {
                    let d = parse_day(&c.renewal_date)?;
                    let left = (d - today).num_days();
                    if left < 0 || left > *within_days {
                        return None;
                    }
                    let (name, _) = self.client_name(&c.client_id);
                    Some(json!({
                        "id": c.id, "title": c.title, "client_name": name,
                        "renewal_date": c.renewal_date, "days_left": left,
                        "value": format_eur(c.value_cents),
                    }))
                })
                .collect(),
            Source::OpenTasks { project } => self
                .ws
                .tasks
                .iter()
                .filter(|t| !t.done)
                .filter(|t| {
                    project
                        .as_deref()
                        .is_none_or(|p| p.trim().is_empty() || t.project.eq_ignore_ascii_case(p))
                })
                .map(|t| {
                    json!({
                        "id": t.id, "title": t.title, "project": t.project,
                        "priority": format!("{:?}", t.priority).to_lowercase(),
                    })
                })
                .collect(),
            Source::WikiLines { page_id } => {
                let page = self
                    .ws
                    .wiki_pages
                    .iter()
                    .find(|w| w.id == *page_id)
                    .ok_or_else(|| format!("No wiki page {page_id}."))?;
                extra.insert("title".into(), json!(page.title));
                wiki_lines(&page.body)
                    .into_iter()
                    .enumerate()
                    .map(|(i, l)| json!({ "n": i + 1, "line": l }))
                    .collect()
            }
            Source::OpenOnboarding => self
                .ws
                .members
                .iter()
                .filter(|m| m.active)
                .flat_map(|m| {
                    m.onboarding_steps.iter().filter(|s| !s.done).map(move |s| {
                        json!({ "member_id": m.id, "member_name": m.name, "step": s.label })
                    })
                })
                .collect(),
            Source::UnbilledTime => self.unbilled_time(Some(today)),
            Source::ContractBudget { at_least_pct } => self
                .contract_budgets()
                .into_iter()
                .filter(|c| c["used_pct"].as_f64().unwrap_or(0.0) >= *at_least_pct as f64)
                .collect(),
        };
        extra.insert("count".into(), json!(items.len()));
        extra.insert("items".into(), Value::Array(items));
        Ok(Value::Object(extra))
    }

    /// Start a run. It goes as far as it can and stops at an approval gate,
    /// an AI step, a failed condition, an error or the end.
    pub(crate) fn workflow_start(
        &mut self,
        wf_id: &str,
        dry_run: bool,
        started_by: &str,
        event: Value,
    ) -> Result<WorkflowRun, SmbError> {
        let wf = self
            .ws
            .workflows
            .iter()
            .find(|w| w.id == wf_id)
            .cloned()
            .ok_or_else(|| SmbError::NotFound(format!("workflow:{wf_id}")))?;
        if !covers(self.active_role, wf.run_as) {
            return Err(SmbError::Forbidden(format!(
                "'{}' runs as {}, which can do things role '{}' cannot.",
                wf.name,
                wf.run_as.label(),
                self.active_role.label()
            )));
        }
        let today = self.today();
        let metrics = if wf.run_as.has(Permission::ViewDashboard) {
            self.workflow_metrics(today)
        } else {
            json!({})
        };
        let prev = self.active_role;
        self.active_role = wf.run_as;
        let context = crate::assistant::context(self);
        self.active_role = prev;
        let mut run = WorkflowRun {
            id: format!("run_{}", &Uuid::new_v4().simple().to_string()[..8]),
            workflow_id: wf.id.clone(),
            started_at: Self::now_stamp(),
            finished_at: String::new(),
            status: RunStatus::Running,
            dry_run,
            started_by: started_by.into(),
            next_step: 0,
            approved: false,
            waiting: String::new(),
            prompts: Vec::new(),
            answers: Vec::new(),
            context: json!({
                "today": today.format("%Y-%m-%d").to_string(),
                "company": self.ws.title,
                "workflow": wf.name,
                "metrics": metrics,
                "event": event,
                "context": context,
            }),
            log: Vec::new(),
            workflow: wf,
        };
        run.note(
            0,
            "start",
            format!(
                "{} run started ({started_by}) as {}",
                if dry_run { "Dry" } else { "Real" },
                run.workflow.run_as.label()
            ),
            true,
        );
        self.workflow_advance(&mut run);
        self.store_run(&run);
        Ok(run)
    }

    fn store_run(&mut self, run: &WorkflowRun) {
        if let Some(slot) = self.ws.workflow_runs.iter_mut().find(|r| r.id == run.id) {
            *slot = run.clone();
        } else {
            self.ws.workflow_runs.push(run.clone());
        }
        while self.ws.workflow_runs.len() > MAX_RUNS {
            match self
                .ws
                .workflow_runs
                .iter()
                .position(|r| !r.status.is_open())
            {
                Some(i) => {
                    self.ws.workflow_runs.remove(i);
                }
                None => break,
            }
        }
    }

    fn workflow_advance(&mut self, run: &mut WorkflowRun) {
        let prev = self.active_role;
        self.active_role = run.workflow.run_as;
        run.status = RunStatus::Running;
        let today = self.today();
        loop {
            let i = run.next_step;
            let Some(step) = run.workflow.steps.get(i).cloned() else {
                run.status = RunStatus::Completed;
                run.note(i, "end", "Completed", true);
                break;
            };
            match self.workflow_step(run, i, &step, today) {
                Ok(StepFlow::Next) => run.next_step += 1,
                Ok(StepFlow::Wait) => break,
                Ok(StepFlow::Stop(why)) => {
                    run.status = RunStatus::Stopped;
                    run.note(i + 1, step.kind(), why, true);
                    break;
                }
                Err(e) => {
                    run.status = RunStatus::Failed;
                    run.note(i + 1, step.kind(), e, false);
                    break;
                }
            }
        }
        if !run.status.is_open() {
            run.finished_at = Self::now_stamp();
            run.waiting.clear();
        }
        self.active_role = prev;
    }

    fn workflow_step(
        &mut self,
        run: &mut WorkflowRun,
        i: usize,
        step: &Step,
        today: NaiveDate,
    ) -> Result<StepFlow, String> {
        let n = i + 1;
        match step {
            Step::Query { source, into } => {
                if let Some(p) = source
                    .permissions()
                    .iter()
                    .find(|p| !run.workflow.run_as.has(**p))
                {
                    return Err(format!(
                        "{} cannot read {} (needs {p:?}).",
                        run.workflow.run_as.label(),
                        source.label()
                    ));
                }
                let data = self.workflow_source(source, today)?;
                let count = data["count"].as_u64().unwrap_or(0);
                set_var(&mut run.context, into, data)?;
                run.note(
                    n,
                    "query",
                    format!("{}: {count} found", source.label()),
                    true,
                );
                Ok(StepFlow::Next)
            }
            Step::Condition {
                value,
                op,
                threshold,
            } => {
                let raw = render(value, &run.context, None)?;
                let v: f64 = raw
                    .trim()
                    .parse()
                    .map_err(|_| format!("'{raw}' is not a number"))?;
                if op.holds(v, *threshold) {
                    run.note(
                        n,
                        "condition",
                        format!("{v} {} {threshold}: yes", op.symbol()),
                        true,
                    );
                    Ok(StepFlow::Next)
                } else {
                    Ok(StepFlow::Stop(format!(
                        "Stopped: {v} {} {threshold} does not hold",
                        op.symbol()
                    )))
                }
            }
            Step::Ai {
                prompt,
                into,
                for_each,
            } => {
                if !run.answers.is_empty() {
                    let answers = std::mem::take(&mut run.answers);
                    let asked = std::mem::take(&mut run.prompts);
                    if answers.len() != asked.len() {
                        return Err(format!(
                            "Expected {} answers, got {}.",
                            asked.len(),
                            answers.len()
                        ));
                    }
                    match for_each {
                        Some(list) => {
                            for (k, a) in answers.iter().enumerate() {
                                set_item_field(&mut run.context, list, k, into, json!(a))?;
                            }
                        }
                        None => set_var(
                            &mut run.context,
                            into,
                            json!(answers.first().cloned().unwrap_or_default()),
                        )?,
                    }
                    run.note(
                        n,
                        "ai",
                        format!("AI answered {} prompt(s)", answers.len()),
                        true,
                    );
                    return Ok(StepFlow::Next);
                }
                let prompts: Vec<String> = match for_each {
                    Some(list) => list_items(&run.context, list)?
                        .iter()
                        .map(|it| render(prompt, &run.context, Some(it)))
                        .collect::<Result<_, _>>()?,
                    None => vec![render(prompt, &run.context, None)?],
                };
                if prompts.is_empty() {
                    run.note(n, "ai", "No items, nothing to ask", true);
                    return Ok(StepFlow::Next);
                }
                run.note(
                    n,
                    "ai",
                    format!("Waiting for the AI ({} prompt(s))", prompts.len()),
                    true,
                );
                run.prompts = prompts;
                run.status = RunStatus::AwaitingAi;
                Ok(StepFlow::Wait)
            }
            Step::Compose {
                template,
                into,
                for_each,
                separator,
            } => {
                let text = match for_each {
                    Some(list) => list_items(&run.context, list)?
                        .iter()
                        .map(|it| render(template, &run.context, Some(it)))
                        .collect::<Result<Vec<_>, _>>()?
                        .join(separator),
                    None => render(template, &run.context, None)?,
                };
                run.note(
                    n,
                    "compose",
                    format!("{into}: {} characters", text.chars().count()),
                    true,
                );
                set_var(&mut run.context, into, json!(text))?;
                Ok(StepFlow::Next)
            }
            Step::Approval { message } => {
                let msg = render(message, &run.context, None)?;
                if run.dry_run {
                    run.note(n, "approval", format!("Would ask: {msg}"), true);
                    return Ok(StepFlow::Next);
                }
                run.note(n, "approval", format!("Waiting for approval: {msg}"), true);
                run.waiting = msg;
                run.status = RunStatus::AwaitingApproval;
                Ok(StepFlow::Wait)
            }
            Step::Tool {
                tool,
                args,
                for_each,
            } => {
                let spec = tools::find(tool).ok_or_else(|| format!("No tool {tool}."))?;
                if spec.group == Group::Workflows {
                    return Err("Workflow tools cannot run inside a workflow.".into());
                }
                let targets: Vec<Option<Value>> = match for_each {
                    Some(list) => list_items(&run.context, list)?
                        .into_iter()
                        .map(Some)
                        .collect(),
                    None => vec![None],
                };
                let mut calls = 0;
                for it in &targets {
                    let a = render_value(args, &run.context, it.as_ref())?;
                    if spec.writes && run.dry_run {
                        run.note(n, "tool", format!("Would call {tool} {a}"), true);
                        continue;
                    }
                    if spec.writes && !run.approved {
                        return Err(format!("{tool} changes data and nobody approved this run."));
                    }
                    let cmd = tools::command_for(tool, &a)?;
                    if let Some(why) = crate::registry::person_only(&cmd) {
                        return Err(format!("{tool}: {why}"));
                    }
                    let data = self.execute(cmd).map_err(|e| format!("{tool}: {e}"))?;
                    set_var(&mut run.context, "last", data)?;
                    calls += 1;
                }
                if calls > 0 || targets.is_empty() {
                    run.note(n, "tool", format!("{tool}: {calls} call(s)"), true);
                }
                Ok(StepFlow::Next)
            }
        }
    }

    fn open_run(&self, run_id: &str) -> Result<WorkflowRun, SmbError> {
        self.ws
            .workflow_runs
            .iter()
            .find(|r| r.id == run_id)
            .cloned()
            .ok_or_else(|| SmbError::NotFound(format!("run:{run_id}")))
    }

    pub(crate) fn workflow_approve(&mut self, run_id: &str) -> Result<WorkflowRun, SmbError> {
        let mut run = self.open_run(run_id)?;
        if run.status != RunStatus::AwaitingApproval {
            return Err(SmbError::Validation(format!(
                "Run {run_id} is {}, not awaiting approval.",
                run.status.label()
            )));
        }
        if !covers(self.active_role, run.workflow.run_as) {
            return Err(SmbError::Forbidden(format!(
                "Only a role that can do everything {} can do may approve this run.",
                run.workflow.run_as.label()
            )));
        }
        let msg = std::mem::take(&mut run.waiting);
        run.note(
            run.next_step + 1,
            "approval",
            format!("Approved by {}: {msg}", self.active_role.label()),
            true,
        );
        run.approved = true;
        run.next_step += 1;
        self.workflow_advance(&mut run);
        self.store_run(&run);
        Ok(run)
    }

    pub(crate) fn workflow_reject(&mut self, run_id: &str) -> Result<WorkflowRun, SmbError> {
        let mut run = self.open_run(run_id)?;
        if !run.status.is_open() {
            return Err(SmbError::Validation(format!(
                "Run {run_id} already ended ({}).",
                run.status.label()
            )));
        }
        run.status = RunStatus::Rejected;
        run.note(
            run.next_step + 1,
            "approval",
            format!("Rejected by {}", self.active_role.label()),
            true,
        );
        run.waiting.clear();
        run.prompts.clear();
        run.finished_at = Self::now_stamp();
        self.store_run(&run);
        Ok(run)
    }

    pub(crate) fn workflow_answer(
        &mut self,
        run_id: &str,
        answers: Vec<String>,
    ) -> Result<WorkflowRun, SmbError> {
        let mut run = self.open_run(run_id)?;
        if run.status != RunStatus::AwaitingAi {
            return Err(SmbError::Validation(format!(
                "Run {run_id} is {}, not waiting for the AI.",
                run.status.label()
            )));
        }
        if !covers(self.active_role, run.workflow.run_as) {
            return Err(SmbError::Forbidden(
                "This role may not continue that run.".into(),
            ));
        }
        if answers.len() != run.prompts.len() {
            return Err(SmbError::Validation(format!(
                "Run {run_id} asked {} prompt(s); {} answer(s) given.",
                run.prompts.len(),
                answers.len()
            )));
        }
        run.answers = answers;
        self.workflow_advance(&mut run);
        self.store_run(&run);
        Ok(run)
    }

    /// Workflows whose trigger says they should run now.
    pub fn due_workflows(&self) -> Vec<(String, String)> {
        let today = self.today();
        let day = today.format("%Y-%m-%d").to_string();
        let mut out = Vec::new();
        for wf in self.ws.workflows.iter().filter(|w| w.enabled) {
            let mine = || {
                self.ws
                    .workflow_runs
                    .iter()
                    .filter(move |r| r.workflow_id == wf.id && !r.dry_run)
            };
            if mine().any(|r| r.status.is_open()) {
                continue;
            }
            let last = mine()
                .filter_map(|r| r.started_at.get(..10).and_then(parse_day))
                .max();
            let label = match &wf.trigger {
                Trigger::Schedule { every_days } => {
                    let due = last.is_none_or(|d| (today - d).num_days() >= i64::from(*every_days));
                    due.then_some("schedule")
                }
                Trigger::Condition {
                    metric,
                    op,
                    threshold,
                } => {
                    let ran_today = last.is_some_and(|d| d.format("%Y-%m-%d").to_string() == day);
                    (!ran_today
                        && self
                            .metric_value(*metric, today)
                            .is_some_and(|v| op.holds(v, *threshold)))
                    .then_some("condition")
                }
                Trigger::Manual | Trigger::Event { .. } => None,
            };
            if let Some(l) = label {
                out.push((wf.id.clone(), l.to_string()));
            }
        }
        out
    }

    /// Run every due workflow the active role may run.
    pub(crate) fn workflow_run_due(&mut self) -> Value {
        let mut started = Vec::new();
        let mut skipped = Vec::new();
        for (id, why) in self.due_workflows() {
            match self.workflow_start(&id, false, &why, Value::Null) {
                Ok(run) => started.push(run.summary()),
                Err(e) => skipped.push(json!({ "workflow_id": id, "reason": e.to_string() })),
            }
        }
        json!({ "started": started, "skipped": skipped })
    }

    /// Start every enabled workflow listening for `event`. One whose role may
    /// not see the craft the event was for starts without its content.
    pub fn workflow_event(&mut self, event: &str, payload: Value) -> Vec<WorkflowRun> {
        let listening: Vec<(String, Role)> = self
            .ws
            .workflows
            .iter()
            .filter(|w| {
                w.enabled && matches!(&w.trigger, Trigger::Event { event: e } if e == event)
            })
            .map(|w| (w.id.clone(), w.run_as))
            .collect();
        let without_content = json!({
            "source": payload["source"], "event_id": payload["event_id"], "craft": payload["craft"],
        });
        let craft = payload["craft"].as_str();
        listening
            .into_iter()
            .filter_map(|(id, run_as)| {
                let sees = craft.is_none_or(|c| crate::shopbus::may_see_events(run_as, c));
                let content = if sees { &payload } else { &without_content };
                self.workflow_start(&id, false, &format!("event:{event}"), content.clone())
                    .ok()
            })
            .collect()
    }
}

enum StepFlow {
    Next,
    Wait,
    Stop(String),
}

// ---- templates -----------------------------------------------------------

fn tool(name: &str, args: Value) -> Step {
    Step::Tool {
        tool: name.into(),
        args,
        for_each: None,
    }
}

fn tool_each(name: &str, list: &str, args: Value) -> Step {
    Step::Tool {
        tool: name.into(),
        args,
        for_each: Some(list.into()),
    }
}

fn approval(msg: &str) -> Step {
    Step::Approval {
        message: msg.into(),
    }
}

fn query(source: Source, into: &str) -> Step {
    Step::Query {
        source,
        into: into.into(),
    }
}

fn more_than_zero(list: &str) -> Step {
    Step::Condition {
        value: format!("{{{{{list}.count}}}}"),
        op: Cmp::Gt,
        threshold: 0.0,
    }
}

/// Ready-made workflows, by key: (key, role it suits, workflow).
pub fn templates() -> Vec<(&'static str, &'static str, Workflow)> {
    let wf = |name: &str, description: &str, run_as: Role, trigger: Trigger, steps: Vec<Step>| {
        Workflow {
            id: String::new(),
            name: name.into(),
            description: description.into(),
            run_as,
            trigger,
            steps,
            enabled: true,
            created_at: String::new(),
        }
    };
    vec![
        ("payment_reminders", "Bookkeeper", wf(
            "Payment reminders",
            "Drafts a reminder for every overdue invoice, firmer with each reminder already sent, and records them as sent once you approve. SMBCraft does not send email: copy the drafts into your mail.",
            Role::Finance,
            Trigger::Schedule { every_days: 7 },
            vec![
                query(Source::OverdueInvoices { min_days: 1, rest_days: 7 }, "overdue"),
                more_than_zero("overdue"),
                Step::Ai {
                    prompt: "You write payment reminders for {{company}}. Write the body of a short email (no subject line) to {{item.client_name}} about invoice {{item.id}} \"{{item.title}}\" for {{item.amount}}, due {{item.due_date}} and now {{item.days_overdue}} days overdue. This is reminder {{item.level}}; the tone is {{item.tone}}. Ask for payment within 7 days and offer to resend the invoice. Sign as {{company}}. Plain text, under 120 words.".into(),
                    into: "reminder".into(),
                    for_each: Some("overdue".into()),
                },
                Step::Compose {
                    template: "To: {{item.client_name}} <{{item.client_email}}>\nInvoice {{item.id}}, {{item.amount}}, {{item.days_overdue}} days overdue, reminder {{item.level}} ({{item.tone}})\n\n{{item.reminder}}".into(),
                    into: "drafts".into(),
                    for_each: Some("overdue".into()),
                    separator: "\n\n----\n\n".into(),
                },
                approval("Record {{overdue.count}} reminder(s) as sent? Send the drafts by email first."),
                tool_each("smb_record_reminder", "overdue", json!({ "id": "{{item.id}}" })),
            ],
        )),
        ("month_end_close", "Bookkeeper", wf(
            "Month-end close checklist",
            "Builds the month-end checklist from draft and overdue invoices. Read-only: the checklist stays in the run.",
            Role::Finance,
            Trigger::Schedule { every_days: 30 },
            vec![
                query(Source::DraftInvoices, "drafts"),
                query(Source::OverdueInvoices { min_days: 1, rest_days: 0 }, "overdue"),
                Step::Ai {
                    prompt: "{{context}}\n\nPrepare a month-end close checklist for {{company}}: {{drafts.count}} draft invoice(s) to send, {{overdue.count}} overdue invoice(s) to chase, expenses to check for deductibility and VAT, accounts to reconcile. A checklist only.".into(),
                    into: "checklist".into(),
                    for_each: None,
                },
            ],
        )),
        ("weekly_briefing", "CEO", wf(
            "Weekly briefing",
            "AI-written briefing from the dashboard, saved as a snapshot and a wiki page.",
            Role::Ceo,
            Trigger::Schedule { every_days: 7 },
            vec![
                Step::Ai {
                    prompt: "{{context}}\n\nWrite this week's briefing for the CEO of {{company}} in at most 6 bullet points: cash and runway, receivables at risk, open high-priority work, and one recommendation.".into(),
                    into: "brief".into(),
                    for_each: None,
                },
                approval("Save this briefing as a snapshot and a wiki page?"),
                tool("smb_save_snapshot", json!({ "note": "Weekly briefing {{today}}" })),
                tool("smb_add_wiki_page", json!({ "title": "Weekly briefing {{today}}", "category": "Briefing", "body": "{{brief}}" })),
            ],
        )),
        ("runway_alarm", "CEO", wf(
            "Runway alarm",
            "When runway drops under 4 months: AI cost-cut list, a high-priority task and a wiki page.",
            Role::Ceo,
            Trigger::Condition { metric: Metric::RunwayMonths, op: Cmp::Lt, threshold: 4.0 },
            vec![
                Step::Condition { value: "{{metrics.runway_months}}".into(), op: Cmp::Lt, threshold: 4.0 },
                Step::Ai {
                    prompt: "{{context}}\n\nRunway is {{metrics.runway_months}} months. List up to five concrete cost cuts or cash actions for {{company}}, each with the expected monthly effect where the data allows.".into(),
                    into: "cuts".into(),
                    for_each: None,
                },
                approval("Create a task and a wiki page for the runway actions?"),
                tool("smb_request_task", json!({ "title": "Runway {{metrics.runway_months}} months: review cost cuts", "project": "Finance", "priority": "high" })),
                tool("smb_add_wiki_page", json!({ "title": "Runway actions {{today}}", "category": "Finance", "body": "{{cuts}}" })),
            ],
        )),
        ("low_stock_reorder", "Task supervisor", wf(
            "Low-stock reorder",
            "A high-priority reorder task for every product at 5 units or fewer.",
            Role::Stockroom,
            Trigger::Condition { metric: Metric::LowStockItems, op: Cmp::Gt, threshold: 0.0 },
            vec![
                query(Source::LowStock { at_most: 5 }, "low"),
                more_than_zero("low"),
                approval("Create {{low.count}} reorder task(s)?"),
                tool_each("smb_request_task", "low", json!({ "title": "Reorder {{item.sku}} {{item.name}} ({{item.stock_qty}} left)", "project": "Stock", "priority": "high" })),
            ],
        )),
        ("sop_to_tasks", "Task supervisor", wf(
            "SOP to tasks",
            "One task per step of a wiki SOP. Change the page in the query step.",
            Role::Ops,
            Trigger::Manual,
            vec![
                query(Source::WikiLines { page_id: "wik_onboard".into() }, "sop"),
                approval("Create {{sop.count}} task(s) from \"{{sop.title}}\"?"),
                tool_each("smb_request_task", "sop", json!({ "title": "{{item.line}}", "project": "{{sop.title}}", "priority": "medium" })),
            ],
        )),
        ("standup_digest", "Task supervisor", wf(
            "Stand-up digest",
            "Daily list of open tasks posted to the wiki.",
            Role::Ops,
            Trigger::Schedule { every_days: 1 },
            vec![
                query(Source::OpenTasks { project: None }, "open"),
                Step::Compose {
                    template: "- [{{item.priority}}] {{item.title}} ({{item.project}})".into(),
                    into: "list".into(),
                    for_each: Some("open".into()),
                    separator: "\n".into(),
                },
                approval("Post the stand-up digest ({{open.count}} open tasks) to the wiki?"),
                tool("smb_add_wiki_page", json!({ "title": "Stand-up {{today}}", "category": "Stand-up", "body": "Open tasks: {{open.count}}\n\n{{list}}" })),
            ],
        )),
        ("contract_renewals", "Task supervisor", wf(
            "Contract renewals",
            "A task for every active contract renewing within 30 days.",
            Role::Ops,
            Trigger::Schedule { every_days: 7 },
            vec![
                query(Source::RenewingContracts { within_days: 30 }, "renewals"),
                more_than_zero("renewals"),
                approval("Create {{renewals.count}} renewal task(s)?"),
                tool_each("smb_request_task", "renewals", json!({ "title": "Renewal due {{item.renewal_date}}: {{item.title}} ({{item.client_name}})", "project": "Contracts", "priority": "high" })),
            ],
        )),
        ("onboarding_tasks", "HR", wf(
            "Onboarding tasks",
            "A task for every unfinished onboarding step of an active team member. Runs as CEO because team records are CEO-only.",
            Role::Ceo,
            Trigger::Schedule { every_days: 1 },
            vec![
                query(Source::OpenOnboarding, "onboarding"),
                more_than_zero("onboarding"),
                approval("Create {{onboarding.count}} onboarding task(s)?"),
                tool_each("smb_request_task", "onboarding", json!({ "title": "Onboarding {{item.member_name}}: {{item.step}}", "project": "HR", "priority": "medium" })),
            ],
        )),
        ("bill_unbilled_time", "Bookkeeper", wf(
            "Bill unbilled time",
            "One Draft invoice per client from billable time not yet invoiced, at the members' rates, once you approve.",
            Role::Finance,
            Trigger::Schedule { every_days: 30 },
            vec![
                query(Source::UnbilledTime, "clients"),
                more_than_zero("clients"),
                approval("Create {{clients.count}} draft invoice(s) from unbilled time?"),
                tool_each("smb_bill_time", "clients", json!({ "client_id": "{{item.client_id}}" })),
            ],
        )),
        ("contract_budget_watch", "Task supervisor", wf(
            "Contract budget watch",
            "A task for every contract whose logged time is worth 80% or more of its value.",
            Role::Ops,
            Trigger::Schedule { every_days: 7 },
            vec![
                query(Source::ContractBudget { at_least_pct: 80 }, "over"),
                more_than_zero("over"),
                approval("Create {{over.count}} budget task(s)?"),
                tool_each("smb_request_task", "over", json!({ "title": "{{item.title}} ({{item.client_name}}) at {{item.used_pct}}% of its value, {{item.hours}} h logged", "project": "Contracts", "priority": "high" })),
            ],
        )),
        ("at_compliance_calendar", "Austria Founder", wf(
            "Austria (AT) Tax & SVS Compliance Check",
            "Monthly/quarterly reminder to prepare U30 VAT, check SVS (GSVG) reserve, and verify OEGK pre-work registrations.",
            Role::Finance,
            Trigger::Schedule { every_days: 30 },
            vec![
                approval("Create Austria U30 VAT & SVS reserve task for {{today}}?"),
                tool("smb_request_task", json!({ "title": "AT Compliance ({{today}}): File FinanzOnline U30 VAT + verify SVS reserve", "project": "Compliance (AT)", "priority": "high" })),
            ],
        )),
        ("uk_compliance_calendar", "UK Founder", wf(
            "UK HMRC VAT & Companies House Check",
            "Quarterly check for HMRC VAT (MTD), Payments on Account (Jan 31 / Jul 31), and Companies House Confirmation Statement.",
            Role::Finance,
            Trigger::Schedule { every_days: 30 },
            vec![
                approval("Create UK HMRC / Companies House compliance task for {{today}}?"),
                tool("smb_request_task", json!({ "title": "UK Compliance ({{today}}): Check HMRC VAT / MTD + Companies House deadlines", "project": "Compliance (UK)", "priority": "high" })),
            ],
        )),
        ("us_compliance_calendar", "US Founder", wf(
            "US IRS 1040-ES / DE Franchise & 1099 Check",
            "Monthly/quarterly reminder for IRS estimated taxes (Form 1040-ES), Delaware Franchise Tax (Mar 1), and contractor W-9s.",
            Role::Finance,
            Trigger::Schedule { every_days: 30 },
            vec![
                approval("Create US IRS / Delaware compliance task for {{today}}?"),
                tool("smb_request_task", json!({ "title": "US Compliance ({{today}}): Verify IRS 1040-ES / DE Franchise Tax & contractor W-9s", "project": "Compliance (US)", "priority": "high" })),
            ],
        )),
        ("deal_won_handover", "Sales Ops", wf(
            "DealCraft Won -> Onboarding & Contract Task",
            "When DealCraft emits a deal.won bus event, ask approval and file a high-priority onboarding task in TaskCraft.",
            Role::Ops,
            Trigger::Event { event: "deal.won".into() },
            vec![
                approval("Deal won on Craft Bus ({{today}}). File onboarding & invoice hand-off task in TaskCraft?"),
                tool("smb_request_task", json!({ "title": "Onboard won DealCraft customer & verify BillCraft/ContractCraft hand-off ({{today}})", "project": "Sales Handover", "priority": "high" })),
            ],
        )),
        ("shop_order_fulfillment", "Operations", wf(
            "ShopCraft Order -> Fulfillment & Stock Check",
            "When ShopCraft emits a shop.order bus event, ask approval and file a fulfillment task in TaskCraft.",
            Role::Ops,
            Trigger::Event { event: "shop.order".into() },
            vec![
                approval("New ShopCraft order on Craft Bus ({{today}}). File fulfillment & stock check task in TaskCraft?"),
                tool("smb_request_task", json!({ "title": "Fulfill ShopCraft order & confirm StockCraft batch inventory ({{today}})", "project": "Fulfillment", "priority": "normal" })),
            ],
        )),
    ]
}

pub fn template(key: &str) -> Option<Workflow> {
    templates()
        .into_iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, _, w)| w)
}

pub const TEMPLATE_KEYS: &[&str] = &[
    "payment_reminders",
    "month_end_close",
    "weekly_briefing",
    "runway_alarm",
    "low_stock_reorder",
    "sop_to_tasks",
    "standup_digest",
    "contract_renewals",
    "onboarding_tasks",
    "bill_unbilled_time",
    "contract_budget_watch",
    "at_compliance_calendar",
    "uk_compliance_calendar",
    "us_compliance_calendar",
    "deal_won_handover",
    "shop_order_fulfillment",
];

/// The workflows the demo workspace starts with.
pub fn demo_workflows() -> Vec<Workflow> {
    [
        ("wf_reminders", "payment_reminders"),
        ("wf_sop", "sop_to_tasks"),
        ("wf_standup", "standup_digest"),
    ]
    .into_iter()
    .filter_map(|(id, key)| {
        template(key).map(|mut w| {
            w.id = id.into();
            w.created_at = "2026-11-22 09:00".into();
            w
        })
    })
    .collect()
}

impl SmbEngine {
    fn workflow_index(&self, id: &str) -> Result<usize, SmbError> {
        self.ws
            .workflows
            .iter()
            .position(|w| w.id == id)
            .ok_or_else(|| SmbError::NotFound(format!("workflow:{id}")))
    }

    /// Taking the last change back needs what [`covers`] asks for `run_as`.
    fn history_needs_cover(&mut self, run_as: Role) {
        let perms = Permission::ALL.into_iter().filter(|p| run_as.has(*p));
        self.history_also_needs(&perms.collect::<Vec<_>>());
    }

    fn require_covers(&self, run_as: Role, what: &str) -> Result<(), SmbError> {
        if covers(self.active_role, run_as) {
            Ok(())
        } else {
            Err(SmbError::Forbidden(format!(
                "Role '{}' cannot {what} a workflow that runs as {}.",
                self.active_role.label(),
                run_as.label()
            )))
        }
    }

    fn fresh_workflow_id(&self, base: &str) -> String {
        let mut id = base.to_string();
        let mut n = 2;
        while self.ws.workflows.iter().any(|w| w.id == id) {
            id = format!("{base}_{n}");
            n += 1;
        }
        id
    }

    /// What everybody who sees workflows may know about a run. The question
    /// it waits with is filled from its data, so that needs more.
    pub(crate) fn run_brief(&self, r: &WorkflowRun) -> Value {
        let mut brief = r.summary();
        if !covers(self.active_role, r.workflow.run_as) {
            brief["waiting"] = json!("");
        }
        brief
    }

    /// Run details are shown in full only to roles that cover the run-as role.
    fn run_view(&self, r: &WorkflowRun) -> Value {
        if covers(self.active_role, r.workflow.run_as) {
            json!(r)
        } else {
            self.run_brief(r)
        }
    }

    pub(crate) fn workflow_command(&mut self, cmd: crate::Command) -> Result<Value, SmbError> {
        use crate::Command as C;
        match cmd {
            C::ListWorkflows => {
                let due: Vec<String> = self.due_workflows().into_iter().map(|(id, _)| id).collect();
                let list: Vec<Value> = self
                    .ws
                    .workflows
                    .iter()
                    .map(|w| {
                        let last = self
                            .ws
                            .workflow_runs
                            .iter()
                            .rev()
                            .find(|r| r.workflow_id == w.id)
                            .map(|r| self.run_brief(r));
                        json!({
                            "id": w.id, "name": w.name, "description": w.description,
                            "run_as": w.run_as, "trigger": w.trigger,
                            "trigger_text": w.trigger.describe(), "enabled": w.enabled,
                            "steps": w.steps.len(), "can_run": covers(self.active_role, w.run_as),
                            "due": due.contains(&w.id), "last_run": last,
                        })
                    })
                    .collect();
                let open = self
                    .ws
                    .workflow_runs
                    .iter()
                    .filter(|r| r.status.is_open())
                    .count();
                Ok(json!({ "workflows": list, "open_runs": open }))
            }
            C::GetWorkflow { id } => {
                let w = &self.ws.workflows[self.workflow_index(&id)?];
                let steps: Vec<Value> = w
                    .steps
                    .iter()
                    .map(|s| json!({ "step": s, "text": s.describe() }))
                    .collect();
                Ok(json!({ "workflow": w, "trigger_text": w.trigger.describe(), "steps": steps }))
            }
            C::SaveWorkflow { mut workflow } => {
                validate(&workflow).map_err(SmbError::Validation)?;
                self.require_covers(workflow.run_as, "save")?;
                let existing = self
                    .ws
                    .workflows
                    .iter()
                    .position(|w| !workflow.id.is_empty() && w.id == workflow.id);
                let old_role = existing.map(|i| self.ws.workflows[i].run_as);
                if let Some(role) = old_role {
                    self.require_covers(role, "change")?;
                }
                self.snapshot_for_undo();
                for role in old_role.into_iter().chain([workflow.run_as]) {
                    self.history_needs_cover(role);
                }
                match existing {
                    Some(i) => {
                        workflow.created_at = self.ws.workflows[i].created_at.clone();
                        self.ws.workflows[i] = workflow.clone();
                    }
                    _ => {
                        let base = if workflow.id.trim().is_empty() {
                            format!("wf_{}", &Uuid::new_v4().simple().to_string()[..8])
                        } else {
                            workflow.id.trim().to_string()
                        };
                        workflow.id = self.fresh_workflow_id(&base);
                        workflow.created_at = Self::now_stamp();
                        self.ws.workflows.push(workflow.clone());
                    }
                }
                Ok(json!({ "workflow": workflow }))
            }
            C::DeleteWorkflow { id } => {
                let i = self.workflow_index(&id)?;
                self.require_covers(self.ws.workflows[i].run_as, "delete")?;
                self.snapshot_for_undo();
                let w = self.ws.workflows.remove(i);
                self.history_needs_cover(w.run_as);
                Ok(json!({ "deleted": w.id }))
            }
            C::SetWorkflowEnabled { id, enabled } => {
                let i = self.workflow_index(&id)?;
                self.require_covers(self.ws.workflows[i].run_as, "change")?;
                self.snapshot_for_undo();
                self.history_needs_cover(self.ws.workflows[i].run_as);
                self.ws.workflows[i].enabled = enabled;
                Ok(json!({ "id": id, "enabled": enabled }))
            }
            C::WorkflowTemplates => Ok(json!({
                "templates": templates().into_iter().map(|(key, suits, w)| json!({
                    "key": key, "for": suits, "name": w.name, "description": w.description,
                    "run_as": w.run_as, "trigger_text": w.trigger.describe(),
                    "steps": w.steps.iter().map(Step::describe).collect::<Vec<_>>(),
                })).collect::<Vec<_>>()
            })),
            C::AddWorkflowFromTemplate { template: key } => {
                let mut w = template(&key).ok_or_else(|| {
                    SmbError::Validation(format!(
                        "No template '{key}'. Templates: {}",
                        TEMPLATE_KEYS.join(", ")
                    ))
                })?;
                self.require_covers(w.run_as, "add")?;
                w.id = self.fresh_workflow_id(&format!("wf_{key}"));
                w.created_at = Self::now_stamp();
                self.snapshot_for_undo();
                self.history_needs_cover(w.run_as);
                self.ws.workflows.push(w.clone());
                Ok(json!({ "workflow": w }))
            }
            C::RunWorkflow { id, dry_run } => {
                let run = self.workflow_start(&id, dry_run, "manual", Value::Null)?;
                Ok(json!({ "run": run }))
            }
            C::ApproveRun { id } => Ok(json!({ "run": self.workflow_approve(&id)? })),
            C::RejectRun { id } => {
                let run = self.workflow_reject(&id)?;
                Ok(json!({ "run": self.run_view(&run) }))
            }
            C::AnswerRun { id, answers } => {
                Ok(json!({ "run": self.workflow_answer(&id, answers)? }))
            }
            C::ListRuns { workflow_id } => {
                let runs: Vec<Value> = self
                    .ws
                    .workflow_runs
                    .iter()
                    .rev()
                    .filter(|r| workflow_id.as_deref().is_none_or(|w| r.workflow_id == w))
                    .take(50)
                    .map(|r| self.run_brief(r))
                    .collect();
                Ok(json!({ "runs": runs }))
            }
            C::GetRun { id } => {
                let r = self.open_run(&id)?;
                Ok(json!({ "run": self.run_view(&r) }))
            }
            C::RunDueWorkflows => Ok(self.workflow_run_due()),
            C::WorkflowEvent { event, payload } => {
                let runs: Vec<Value> = self
                    .workflow_event(&event, payload)
                    .iter()
                    .map(|r| self.run_brief(r))
                    .collect();
                Ok(json!({ "event": event, "runs": runs }))
            }
            other => Err(SmbError::Validation(format!(
                "{other:?} is not a workflow command"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{dispatch, Command};

    fn day(s: &str) -> Option<NaiveDate> {
        parse_day(s)
    }

    fn run_of(v: &Value) -> Result<WorkflowRun, String> {
        serde_json::from_value(v["data"]["run"].clone()).map_err(|e| format!("no run in {v}: {e}"))
    }

    fn start(e: &mut SmbEngine, id: &str, dry_run: bool) -> Result<WorkflowRun, String> {
        run_of(&dispatch(
            e,
            Command::RunWorkflow {
                id: id.into(),
                dry_run,
            },
        ))
    }

    #[test]
    fn every_template_validates_and_writes_only_after_approval() -> Result<(), String> {
        for (key, _, w) in templates() {
            assert_eq!(validate(&w), Ok(()), "template {key}");
        }
        assert_eq!(templates().len(), TEMPLATE_KEYS.len());
        let mut bad = template("sop_to_tasks").ok_or("no template")?;
        bad.steps.retain(|s| !matches!(s, Step::Approval { .. }));
        assert!(validate(&bad).is_err_and(|e| e.contains("approval")));
        Ok(())
    }

    #[test]
    fn validation_catches_unknown_lists_tools_and_arguments() -> Result<(), String> {
        let mut w = template("standup_digest").ok_or("no template")?;
        w.steps.insert(
            0,
            Step::Compose {
                template: "x".into(),
                into: "x".into(),
                for_each: Some("nope".into()),
                separator: "\n".into(),
            },
        );
        assert!(validate(&w).is_err_and(|e| e.contains("nope")));
        let mut w = template("standup_digest").ok_or("no template")?;
        w.steps.push(tool(
            "smb_add_task",
            json!({ "colour": "red", "title": "x" }),
        ));
        assert!(validate(&w).is_err_and(|e| e.contains("colour")));
        let mut w = template("standup_digest").ok_or("no template")?;
        w.steps
            .push(tool("smb_run_workflow", json!({ "id": "wf_sop" })));
        assert!(validate(&w).is_err());
        let mut w = template("standup_digest").ok_or("no template")?;
        w.steps.push(query(Source::DraftInvoices, "today"));
        assert!(validate(&w).is_err_and(|e| e.contains("today")));
        Ok(())
    }

    #[test]
    fn templates_render_values_and_keep_types() -> Result<(), String> {
        let ctx = json!({ "a": { "count": 3, "items": [{ "x": "one" }] }, "today": "2026-12-01" });
        assert_eq!(
            render("{{a.count}} on {{ today }}", &ctx, None),
            Ok("3 on 2026-12-01".into())
        );
        assert_eq!(render("{{a.items.0.x}}", &ctx, None), Ok("one".into()));
        assert!(render("{{missing}}", &ctx, None).is_err());
        assert!(render("{{a.count", &ctx, None).is_err());
        let item = json!({ "id": "inv_1", "n": 5 });
        let v = render_value(
            &json!({ "id": "{{item.id}}", "q": "{{item.n}}", "t": "#{{item.n}}" }),
            &ctx,
            Some(&item),
        );
        assert_eq!(v, Ok(json!({ "id": "inv_1", "q": 5, "t": "#5" })));
        Ok(())
    }

    #[test]
    fn wiki_bodies_split_into_steps() -> Result<(), String> {
        assert_eq!(
            wiki_lines("1. Add client in Clients. 2. Log SOW. 3. Schedule kick-off."),
            vec!["Add client in Clients.", "Log SOW.", "Schedule kick-off."]
        );
        assert_eq!(
            wiki_lines("- one\n\n* two\nthree 4 items"),
            vec!["one", "two", "three 4 items"]
        );
        Ok(())
    }

    #[test]
    fn payment_reminders_ask_the_ai_wait_for_approval_then_raise_the_level() -> Result<(), String> {
        let mut e = SmbEngine::new_with_demo();
        e.set_today(day("2026-12-20"));
        e.set_role(Role::Finance);
        let run = start(&mut e, "wf_reminders", false)?;
        assert_eq!(run.status, RunStatus::AwaitingAi);
        assert_eq!(run.prompts.len(), 1);
        assert!(run.prompts[0].contains("inv_2026_002") && run.prompts[0].contains("friendly"));
        assert!(run.prompts[0].contains("15 days overdue"));

        let wrong = dispatch(
            &mut e,
            Command::AnswerRun {
                id: run.id.clone(),
                answers: vec![],
            },
        );
        assert_eq!(wrong["ok"], false);
        let r = run_of(&dispatch(
            &mut e,
            Command::AnswerRun {
                id: run.id.clone(),
                answers: vec!["Dear Brandon, a friendly reminder.".into()],
            },
        ))?;
        assert_eq!(r.status, RunStatus::AwaitingApproval);
        assert!(r.context["drafts"].as_str().is_some_and(
            |d| d.contains("friendly reminder") && d.contains("beta@getartcraft.example")
        ));
        let inv = |e: &SmbEngine| {
            e.ws.invoices
                .iter()
                .find(|i| i.id == "inv_2026_002")
                .cloned()
        };
        assert_eq!(
            inv(&e).map(|i| i.reminder_count),
            Some(0),
            "nothing written before approval"
        );

        let ops_try = {
            let mut o = e.clone();
            o.set_role(Role::Ops);
            dispatch(&mut o, Command::ApproveRun { id: run.id.clone() })
        };
        assert_eq!(ops_try["ok"], false, "Ops cannot approve a Finance run");

        let done = run_of(&dispatch(
            &mut e,
            Command::ApproveRun { id: run.id.clone() },
        ))?;
        assert_eq!(done.status, RunStatus::Completed);
        let i = inv(&e).ok_or("no invoice")?;
        assert_eq!(
            (i.reminder_count, i.last_reminder.as_str()),
            (1, "2026-12-20")
        );

        let again = start(&mut e, "wf_reminders", false)?;
        assert_eq!(again.status, RunStatus::Stopped, "rested for 7 days");
        e.set_today(day("2026-12-28"));
        let second = start(&mut e, "wf_reminders", false)?;
        assert!(second
            .prompts
            .first()
            .is_some_and(|p| p.contains("firm") && p.contains("reminder 2")));
        Ok(())
    }

    #[test]
    fn roles_cannot_run_workflows_above_them() -> Result<(), String> {
        let mut e = SmbEngine::new_with_demo();
        e.set_role(Role::Ops);
        let r = dispatch(
            &mut e,
            Command::RunWorkflow {
                id: "wf_reminders".into(),
                dry_run: false,
            },
        );
        assert_eq!(r["ok"], false);
        e.set_role(Role::Viewer);
        let r = dispatch(
            &mut e,
            Command::RunWorkflow {
                id: "wf_sop".into(),
                dry_run: true,
            },
        );
        assert_eq!(r["ok"], false);
        let mut w = template("weekly_briefing").ok_or("no template")?;
        w.id = String::new();
        e.set_role(Role::Finance);
        let r = dispatch(&mut e, Command::SaveWorkflow { workflow: w });
        assert_eq!(r["ok"], false, "Finance cannot save a CEO workflow");
        Ok(())
    }

    #[test]
    fn dry_runs_write_nothing_and_rejected_runs_stop() -> Result<(), String> {
        let mut e = SmbEngine::new_with_demo();
        let tasks = e.ws.tasks.len();
        let dry = start(&mut e, "wf_sop", true)?;
        assert_eq!(dry.status, RunStatus::Completed);
        assert_eq!(e.ws.tasks.len(), tasks);
        assert!(
            dry.log
                .iter()
                .filter(|l| l.text.starts_with("Would call smb_request_task"))
                .count()
                == 3
        );

        let r = start(&mut e, "wf_sop", false)?;
        assert_eq!(r.status, RunStatus::AwaitingApproval);
        assert!(r.waiting.contains("3 task(s)"));
        let rej = run_of(&dispatch(&mut e, Command::RejectRun { id: r.id.clone() }))?;
        assert_eq!(rej.status, RunStatus::Rejected);
        assert_eq!(e.ws.tasks.len(), tasks);
        assert_eq!(
            dispatch(&mut e, Command::ApproveRun { id: r.id })["ok"],
            false
        );

        let r = start(&mut e, "wf_sop", false)?;
        let ok = run_of(&dispatch(&mut e, Command::ApproveRun { id: r.id }))?;
        assert_eq!(ok.status, RunStatus::Completed);
        assert_eq!(e.ws.tasks.len(), tasks + 3);
        assert!(e
            .ws
            .tasks
            .iter()
            .any(|t| t.title == "Log signed SOW in Contracts."
                && t.project == "New Client Intake Checklist"));
        Ok(())
    }

    #[test]
    fn schedules_and_conditions_make_workflows_due() -> Result<(), String> {
        let mut e = SmbEngine::new_with_demo();
        e.set_today(day("2026-11-24"));
        let due: Vec<String> = e.due_workflows().into_iter().map(|(id, _)| id).collect();
        assert!(
            due.contains(&"wf_standup".to_string()) && due.contains(&"wf_reminders".to_string())
        );
        assert!(
            !due.contains(&"wf_sop".to_string()),
            "manual workflows are never due"
        );

        let res = dispatch(&mut e, Command::RunDueWorkflows);
        assert_eq!(res["ok"], true);
        let due: Vec<String> = e.due_workflows().into_iter().map(|(id, _)| id).collect();
        assert!(
            !due.contains(&"wf_standup".to_string()),
            "an open run blocks a new one"
        );

        dispatch(
            &mut e,
            Command::AddWorkflowFromTemplate {
                template: "low_stock_reorder".into(),
            },
        );
        assert!(!e
            .due_workflows()
            .iter()
            .any(|(id, _)| id == "wf_low_stock_reorder"));
        dispatch(
            &mut e,
            Command::AdjustStock {
                id: "prd_kit".into(),
                delta_qty: -9,
            },
        );
        assert!(e
            .due_workflows()
            .iter()
            .any(|(id, why)| id == "wf_low_stock_reorder" && why == "condition"));
        Ok(())
    }

    #[test]
    fn events_start_listening_workflows() -> Result<(), String> {
        let mut e = SmbEngine::new_with_demo();
        let mut w = template("sop_to_tasks").ok_or("no template")?;
        w.trigger = Trigger::Event {
            event: "order.paid".into(),
        };
        w.steps.insert(
            1,
            Step::Compose {
                template: "{{event.order}}".into(),
                into: "order".into(),
                for_each: None,
                separator: String::new(),
            },
        );
        let saved = dispatch(&mut e, Command::SaveWorkflow { workflow: w });
        assert_eq!(saved["ok"], true, "{saved}");
        let res = dispatch(
            &mut e,
            Command::WorkflowEvent {
                event: "order.paid".into(),
                payload: json!({ "order": "ord_7" }),
            },
        );
        assert_eq!(res["data"]["runs"].as_array().map(Vec::len), Some(1));
        let run = e.ws.workflow_runs.last().cloned().ok_or("no run")?;
        assert_eq!(run.context["order"], "ord_7");
        assert_eq!(run.started_by, "event:order.paid");
        Ok(())
    }

    #[test]
    fn workflows_runs_and_reminders_survive_a_save_and_load() -> Result<(), String> {
        let path = std::env::temp_dir().join(format!("smbcraft_wf_{}.db", Uuid::new_v4().simple()));
        let mut e = SmbEngine::new_with_demo();
        let r = start(&mut e, "wf_sop", false)?;
        e.set_role(Role::Finance);
        dispatch(
            &mut e,
            Command::RecordReminder {
                id: "inv_2026_002".into(),
            },
        );
        assert_eq!(
            dispatch(
                &mut e,
                Command::RecordReminder {
                    id: "inv_2026_003".into()
                }
            )["ok"],
            false,
            "drafts get no reminders"
        );
        e.save_db(&path).map_err(|err| err.to_string())?;
        let back = SmbEngine::open_or_seed(&path).map_err(|err| err.to_string())?;
        let _ = std::fs::remove_file(&path);
        assert_eq!(back.ws.workflows, e.ws.workflows);
        assert_eq!(
            back.ws
                .workflow_runs
                .iter()
                .find(|x| x.id == r.id)
                .map(|x| x.status),
            Some(RunStatus::AwaitingApproval)
        );
        assert_eq!(
            back.ws
                .invoices
                .iter()
                .find(|i| i.id == "inv_2026_002")
                .map(|i| i.reminder_count),
            Some(1)
        );
        Ok(())
    }
}
