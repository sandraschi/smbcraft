//! Tasks when SMBCraft is linked to the embedded TaskCraft.
//!
//! TaskCraft is then the task system: SMBCraft adds, requests and toggles
//! tasks as TaskCraft issues through TaskCraft's own tracker on
//! `taskcraft.db` (its validation, history and blocker rules included), and
//! reads them back in SMBCraft's task shape so the summary, cockpit,
//! insights, exports, assistant and dashboard see TaskCraft's real work.
//!
//! - New issues go to TaskCraft's first project, as bus requests do; with no
//!   project yet, SMBCraft creates [`PROJECT_KEY`]. SMBCraft's project or
//!   area becomes a label next to `smbcraft`; tasks read back carry the
//!   TaskCraft project key as their project.
//! - Priorities map low, medium to themselves and high, urgent to High.
//!   An issue is done when TaskCraft says done; canceled issues are left out.
//! - Changes in TaskCraft are not undoable from SMBCraft.
//!
//! Unlinked (headless demo, tests) SMBCraft keeps using its own tasks.

use crate::model::{SmbWorkspace, TaskItem, TaskPriority};
use crate::{fleet, SmbEngine, SmbError};
use chrono::NaiveDate;
use serde_json::{json, Value};
use taskcraft_store::{Issue, NewIssue, Priority, Status, Tracker};

/// Project SMBCraft creates when TaskCraft has none.
pub const PROJECT_KEY: &str = "SMB";
/// History actor for changes SMBCraft makes in TaskCraft.
pub const ACTOR: &str = "smbcraft";

fn task_err(e: impl std::fmt::Display) -> SmbError {
    let text = e.to_string();
    if text.contains("not found") {
        SmbError::NotFound(text)
    } else {
        SmbError::Validation(format!("TaskCraft: {text}"))
    }
}

fn priority_of(taskcraft: &str) -> TaskPriority {
    match taskcraft {
        "low" => TaskPriority::Low,
        "high" | "urgent" => TaskPriority::High,
        _ => TaskPriority::Medium,
    }
}

fn to_taskcraft(p: TaskPriority) -> Priority {
    match p {
        TaskPriority::Low => Priority::Low,
        TaskPriority::Medium => Priority::Medium,
        TaskPriority::High => Priority::High,
    }
}

fn item_of(i: &Issue) -> TaskItem {
    TaskItem {
        id: i.key.clone(),
        title: i.title.clone(),
        project: i.project.clone(),
        priority: priority_of(i.priority.as_str()),
        done: i.status == Status::Done,
    }
}

/// What SMBCraft asks TaskCraft to file.
pub(crate) struct TaskRequest {
    pub title: String,
    pub description: Option<String>,
    pub project: Option<String>,
    pub priority: Option<TaskPriority>,
    pub due_date: Option<String>,
    pub assignee: Option<String>,
}

impl SmbEngine {
    /// TaskCraft's tracker on the linked `taskcraft.db` (created when it is
    /// not there yet, as TaskCraft does); `None` when SMBCraft is not linked.
    fn tracker(&self) -> Option<Result<Tracker, SmbError>> {
        let links = self.links.as_ref()?;
        let path = fleet::craft_db_path(links.db_dir.as_deref(), "taskcraft", "taskcraft.db");
        Some((|| {
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir).map_err(|e| SmbError::Io(e.to_string()))?;
            }
            Tracker::open(&path).map_err(task_err)
        })())
    }

    /// The tasks everything reads: SMBCraft's own, or TaskCraft's issues in
    /// SMBCraft's shape when linked (canceled left out).
    /// Empty when TaskCraft cannot be read; [`Self::unreadable_crafts`] says so.
    pub fn tasks_view(&self) -> Vec<TaskItem> {
        self.read_tasks().unwrap_or_default()
    }

    pub(crate) fn read_tasks(&self) -> Result<Vec<TaskItem>, SmbError> {
        let Some(links) = self.links.as_ref() else {
            return Ok(self.ws.tasks.clone());
        };
        Ok(fleet::live_issues(links.db_dir.as_deref())?
            .unwrap_or_default()
            .into_iter()
            .map(|r| TaskItem {
                done: r.status == "done",
                priority: priority_of(&r.priority),
                id: r.key,
                title: r.title,
                project: r.project_key,
            })
            .collect())
    }

    /// File a task in TaskCraft. `None` when SMBCraft is not linked.
    pub(crate) fn task_create(&self, req: TaskRequest) -> Option<Result<Value, SmbError>> {
        let mut tracker = match self.tracker()? {
            Ok(t) => t,
            Err(e) => return Some(Err(e)),
        };
        Some((|| {
            let due_date =
                match req.due_date.filter(|d| !d.trim().is_empty()) {
                    Some(d) => Some(NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d").map_err(
                        |_| SmbError::Validation(format!("Due date '{d}' is not YYYY-MM-DD")),
                    )?),
                    None => None,
                };
            let project = match tracker.projects().map_err(task_err)?.first() {
                Some(p) => p.key.clone(),
                None => {
                    tracker
                        .create_project(PROJECT_KEY, "SMBCraft", None)
                        .map_err(task_err)?
                        .key
                }
            };
            let mut labels = vec![ACTOR.to_string()];
            if let Some(area) = req
                .project
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty())
            {
                labels.push(area);
            }
            let issue = tracker
                .create_issue(
                    &NewIssue {
                        project,
                        title: req.title,
                        description: req.description.unwrap_or_default(),
                        status: Some(Status::Todo),
                        priority: Some(to_taskcraft(req.priority.unwrap_or_default())),
                        assignee: req.assignee.filter(|a| !a.trim().is_empty()),
                        due_date,
                        labels,
                        ..Default::default()
                    },
                    ACTOR,
                )
                .map_err(task_err)?;
            Ok(json!({ "task": item_of(&issue), "issue": issue.key, "in": "taskcraft" }))
        })())
    }

    pub(crate) fn task_ids(&self) -> std::collections::BTreeSet<String> {
        self.ws.tasks.iter().map(|t| t.id.clone()).collect()
    }

    /// File the open tasks added to SMBCraft's own list since `known` in
    /// TaskCraft, where linked readers look for them. The own copies stay, so
    /// an import that runs again does not add them twice. Reports
    /// `tasks_filed` and any `task_errors` in `out`; does nothing unlinked.
    pub(crate) fn file_new_tasks(
        &self,
        known: &std::collections::BTreeSet<String>,
        out: &mut Value,
    ) {
        if self.links.is_none() {
            return;
        }
        let (mut filed, mut errors) = (0usize, Vec::new());
        for t in &self.ws.tasks {
            if t.done || known.contains(&t.id) {
                continue;
            }
            match self.task_create(TaskRequest {
                title: t.title.clone(),
                description: None,
                project: Some(t.project.clone()),
                priority: Some(t.priority),
                due_date: None,
                assignee: None,
            }) {
                Some(Err(e)) => errors.push(format!("{}: {e}", t.title)),
                _ => filed += 1,
            }
        }
        out["tasks_filed"] = json!(filed);
        if !errors.is_empty() {
            out["task_errors"] = json!(errors);
        }
    }

    /// Done to Todo, anything else to Done (TaskCraft's blocker rule
    /// applies). `None` when SMBCraft is not linked.
    pub(crate) fn task_toggle(&self, key: &str) -> Option<Result<Value, SmbError>> {
        let mut tracker = match self.tracker()? {
            Ok(t) => t,
            Err(e) => return Some(Err(e)),
        };
        Some((|| {
            let cur = tracker
                .issue(key)
                .map_err(|_| SmbError::NotFound(format!("task:{key}")))?;
            let to = if cur.status == Status::Done {
                Status::Todo
            } else {
                Status::Done
            };
            let issue = tracker
                .move_issue(key, to, false, ACTOR)
                .map_err(task_err)?;
            Ok(json!({ "task": item_of(&issue), "issue": issue.key, "in": "taskcraft" }))
        })())
    }

    /// The workspace as every reader should see it when linked:
    /// [`Self::invoices_view`], [`Self::tasks_view`], [`Self::products_view`]
    /// and [`Self::expenses_view`] in place of SMBCraft's own.
    pub(crate) fn linked_workspace(&self) -> SmbWorkspace {
        let mut ws = self.ws.clone();
        ws.invoices = self.invoices_view();
        ws.tasks = self.tasks_view();
        ws.products = self.products_view();
        ws.expenses = self.expenses_view();
        ws.contracts = self.contracts_view();
        ws
    }
}
