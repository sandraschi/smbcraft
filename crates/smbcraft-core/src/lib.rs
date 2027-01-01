#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::todo)]
#![deny(clippy::unimplemented)]

pub mod activity;
pub mod assistant;
pub mod attention;
pub mod auth;
pub mod backup_state;
pub mod billing;
pub mod booking;
pub mod contracting;
pub mod db;
pub mod error;
pub mod fleet;
pub mod founding;
pub mod insights;
pub mod linked;
pub mod model;
pub mod onboarding;
pub mod registry;
pub mod role_view;
pub mod shopbus;
pub mod stocking;
pub mod tasking;
pub mod timesheet;
pub mod tools;
pub mod workflows;

#[cfg(test)]
mod books_tests;
#[cfg(test)]
mod dogfood_tests;
#[cfg(test)]
mod first_run_tests;
#[cfg(test)]
mod linked_tests;
#[cfg(test)]
mod persist_tests;
#[cfg(test)]
mod role_tests;

use crate::auth::{Permission, Role};

use crate::error::SmbError;
use crate::model::{
    default_onboarding_steps, seed_demo_workspace, Account, Asset, Client, Contract,
    ContractStatus, ExecutiveSnapshot, Expense, Invoice, InvoiceStatus, LedgerSummary, ProductItem,
    ShareholderGrant, SmbWorkspace, TaskItem, TaskPriority, TeamMember, WikiPage,
};
use chrono::Local;

/// Payment term used when an invoice is created without a due date.
pub const DEFAULT_PAYMENT_DAYS: i64 = 30;

/// Today in the local time zone as YYYY-MM-DD.
pub fn today_iso() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

/// The local date `days` from today as YYYY-MM-DD.
pub fn days_from_today(days: i64) -> String {
    (Local::now().date_naive() + chrono::Duration::days(days))
        .format("%Y-%m-%d")
        .to_string()
}
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Command {
    Status,
    Summary,
    ListClients,
    AddClient {
        id: Option<String>,
        name: String,
        company: Option<String>,
        email: Option<String>,
        notes: Option<String>,
    },
    DeleteClient {
        id: String,
    },
    /// A client's postal address and VAT id, as invoices print them.
    SetClientAddress {
        id: String,
        street: String,
        postcode: String,
        city: String,
        /// Two-letter country code.
        country: String,
        uid: Option<String>,
    },
    /// Your company as invoices print it, and what is still missing.
    CompanyDetails,
    /// Change the named fields of your company (kept in BillCraft).
    SetCompanyDetails {
        #[serde(flatten)]
        details: billing::CompanyDetails,
    },
    ListInvoices,
    AddInvoice {
        id: Option<String>,
        client_id: String,
        title: String,
        amount_cents: i64,
        due_date: Option<String>,
        /// 20, 13, 10, reverse_charge, intra_eu or export; the company's
        /// default when left out.
        tax: Option<String>,
        /// `amount_cents` is the net amount; default is the total paid.
        net: Option<bool>,
    },
    SendInvoice {
        id: String,
    },
    MarkInvoicePaid {
        id: String,
    },
    ListExpenses,
    AddExpense {
        id: Option<String>,
        vendor: String,
        category: String,
        amount_cents: i64,
        date: Option<String>,
        deductible: Option<bool>,
        notes: Option<String>,
        /// 20, 13, 10, 0, reverse_charge or intra_eu; chosen from the
        /// category and the vendor's country when left out.
        tax: Option<String>,
        /// Two-letter country code of the vendor; Austria when left out.
        vendor_country: Option<String>,
    },
    DeleteExpense {
        id: String,
    },
    ListContracts,
    AddContract {
        id: Option<String>,
        client_id: String,
        title: String,
        value_cents: i64,
        renewal_date: Option<String>,
    },
    CompleteContract {
        id: String,
    },
    ListTasks,
    AddTask {
        id: Option<String>,
        title: String,
        project: Option<String>,
        priority: Option<TaskPriority>,
    },
    ToggleTask {
        id: String,
    },
    ListAccounts,
    AddAccount {
        id: Option<String>,
        name: String,
        institution: Option<String>,
        balance_cents: i64,
    },
    AdjustAccountBalance {
        id: String,
        delta_cents: i64,
    },
    ListAssets,
    AddAsset {
        id: Option<String>,
        name: String,
        category: Option<String>,
        serial: Option<String>,
        value_cents: i64,
        assigned_to: Option<String>,
    },
    DeleteAsset {
        id: String,
    },
    AssignAsset {
        id: String,
        assigned_to: String,
    },
    ListMembers,
    AddMember {
        id: Option<String>,
        name: String,
        role: Option<String>,
        hourly_rate_cents: i64,
    },
    OnboardEmployee {
        name: String,
        role_title: String,
        department: Option<String>,
        email: Option<String>,
        hourly_rate_cents: i64,
        rbac_role: Role,
        assign_asset_id: Option<String>,
    },
    UpdateMember {
        id: String,
        role: Option<String>,
        department: Option<String>,
        email: Option<String>,
        hourly_rate_cents: Option<i64>,
        #[serde(default)]
        cost_rate_cents: Option<i64>,
        rbac_role: Option<Role>,
        notes: Option<String>,
    },
    ToggleOnboardingStep {
        member_id: String,
        step_index: usize,
    },
    ToggleMemberActive {
        id: String,
    },
    ListWikiPages,
    AddWikiPage {
        id: Option<String>,
        title: String,
        category: Option<String>,
        body: String,
    },
    DeleteWikiPage {
        id: String,
    },
    ListProducts,
    AddProduct {
        id: Option<String>,
        sku: String,
        name: String,
        unit_price_cents: i64,
        stock_qty: i64,
    },
    AdjustStock {
        id: String,
        delta_qty: i64,
    },
    ExecutiveCockpit,
    SaveSnapshot {
        note: Option<String>,
    },
    ListSnapshots,
    SearchAll {
        query: String,
    },
    ExportCsv {
        entity: String,
    },
    /// Dashboard aggregations (monthly cash flow, aging, rollups).
    Insights {
        months: Option<u32>,
    },
    /// Role-filtered plain-text business context for an AI assistant.
    AssistantContext,
    /// What needs a person today, most pressing first, limited to the role.
    Attention,
    /// Where the backups are, when they were made and tested, what is wrong.
    BackupStatus,
    /// Record a payment reminder for a Sent invoice (raises its level).
    RecordReminder {
        id: String,
    },
    ListWorkflows,
    GetWorkflow {
        id: String,
    },
    /// Create (empty or unknown id) or replace a workflow.
    SaveWorkflow {
        workflow: workflows::Workflow,
    },
    DeleteWorkflow {
        id: String,
    },
    SetWorkflowEnabled {
        id: String,
        enabled: bool,
    },
    WorkflowTemplates,
    AddWorkflowFromTemplate {
        template: String,
    },
    RunWorkflow {
        id: String,
        #[serde(default)]
        dry_run: bool,
    },
    ApproveRun {
        id: String,
    },
    RejectRun {
        id: String,
    },
    /// Hand in the model's answers for a run waiting on an AI step.
    AnswerRun {
        id: String,
        answers: Vec<String>,
    },
    ListRuns {
        #[serde(default)]
        workflow_id: Option<String>,
    },
    GetRun {
        id: String,
    },
    RunDueWorkflows,
    /// Start the workflows that listen for an event from another craft.
    WorkflowEvent {
        event: String,
        #[serde(default)]
        payload: Value,
    },
    /// Log time for a team member (minutes), optionally on a contract or client.
    LogTime {
        id: Option<String>,
        member_id: String,
        #[serde(default)]
        date: Option<String>,
        minutes: i64,
        #[serde(default)]
        contract_id: Option<String>,
        #[serde(default)]
        client_id: Option<String>,
        #[serde(default)]
        project: Option<String>,
        #[serde(default)]
        note: Option<String>,
        #[serde(default)]
        billable: Option<bool>,
    },
    DeleteTimeEntry {
        id: String,
    },
    ListTimeEntries {
        #[serde(default)]
        member_id: Option<String>,
        #[serde(default)]
        from: Option<String>,
        #[serde(default)]
        to: Option<String>,
        #[serde(default)]
        unbilled_only: bool,
    },
    /// Hours per member, contract budgets and unbilled time per client.
    TimeSummary {
        #[serde(default)]
        from: Option<String>,
        #[serde(default)]
        to: Option<String>,
    },
    /// Turn a client's unbilled billable time into one Draft invoice.
    BillTime {
        client_id: String,
        #[serde(default)]
        until: Option<String>,
    },
    /// Waiting, applied and rejected bus events of the embedded crafts.
    BusStatus {
        #[serde(default)]
        root: Option<String>,
    },
    /// Record what the embedded crafts applied or rejected on the bus and
    /// start the workflows listening for applied kinds. Inboxes stay as they are.
    WatchBus {
        #[serde(default)]
        root: Option<String>,
        #[serde(default)]
        dry_run: bool,
    },
    /// Ask for a task: sent to TaskCraft as `task.requested` when SMBCraft is
    /// linked to the embedded crafts, otherwise added to SMBCraft's own tasks.
    RequestTask {
        title: String,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        project: Option<String>,
        #[serde(default)]
        priority: Option<TaskPriority>,
        #[serde(default)]
        due_date: Option<String>,
        #[serde(default)]
        assignee: Option<String>,
    },
    /// Read-only live KPIs and online status across all 15 embedded omnibus crafts.
    FleetStatus {
        #[serde(default)]
        db_dir: Option<String>,
    },
    /// Read-only cross-DB search across embedded omnibus craft SQLite databases.
    FleetSearch {
        query: String,
        #[serde(default)]
        limit: Option<usize>,
        #[serde(default)]
        db_dir: Option<String>,
    },
    /// Return founding legal-form guides and step checklists for AT, UK, or US.
    FoundingGuide {
        #[serde(default)]
        country: Option<String>,
        #[serde(default)]
        mode: Option<String>,
    },
    /// Set workspace jurisdiction (AT/UK/US) and default currency (EUR/GBP/USD).
    SetJurisdiction {
        country: String,
        #[serde(default)]
        currency: Option<String>,
    },
    /// Bootstrap SMBCraft for a newly started company (tasks, wiki playbook, account, jurisdiction).
    BootstrapCompany {
        company_name: String,
        country: String,
        mode: String,
        form_id: String,
        #[serde(default)]
        currency: Option<String>,
        #[serde(default)]
        reset_demo: bool,
    },
    /// Import what SetupCraft sent over the bus: `company.founding` from its
    /// founding desk (jurisdiction, legal form, checklist, cap table, grant
    /// applications) and `company.onboarded` from its wizard.
    ImportSetupcraft {
        #[serde(default)]
        root: Option<String>,
    },
    /// List co-founder / shareholder cap table grants and vested shares today.
    ListShareholders,
    /// Add a founder / shareholder equity grant with vesting schedule.
    AddShareholder {
        id: Option<String>,
        name: String,
        role: Option<String>,
        shares: u64,
        #[serde(default)]
        vesting_months: Option<u32>,
        #[serde(default)]
        cliff_months: Option<u32>,
        #[serde(default)]
        start_date: Option<String>,
        #[serde(default)]
        paid_in_cents: Option<i64>,
        #[serde(default)]
        eighty_three_b_filed: Option<bool>,
    },
    /// Remove a shareholder grant from the cap table by id.
    RemoveShareholder {
        id: String,
    },
    /// Toggle IRS 83(b) filing status on a shareholder grant.
    ToggleShareholder83b {
        id: String,
    },
    ResetDemoSeed,
    Undo,
    Redo,
}

/// Where the embedded crafts keep their data. Set when SMBCraft runs on a
/// real database next to them (the app, the MCP server); without links
/// (headless demo, tests) SMBCraft works on its own built-in records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftLinks {
    /// Folder of `billcraft.db`, `stockcraft.db`, `taskcraft.db`; `None`
    /// means each craft's own default folder.
    pub db_dir: Option<PathBuf>,
    /// craft-biz bus folder.
    pub bus_root: PathBuf,
}

impl CraftLinks {
    /// Links as the app resolves the embedded crafts for SMBCraft's database.
    pub fn for_smb_db(smb_db: &Path) -> Self {
        Self {
            db_dir: fleet::craft_db_dir_for(smb_db),
            bus_root: shopbus::default_root(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SmbEngine {
    pub ws: SmbWorkspace,
    active_role: Role,
    undo_stack: Vec<UndoStep>,
    redo_stack: Vec<UndoStep>,
    /// What the command being carried out needs; its undo step needs the
    /// same. `None` outside [`SmbEngine::execute`].
    running: Option<Permission>,
    today_override: Option<chrono::NaiveDate>,
    links: Option<CraftLinks>,
    /// The database this engine works on and the save it last loaded or
    /// wrote there (see `db::db_revision`).
    home: Option<(PathBuf, i64)>,
}

/// The records on the other side of a change, and the permission it takes to
/// go there: whoever could not have made the change cannot take it back.
#[derive(Debug, Clone)]
struct UndoStep {
    ws: SmbWorkspace,
    needs: Vec<Permission>,
    /// The change started the company over.
    clears: bool,
}

impl Default for SmbEngine {
    fn default() -> Self {
        Self::new_with_demo()
    }
}

impl SmbEngine {
    pub fn new_with_demo() -> Self {
        Self {
            ws: seed_demo_workspace(),
            active_role: Role::Ceo,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            running: None,
            today_override: None,
            links: None,
            home: None,
        }
    }

    pub fn role(&self) -> Role {
        self.active_role
    }

    /// The local date, unless a fixed date was set (tests, replays).
    pub fn today(&self) -> chrono::NaiveDate {
        self.today_override
            .unwrap_or_else(|| Local::now().date_naive())
    }

    pub fn set_today(&mut self, day: Option<chrono::NaiveDate>) {
        self.today_override = day;
    }

    pub fn set_role(&mut self, role: Role) {
        self.active_role = role;
    }

    /// Link SMBCraft to the embedded crafts' databases and bus (`None`:
    /// work on SMBCraft's own records).
    pub fn set_craft_links(&mut self, links: Option<CraftLinks>) {
        self.links = links;
    }

    pub fn craft_links(&self) -> Option<&CraftLinks> {
        self.links.as_ref()
    }

    /// The bus folder: the one given, else the linked one, else the default.
    pub fn bus_root(&self, root: Option<String>) -> PathBuf {
        root.filter(|r| !r.trim().is_empty())
            .map(PathBuf::from)
            .or_else(|| self.links.as_ref().map(|l| l.bus_root.clone()))
            .unwrap_or_else(shopbus::default_root)
    }

    /// A company with no records and no name yet.
    pub fn new_empty() -> Self {
        let mut engine = Self::new_with_demo();
        engine.ws = model::empty_workspace();
        engine
    }

    /// Open the user's database. A new one starts as an empty company: the
    /// demo is loaded only when the user asks for it.
    pub fn open(db_path: &Path) -> Result<Self, SmbError> {
        Self::open_or(db_path, Self::new_empty)
    }

    /// Open a database, filling a new one with the demo company.
    pub fn open_or_seed(db_path: &Path) -> Result<Self, SmbError> {
        Self::open_or(db_path, Self::new_with_demo)
    }

    fn open_or(db_path: &Path, fresh: fn() -> Self) -> Result<Self, SmbError> {
        // The counter is read before the data: if another program saves in
        // between, this engine holds the older counter and its next save is
        // refused, which is the safe side.
        let revision = db::db_revision(db_path)?;
        if let Some(ws) = db::load_from_db(db_path)? {
            Ok(Self {
                ws,
                active_role: Role::Ceo,
                undo_stack: Vec::new(),
                redo_stack: Vec::new(),
                running: None,
                today_override: None,
                links: None,
                home: Some((db_path.to_path_buf(), revision)),
            })
        } else {
            let mut engine = fresh();
            let saved = db::save_to_db_checked(&engine.ws, db_path, Some(revision))?;
            engine.home = Some((db_path.to_path_buf(), saved));
            Ok(engine)
        }
    }

    /// Save to `db_path`. On the database this engine loaded, the save is
    /// refused with [`SmbError::Stale`] if another program wrote there since.
    /// Any other file must be new or never saved to: an engine that did not
    /// load a database cannot replace its contents.
    pub fn save_db(&mut self, db_path: &Path) -> Result<(), SmbError> {
        self.save_with(db_path, None)
    }

    /// [`Self::save_db`], and record who made the change.
    pub fn save_db_as(
        &mut self,
        db_path: &Path,
        entry: &activity::NewEntry,
    ) -> Result<(), SmbError> {
        self.save_with(db_path, Some(entry))
    }

    fn save_with(
        &mut self,
        db_path: &Path,
        entry: Option<&activity::NewEntry>,
    ) -> Result<(), SmbError> {
        let write = |ws: &SmbWorkspace, expected: i64| match entry {
            Some(entry) => db::save_as(ws, db_path, Some(expected), entry),
            None => db::save_to_db_checked(ws, db_path, Some(expected)),
        };
        match &mut self.home {
            Some((home, revision)) if home.as_path() == db_path => {
                *revision = write(&self.ws, *revision)?;
            }
            Some(_) => {
                write(&self.ws, 0)?;
            }
            None => {
                let saved = write(&self.ws, 0)?;
                self.home = Some((db_path.to_path_buf(), saved));
            }
        }
        Ok(())
    }

    /// Replace the workspace with what `db_path` holds now. Undo history is
    /// dropped: it belongs to the data that was replaced.
    pub fn reload_db(&mut self, db_path: &Path) -> Result<(), SmbError> {
        let revision = db::db_revision(db_path)?;
        let ws = db::load_from_db(db_path)?
            .ok_or_else(|| SmbError::NotFound(format!("no workspace in {}", db_path.display())))?;
        self.ws = ws;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.home = Some((db_path.to_path_buf(), revision));
        Ok(())
    }

    /// Load the database again if another program saved to it since this
    /// engine loaded or saved. Returns whether it reloaded.
    pub fn refresh_if_changed(&mut self, db_path: &Path) -> Result<bool, SmbError> {
        let known = match &self.home {
            Some((home, revision)) if home.as_path() == db_path => Some(*revision),
            _ => None,
        };
        if known == Some(db::db_revision(db_path)?) {
            return Ok(false);
        }
        self.reload_db(db_path)?;
        Ok(true)
    }

    fn snapshot_for_undo(&mut self) {
        if self.undo_stack.len() >= 64 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(UndoStep {
            ws: self.ws.clone(),
            needs: vec![self.running.unwrap_or(Permission::AdminReset)],
            clears: false,
        });
        self.redo_stack.clear();
    }

    /// As [`Self::snapshot_for_undo`], for a change that starts the company
    /// over and clears the runs: doing it again clears them again.
    fn snapshot_before_clearing(&mut self) {
        self.snapshot_for_undo();
        if let Some(step) = self.undo_stack.last_mut() {
            step.clears = true;
        }
    }

    /// Going back or forward from here also needs `perms`. For what the
    /// command's own permission does not say. A step restores the records as
    /// they were, so every later change goes back with it.
    fn history_also_needs(&mut self, perms: &[Permission]) {
        for step in [self.undo_stack.last_mut(), self.redo_stack.last_mut()]
            .into_iter()
            .flatten()
        {
            for p in perms {
                if !step.needs.contains(p) {
                    step.needs.push(*p);
                }
            }
        }
    }

    /// Nothing before this point can be taken back: another program already
    /// acts on what the records say now.
    fn forget_history(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    fn may_take(&self, step: Option<&UndoStep>) -> bool {
        step.is_some_and(|s| s.needs.iter().all(|p| self.active_role.has(*p)))
    }

    /// There is a change to take back, and the active role may do it.
    pub fn can_undo(&self) -> bool {
        self.may_take(self.undo_stack.last())
    }

    /// There is a change to make again, and the active role may do it.
    pub fn can_redo(&self) -> bool {
        self.may_take(self.redo_stack.last())
    }

    /// Swap the records with the last step of one stack and put them on the
    /// other. Returns whether there was a step.
    fn step_history(&mut self, undo: bool) -> Result<bool, SmbError> {
        let (from, to) = if undo {
            (&mut self.undo_stack, &mut self.redo_stack)
        } else {
            (&mut self.redo_stack, &mut self.undo_stack)
        };
        let Some(step) = from.last() else {
            return Ok(false);
        };
        for p in &step.needs {
            require(self.active_role, *p)?;
        }
        if let Some(mut step) = from.pop() {
            let over = match (step.clears, undo) {
                (false, _) => workflows::StartOver::No,
                (true, true) => workflows::StartOver::Undone,
                (true, false) => workflows::StartOver::Again,
            };
            workflows::keep_runs(&mut step.ws.workflow_runs, &self.ws.workflow_runs, over);
            // The bus history stays too: an event taken out of it would start
            // its workflows again.
            let back = &mut step.ws.shop_imports;
            for record in &self.ws.shop_imports {
                if !back.iter().any(|r| r.id == record.id) {
                    back.push(record.clone());
                }
            }
            let ws = std::mem::replace(&mut self.ws, step.ws);
            to.push(UndoStep {
                ws,
                needs: step.needs,
                clears: step.clears,
            });
        }
        Ok(true)
    }

    pub fn compute_summary(&self) -> LedgerSummary {
        let invoices = self.invoices_view();
        let paid_revenue_cents: i64 = invoices
            .iter()
            .filter(|i| i.status == InvoiceStatus::Paid)
            .map(|i| i.amount_cents)
            .sum();
        // A draft is not a claim on anyone yet: only sent invoices are owed.
        let outstanding_cents: i64 = invoices
            .iter()
            .filter(|i| i.status == InvoiceStatus::Sent)
            .map(|i| i.amount_cents)
            .sum();
        let expenses = self.expenses_view();
        let total_expenses_cents: i64 = expenses.iter().map(|e| e.amount_cents).sum();
        let monthly_burn_cents = insights::monthly_burn(&expenses, self.today());
        let deductible_expenses_cents: i64 = expenses
            .iter()
            .filter(|e| e.deductible)
            .map(|e| e.amount_cents)
            .sum();
        let active_contract_value_cents: i64 = self
            .contracts_view()
            .iter()
            .filter(|c| c.status == ContractStatus::Active)
            .map(|c| c.value_cents)
            .sum();
        let open_task_count = self.tasks_view().iter().filter(|t| !t.done).count();
        let total_cash_cents: i64 = self.ws.accounts.iter().map(|a| a.balance_cents).sum();
        let total_asset_value_cents: i64 = self.ws.assets.iter().map(|a| a.value_cents).sum();
        let active_member_count = self.ws.members.iter().filter(|m| m.active).count();

        LedgerSummary {
            paid_revenue_cents,
            outstanding_cents,
            total_expenses_cents,
            monthly_burn_cents,
            deductible_expenses_cents,
            net_cashflow_cents: paid_revenue_cents - total_expenses_cents,
            active_contract_value_cents,
            total_cash_cents,
            total_asset_value_cents,
            client_count: self.ws.clients.len(),
            invoice_count: invoices.len(),
            expense_count: expenses.len(),
            contract_count: self.contracts_view().len(),
            open_task_count,
            active_member_count,
            wiki_page_count: self.ws.wiki_pages.len(),
            product_count: self.products_view().len(),
            unreadable: self.unreadable_crafts(),
        }
    }

    pub fn compute_cockpit(&self) -> Value {
        self.cockpit_from(&self.compute_summary())
    }

    /// [`Self::compute_cockpit`] for a summary that is already at hand.
    pub fn cockpit_from(&self, s: &LedgerSummary) -> Value {
        let money = |cents: i64| model::format_money(cents, self.ws.currency);
        let runway_label = if s.lacks(&["BuchCraft"]) {
            "unknown (expenses cannot be read)".to_string()
        } else if s.monthly_burn_cents <= 0 {
            "Infinite (zero burn)".to_string()
        } else {
            let months = (s.total_cash_cents as f64) / (s.monthly_burn_cents as f64);
            format!("{months:.1} months")
        };

        let mut risks: Vec<String> = s.unreadable.iter().map(|u| u.reason.clone()).collect();
        for inv in &self.invoices_view() {
            if inv.status == InvoiceStatus::Sent {
                risks.push(format!(
                    "Unpaid invoice {} ({}): {}",
                    inv.id,
                    inv.status.label(),
                    money(inv.amount_cents)
                ));
            }
        }
        for t in &self.tasks_view() {
            if !t.done && t.priority == TaskPriority::High {
                risks.push(format!("High-priority open task {}: {}", t.id, t.title));
            }
        }
        for p in &self.products_view() {
            if p.stock_qty <= 5 {
                risks.push(format!(
                    "Low stock SKU {} ({}): {} left",
                    p.sku, p.name, p.stock_qty
                ));
            }
        }

        let gaps = if s.unreadable.is_empty() {
            String::new()
        } else {
            let names: Vec<&str> = s.unreadable.iter().map(|u| u.craft.as_str()).collect();
            format!(
                "\nINCOMPLETE: these cannot be read and are missing below: {}",
                names.join(", ")
            )
        };
        let briefing = format!(
            "CEO Briefing - {}{gaps}\nTreasury Cash: {} | Monthly Burn: {} | Runway: {}\nPaid Revenue: {} | Outstanding: {} | Net Cashflow: {}\nActive Contracts: {} | Asset Base: {} | Active Team: {}\nOpen Risks: {}",
            self.ws.title,
            money(s.total_cash_cents),
            money(s.monthly_burn_cents),
            runway_label,
            money(s.paid_revenue_cents),
            money(s.outstanding_cents),
            money(s.net_cashflow_cents),
            money(s.active_contract_value_cents),
            money(s.total_asset_value_cents),
            s.active_member_count,
            risks.len(),
        );

        json!({
            "runway_label": runway_label,
            "cash_cents": s.total_cash_cents,
            "burn_cents": s.monthly_burn_cents,
            "net_cashflow_cents": s.net_cashflow_cents,
            "open_risks": risks.len(),
            "risks": risks,
            "briefing": briefing,
            "snapshot_count": self.ws.snapshots.len(),
        })
    }

    fn required_permission(cmd: &Command) -> Option<Permission> {
        match cmd {
            Command::Status
            | Command::SearchAll { .. }
            | Command::Undo
            | Command::Redo
            | Command::AssistantContext
            | Command::Attention
            | Command::BusStatus { .. }
            | Command::FleetStatus { .. }
            | Command::FleetSearch { .. }
            | Command::FoundingGuide { .. } => None,
            Command::WatchBus { .. } => Some(Permission::EditWorkflows),
            Command::ListShareholders => Some(Permission::ViewTeam),
            // These replace or define the company itself.
            Command::SetJurisdiction { .. }
            | Command::BootstrapCompany { .. }
            | Command::ImportSetupcraft { .. }
            | Command::AddShareholder { .. }
            | Command::RemoveShareholder { .. }
            | Command::ToggleShareholder83b { .. } => Some(Permission::AdminReset),
            Command::Insights { .. } => Some(Permission::ViewDashboard),
            Command::Summary => Some(Permission::ViewDashboard),
            Command::ExecutiveCockpit => Some(Permission::ViewCockpit),
            Command::SaveSnapshot { .. } | Command::ListSnapshots => {
                Some(Permission::ManageSnapshots)
            }
            Command::ListClients => Some(Permission::ViewClients),
            Command::AddClient { .. }
            | Command::DeleteClient { .. }
            | Command::SetClientAddress { .. } => Some(Permission::EditClients),
            Command::SetCompanyDetails { .. } => Some(Permission::AdminReset),
            Command::ListInvoices | Command::CompanyDetails => Some(Permission::ViewInvoices),
            Command::AddInvoice { .. }
            | Command::SendInvoice { .. }
            | Command::MarkInvoicePaid { .. } => Some(Permission::EditInvoices),
            Command::ListExpenses => Some(Permission::ViewExpenses),
            Command::AddExpense { .. } | Command::DeleteExpense { .. } => {
                Some(Permission::EditExpenses)
            }
            Command::ListContracts => Some(Permission::ViewContracts),
            Command::AddContract { .. } | Command::CompleteContract { .. } => {
                Some(Permission::EditContracts)
            }
            Command::ListTasks => Some(Permission::ViewTasks),
            Command::AddTask { .. } | Command::ToggleTask { .. } | Command::RequestTask { .. } => {
                Some(Permission::EditTasks)
            }
            Command::ListAccounts => Some(Permission::ViewAccounts),
            Command::AddAccount { .. } | Command::AdjustAccountBalance { .. } => {
                Some(Permission::EditAccounts)
            }
            Command::ListAssets => Some(Permission::ViewAssets),
            Command::AddAsset { .. }
            | Command::DeleteAsset { .. }
            | Command::AssignAsset { .. } => Some(Permission::EditAssets),
            Command::ListMembers => Some(Permission::ViewTeam),
            Command::AddMember { .. }
            | Command::OnboardEmployee { .. }
            | Command::UpdateMember { .. }
            | Command::ToggleOnboardingStep { .. }
            | Command::ToggleMemberActive { .. } => Some(Permission::EditTeam),
            Command::ListWikiPages => Some(Permission::ViewWiki),
            Command::AddWikiPage { .. } | Command::DeleteWikiPage { .. } => {
                Some(Permission::EditWiki)
            }
            Command::ListProducts => Some(Permission::ViewCatalog),
            Command::AddProduct { .. } | Command::AdjustStock { .. } => {
                Some(Permission::EditCatalog)
            }
            Command::ExportCsv { entity } => match entity.trim().to_ascii_lowercase().as_str() {
                "clients" => Some(Permission::ViewClients),
                "invoices" => Some(Permission::ViewInvoices),
                "expenses" => Some(Permission::ViewExpenses),
                "contracts" => Some(Permission::ViewContracts),
                "tasks" => Some(Permission::ViewTasks),
                "accounts" => Some(Permission::ViewAccounts),
                "assets" => Some(Permission::ViewAssets),
                "members" => Some(Permission::ViewTeam),
                "wiki" => Some(Permission::ViewWiki),
                "products" => Some(Permission::ViewCatalog),
                "time" => Some(Permission::ViewTime),
                _ => None,
            },
            Command::RecordReminder { .. } => Some(Permission::EditInvoices),
            Command::LogTime { .. } | Command::DeleteTimeEntry { .. } => Some(Permission::EditTime),
            Command::ListTimeEntries { .. } | Command::TimeSummary { .. } => {
                Some(Permission::ViewTime)
            }
            Command::BillTime { .. } => Some(Permission::EditInvoices),
            Command::ListWorkflows
            | Command::GetWorkflow { .. }
            | Command::WorkflowTemplates
            | Command::ListRuns { .. }
            | Command::GetRun { .. } => Some(Permission::ViewWorkflows),
            Command::SaveWorkflow { .. }
            | Command::DeleteWorkflow { .. }
            | Command::SetWorkflowEnabled { .. }
            | Command::AddWorkflowFromTemplate { .. }
            | Command::RunWorkflow { .. }
            | Command::ApproveRun { .. }
            | Command::RejectRun { .. }
            | Command::AnswerRun { .. }
            | Command::RunDueWorkflows
            | Command::WorkflowEvent { .. } => Some(Permission::EditWorkflows),
            Command::ResetDemoSeed | Command::BackupStatus => Some(Permission::AdminReset),
        }
    }

    pub fn execute(&mut self, cmd: Command) -> Result<Value, SmbError> {
        let needs = Self::required_permission(&cmd);
        if let Some(perm) = needs {
            require(self.active_role, perm)?;
        }
        self.check_linked_data(&cmd)?;
        // A workflow carries out further commands inside this one, each with
        // its own permission.
        let outer = std::mem::replace(&mut self.running, needs);
        let result = self.carry_out(cmd);
        self.running = outer;
        result
    }

    fn carry_out(&mut self, cmd: Command) -> Result<Value, SmbError> {
        match cmd {
            Command::Status => Ok(json!({
                "app": "smbcraft",
                "version": env!("CARGO_PKG_VERSION"),
                "role": self.active_role.label(),
                "title": self.ws.title,
                "clients": if self.active_role.has(Permission::ViewClients) { self.ws.clients.len() } else { 0 },
                "invoices": if self.active_role.has(Permission::ViewInvoices) { self.invoices_view().len() } else { 0 },
                "expenses": if self.active_role.has(Permission::ViewExpenses) { self.expenses_view().len() } else { 0 },
                "contracts": if self.active_role.has(Permission::ViewContracts) { self.contracts_view().len() } else { 0 },
                "tasks": if self.active_role.has(Permission::ViewTasks) { self.tasks_view().len() } else { 0 },
            })),
            Command::Summary => Ok(json!(self.compute_summary())),
            Command::ListClients => Ok(json!({ "clients": self.ws.clients })),
            Command::AddClient {
                id,
                name,
                company,
                email,
                notes,
            } => {
                let name = name.trim().to_string();
                if name.is_empty() {
                    return Err(SmbError::Validation("Client name cannot be empty".into()));
                }
                let cid = new_id("cli", id, |i| self.ws.clients.iter().any(|x| x.id == i))?;
                self.snapshot_for_undo();
                let client = Client {
                    id: cid,
                    name,
                    company: company.unwrap_or_default().trim().to_string(),
                    email: email.unwrap_or_default().trim().to_string(),
                    notes: notes.unwrap_or_default(),
                    address: model::ClientAddress::default(),
                };
                let val = json!({ "client": client });
                self.ws.clients.push(client);
                Ok(val)
            }
            Command::DeleteClient { id } => {
                if !self.ws.clients.iter().any(|c| c.id == id) {
                    return Err(SmbError::NotFound(format!("client:{id}")));
                }
                if self.invoices_view().iter().any(|i| i.client_id == id)
                    || self.contracts_view().iter().any(|c| c.client_id == id)
                {
                    return Err(SmbError::Validation(format!(
                        "Client '{id}' is referenced by existing invoices or contracts"
                    )));
                }
                self.snapshot_for_undo();
                self.ws.clients.retain(|c| c.id != id);
                Ok(json!({ "deleted": id }))
            }
            Command::SetClientAddress {
                id,
                street,
                postcode,
                city,
                country,
                uid,
            } => {
                let address = model::ClientAddress {
                    street: street.trim().to_string(),
                    postcode: postcode.trim().to_string(),
                    city: city.trim().to_string(),
                    country: country.trim().to_ascii_uppercase(),
                    uid: uid
                        .unwrap_or_default()
                        .replace(' ', "")
                        .to_ascii_uppercase(),
                };
                if !address.is_complete() {
                    return Err(SmbError::Validation(
                        "A client address needs street, postcode, city and country".into(),
                    ));
                }
                if address.country.len() != 2
                    || !address.country.chars().all(|c| c.is_ascii_alphabetic())
                {
                    return Err(SmbError::Validation(format!(
                        "Country '{}' is not a two-letter code such as AT",
                        address.country
                    )));
                }
                if !self.ws.clients.iter().any(|c| c.id == id) {
                    return Err(SmbError::NotFound(format!("client:{id}")));
                }
                self.snapshot_for_undo();
                let Some(client) = self.ws.clients.iter_mut().find(|c| c.id == id) else {
                    return Err(SmbError::NotFound(format!("client:{id}")));
                };
                let old = std::mem::replace(&mut client.address, address);
                let client = client.clone();
                let drafts = self.refresh_draft_addresses(&id, &old)?;
                Ok(json!({ "client": client, "drafts_updated": drafts }))
            }
            Command::CompanyDetails => self.company_details(),
            // Kept in BillCraft (not undoable here).
            Command::SetCompanyDetails { details } => self.set_company_details(&details),
            Command::ListInvoices => Ok(json!({ "invoices": self.invoices_view() })),
            Command::AddInvoice {
                id,
                client_id,
                title,
                amount_cents,
                due_date,
                tax,
                net,
            } => {
                let tax = billing::InvoiceTax::parse(tax.as_deref())?;
                let net = net.unwrap_or(false);
                let title = title.trim().to_string();
                if title.is_empty() {
                    return Err(SmbError::Validation("Invoice title cannot be empty".into()));
                }
                if amount_cents <= 0 {
                    return Err(SmbError::Validation(
                        "Invoice amount_cents must be positive".into(),
                    ));
                }
                if !self.ws.clients.iter().any(|c| c.id == client_id) {
                    return Err(SmbError::NotFound(format!("client:{client_id}")));
                }
                // Linked: BillCraft is the invoice system (not undoable here).
                if let Some(res) = self.bill_add_invoice(
                    id.clone(),
                    &client_id,
                    &title,
                    (amount_cents, tax, net),
                    due_date.clone(),
                ) {
                    return res;
                }
                // SMBCraft's own invoices hold one amount and no tax.
                if tax.is_some() || net {
                    return Err(SmbError::Validation(
                        "tax and net need invoices kept in BillCraft, which this company does not use (SMBCraft uses BillCraft for Austrian companies). Leave them out: the amount is then stored as entered.".into(),
                    ));
                }
                let iid = new_id("inv", id, |i| self.ws.invoices.iter().any(|x| x.id == i))?;
                self.snapshot_for_undo();
                let inv = Invoice {
                    id: iid,
                    client_id,
                    title,
                    amount_cents,
                    currency: self.ws.currency.code().into(),
                    status: InvoiceStatus::Draft,
                    due_date: due_date.unwrap_or_else(|| days_from_today(DEFAULT_PAYMENT_DAYS)),
                    reminder_count: 0,
                    last_reminder: String::new(),
                };
                let val = json!({ "invoice": inv });
                self.ws.invoices.push(inv);
                Ok(val)
            }
            Command::SendInvoice { id } => {
                if let Some(res) = self.bill_transition(&id, false) {
                    return res;
                }
                if !self.ws.invoices.iter().any(|i| i.id == id) {
                    return Err(SmbError::NotFound(format!("invoice:{id}")));
                }
                self.snapshot_for_undo();
                if let Some(inv) = self.ws.invoices.iter_mut().find(|i| i.id == id) {
                    if inv.status == InvoiceStatus::Draft {
                        inv.status = InvoiceStatus::Sent;
                    }
                    Ok(json!({ "invoice": inv.clone() }))
                } else {
                    Err(SmbError::NotFound(format!("invoice:{id}")))
                }
            }
            Command::MarkInvoicePaid { id } => {
                if let Some(res) = self.bill_transition(&id, true) {
                    return res;
                }
                if !self.ws.invoices.iter().any(|i| i.id == id) {
                    return Err(SmbError::NotFound(format!("invoice:{id}")));
                }
                self.snapshot_for_undo();
                if let Some(inv) = self.ws.invoices.iter_mut().find(|i| i.id == id) {
                    inv.status = InvoiceStatus::Paid;
                    Ok(json!({ "invoice": inv.clone() }))
                } else {
                    Err(SmbError::NotFound(format!("invoice:{id}")))
                }
            }
            Command::ListExpenses => Ok(json!({ "expenses": self.expenses_view() })),
            Command::AddExpense {
                id,
                vendor,
                category,
                amount_cents,
                date,
                deductible,
                notes,
                tax,
                vendor_country,
            } => {
                let tax = booking::ExpenseTax::parse(tax.as_deref())?;
                let vendor_country = vendor_country.filter(|c| !c.trim().is_empty());
                let vendor = vendor.trim().to_string();
                if vendor.is_empty() {
                    return Err(SmbError::Validation(
                        "Expense vendor cannot be empty".into(),
                    ));
                }
                if amount_cents <= 0 {
                    return Err(SmbError::Validation(
                        "Expense amount_cents must be positive".into(),
                    ));
                }
                // Linked: a BuchCraft draft booking (not undoable here).
                if let Some(res) = self.book_expense(
                    &vendor,
                    &category,
                    amount_cents,
                    date.clone(),
                    notes.clone(),
                    (deductible.unwrap_or(true), tax, vendor_country.as_deref()),
                ) {
                    return res;
                }
                // SMBCraft's own expenses hold one amount and no tax.
                if tax.is_some() || vendor_country.is_some() {
                    return Err(SmbError::Validation(
                        "tax and vendor_country need expenses booked in BuchCraft, which this company does not use (SMBCraft uses BuchCraft for Austrian companies). Leave them out: the amount is then stored as entered.".into(),
                    ));
                }
                let eid = new_id("exp", id, |i| self.ws.expenses.iter().any(|x| x.id == i))?;
                self.snapshot_for_undo();
                let exp = Expense {
                    id: eid,
                    vendor,
                    category: if category.trim().is_empty() {
                        "General".into()
                    } else {
                        category.trim().to_string()
                    },
                    amount_cents,
                    currency: self.ws.currency.code().into(),
                    date: date.unwrap_or_else(today_iso),
                    deductible: deductible.unwrap_or(true),
                    notes: notes.unwrap_or_default(),
                };
                let val = json!({ "expense": exp });
                self.ws.expenses.push(exp);
                Ok(val)
            }
            Command::DeleteExpense { id } => {
                if let Some(res) = self.unbook_expense(&id) {
                    return res;
                }
                if !self.ws.expenses.iter().any(|e| e.id == id) {
                    return Err(SmbError::NotFound(format!("expense:{id}")));
                }
                self.snapshot_for_undo();
                self.ws.expenses.retain(|e| e.id != id);
                Ok(json!({ "deleted": id }))
            }
            Command::ListContracts => Ok(json!({ "contracts": self.contracts_view() })),
            Command::AddContract {
                id,
                client_id,
                title,
                value_cents,
                renewal_date,
            } => {
                let title = title.trim().to_string();
                if title.is_empty() {
                    return Err(SmbError::Validation(
                        "Contract title cannot be empty".into(),
                    ));
                }
                if value_cents <= 0 {
                    return Err(SmbError::Validation(
                        "Contract value_cents must be positive".into(),
                    ));
                }
                if !self.ws.clients.iter().any(|c| c.id == client_id) {
                    return Err(SmbError::NotFound(format!("client:{client_id}")));
                }
                if let Some(res) = self.ctc_add_contract(
                    id.as_deref(),
                    &client_id,
                    &title,
                    value_cents,
                    renewal_date.as_deref(),
                ) {
                    return res;
                }
                let cid = new_id("ctr", id, |i| self.ws.contracts.iter().any(|x| x.id == i))?;
                self.snapshot_for_undo();
                let ctr = Contract {
                    id: cid,
                    client_id,
                    title,
                    value_cents,
                    currency: self.ws.currency.code().into(),
                    status: ContractStatus::Active,
                    renewal_date: renewal_date.unwrap_or_else(|| days_from_today(365)),
                };
                let val = json!({ "contract": ctr });
                self.ws.contracts.push(ctr);
                Ok(val)
            }
            Command::CompleteContract { id } => {
                if let Some(res) = self.ctc_complete_contract(&id) {
                    return res;
                }
                if !self.ws.contracts.iter().any(|c| c.id == id) {
                    return Err(SmbError::NotFound(format!("contract:{id}")));
                }
                self.snapshot_for_undo();
                if let Some(ctr) = self.ws.contracts.iter_mut().find(|c| c.id == id) {
                    ctr.status = ContractStatus::Completed;
                    Ok(json!({ "contract": ctr.clone() }))
                } else {
                    Err(SmbError::NotFound(format!("contract:{id}")))
                }
            }
            Command::ListTasks => Ok(json!({ "tasks": self.tasks_view() })),
            Command::AddTask {
                id,
                title,
                project,
                priority,
            } => {
                let title = title.trim().to_string();
                if title.is_empty() {
                    return Err(SmbError::Validation("Task title cannot be empty".into()));
                }
                // Linked: TaskCraft is the task system (not undoable here).
                if let Some(res) = self.task_create(tasking::TaskRequest {
                    title: title.clone(),
                    description: None,
                    project: project.clone(),
                    priority,
                    due_date: None,
                    assignee: None,
                }) {
                    return res;
                }
                let tid = new_id("tsk", id, |i| self.ws.tasks.iter().any(|x| x.id == i))?;
                self.snapshot_for_undo();
                let task = TaskItem {
                    id: tid,
                    title,
                    project: project.unwrap_or_else(|| "General".into()),
                    priority: priority.unwrap_or(TaskPriority::Medium),
                    done: false,
                };
                let val = json!({ "task": task });
                self.ws.tasks.push(task);
                Ok(val)
            }
            Command::ToggleTask { id } => {
                // Linked: TaskCraft is the task system (not undoable here).
                if let Some(res) = self.task_toggle(&id) {
                    return res;
                }
                if !self.ws.tasks.iter().any(|t| t.id == id) {
                    return Err(SmbError::NotFound(format!("task:{id}")));
                }
                self.snapshot_for_undo();
                if let Some(task) = self.ws.tasks.iter_mut().find(|t| t.id == id) {
                    task.done = !task.done;
                    Ok(json!({ "task": task.clone() }))
                } else {
                    Err(SmbError::NotFound(format!("task:{id}")))
                }
            }
            Command::ListAccounts => Ok(json!({ "accounts": self.ws.accounts })),
            Command::AddAccount {
                id,
                name,
                institution,
                balance_cents,
            } => {
                let name = name.trim().to_string();
                if name.is_empty() {
                    return Err(SmbError::Validation("Account name cannot be empty".into()));
                }
                let aid = new_id("acc", id, |i| self.ws.accounts.iter().any(|x| x.id == i))?;
                self.snapshot_for_undo();
                let acc = Account {
                    id: aid,
                    name,
                    institution: institution.unwrap_or_else(|| "Bank".into()),
                    currency: self.ws.currency.code().into(),
                    balance_cents,
                };
                let val = json!({ "account": acc });
                self.ws.accounts.push(acc);
                Ok(val)
            }
            Command::AdjustAccountBalance { id, delta_cents } => {
                if !self.ws.accounts.iter().any(|a| a.id == id) {
                    return Err(SmbError::NotFound(format!("account:{id}")));
                }
                self.snapshot_for_undo();
                if let Some(acc) = self.ws.accounts.iter_mut().find(|a| a.id == id) {
                    acc.balance_cents += delta_cents;
                    Ok(json!({ "account": acc.clone() }))
                } else {
                    Err(SmbError::NotFound(format!("account:{id}")))
                }
            }
            Command::ListAssets => Ok(json!({ "assets": self.ws.assets })),
            Command::AddAsset {
                id,
                name,
                category,
                serial,
                value_cents,
                assigned_to,
            } => {
                let name = name.trim().to_string();
                if name.is_empty() {
                    return Err(SmbError::Validation("Asset name cannot be empty".into()));
                }
                if value_cents < 0 {
                    return Err(SmbError::Validation(
                        "Asset value cannot be negative".into(),
                    ));
                }
                let aid = new_id("ast", id, |i| self.ws.assets.iter().any(|x| x.id == i))?;
                self.snapshot_for_undo();
                let asset = Asset {
                    id: aid,
                    name,
                    category: category.unwrap_or_else(|| "Equipment".into()),
                    serial: serial.unwrap_or_default(),
                    value_cents,
                    assigned_to: assigned_to.unwrap_or_else(|| "Unassigned".into()),
                };
                let val = json!({ "asset": asset });
                self.ws.assets.push(asset);
                Ok(val)
            }
            Command::DeleteAsset { id } => {
                if !self.ws.assets.iter().any(|a| a.id == id) {
                    return Err(SmbError::NotFound(format!("asset:{id}")));
                }
                self.snapshot_for_undo();
                self.ws.assets.retain(|a| a.id != id);
                Ok(json!({ "deleted": id }))
            }
            Command::AssignAsset { id, assigned_to } => {
                if !self.ws.assets.iter().any(|a| a.id == id) {
                    return Err(SmbError::NotFound(format!("asset:{id}")));
                }
                self.snapshot_for_undo();
                if let Some(a) = self.ws.assets.iter_mut().find(|a| a.id == id) {
                    a.assigned_to = assigned_to.trim().to_string();
                    Ok(json!({ "asset": a.clone() }))
                } else {
                    Err(SmbError::NotFound(format!("asset:{id}")))
                }
            }
            Command::ListMembers => Ok(json!({ "members": self.ws.members })),
            Command::AddMember {
                id,
                name,
                role,
                hourly_rate_cents,
            } => {
                let name = name.trim().to_string();
                if name.is_empty() {
                    return Err(SmbError::Validation("Member name cannot be empty".into()));
                }
                if hourly_rate_cents < 0 {
                    return Err(SmbError::Validation(
                        "Hourly rate cannot be negative".into(),
                    ));
                }
                let mid = new_id("mem", id, |i| self.ws.members.iter().any(|x| x.id == i))?;
                self.snapshot_for_undo();
                let member = TeamMember {
                    id: mid,
                    name,
                    role: role.unwrap_or_else(|| "Contributor".into()),
                    hourly_rate_cents,
                    cost_rate_cents: 0,
                    active: true,
                    email: String::new(),
                    department: "General".into(),
                    start_date: Local::now().format("%Y-%m-%d").to_string(),
                    rbac_role: Role::Ops,
                    onboarding_steps: default_onboarding_steps(false),
                    notes: String::new(),
                };
                let val = json!({ "member": member });
                self.ws.members.push(member);
                Ok(val)
            }
            Command::OnboardEmployee {
                name,
                role_title,
                department,
                email,
                hourly_rate_cents,
                rbac_role,
                assign_asset_id,
            } => {
                let name = name.trim().to_string();
                if name.is_empty() {
                    return Err(SmbError::Validation("Employee name cannot be empty".into()));
                }
                if hourly_rate_cents < 0 {
                    return Err(SmbError::Validation(
                        "Hourly rate cannot be negative".into(),
                    ));
                }
                if let Some(asset_id) = &assign_asset_id {
                    require(self.active_role, Permission::EditAssets)?;
                    if !self.ws.assets.iter().any(|a| &a.id == asset_id) {
                        return Err(SmbError::NotFound(format!("asset:{asset_id}")));
                    }
                }
                let known_tasks = self.task_ids();
                self.snapshot_for_undo();
                let mid = format!("mem_{}", &Uuid::new_v4().simple().to_string()[..8]);
                let mut steps = default_onboarding_steps(false);
                if let Some(asset_id) = &assign_asset_id {
                    self.history_also_needs(&[Permission::EditAssets]);
                    if let Some(asset) = self.ws.assets.iter_mut().find(|a| &a.id == asset_id) {
                        asset.assigned_to = name.clone();
                        if let Some(hw_step) = steps.get_mut(1) {
                            hw_step.done = true;
                        }
                    }
                }
                if let Some(role_step) = steps.get_mut(2) {
                    role_step.done = true;
                }

                let member = TeamMember {
                    id: mid,
                    name: name.clone(),
                    role: if role_title.trim().is_empty() {
                        "Specialist".into()
                    } else {
                        role_title.trim().to_string()
                    },
                    hourly_rate_cents,
                    cost_rate_cents: 0,
                    active: true,
                    email: email.unwrap_or_default().trim().to_string(),
                    department: department
                        .unwrap_or_else(|| "Operations".into())
                        .trim()
                        .to_string(),
                    start_date: Local::now().format("%Y-%m-%d").to_string(),
                    rbac_role,
                    onboarding_steps: steps,
                    notes: format!("Onboarded with SMBCraft role {}.", rbac_role.label()),
                };

                self.ws.tasks.push(TaskItem {
                    id: format!("tsk_{}", &Uuid::new_v4().simple().to_string()[..8]),
                    title: format!("Onboarding SOP briefing for {name}"),
                    project: "Onboarding".into(),
                    priority: TaskPriority::High,
                    done: false,
                });
                self.ws.tasks.push(TaskItem {
                    id: format!("tsk_{}", &Uuid::new_v4().simple().to_string()[..8]),
                    title: format!("Week-1 check-in with {name}"),
                    project: "Onboarding".into(),
                    priority: TaskPriority::Medium,
                    done: false,
                });

                let mut val = json!({ "member": member });
                self.file_new_tasks(&known_tasks, &mut val);
                self.ws.members.push(member);
                Ok(val)
            }
            Command::UpdateMember {
                id,
                role,
                department,
                email,
                hourly_rate_cents,
                cost_rate_cents,
                rbac_role,
                notes,
            } => {
                if !self.ws.members.iter().any(|m| m.id == id) {
                    return Err(SmbError::NotFound(format!("member:{id}")));
                }
                self.snapshot_for_undo();
                if let Some(m) = self.ws.members.iter_mut().find(|m| m.id == id) {
                    if let Some(r) = role {
                        m.role = r.trim().to_string();
                    }
                    if let Some(d) = department {
                        m.department = d.trim().to_string();
                    }
                    if let Some(e) = email {
                        m.email = e.trim().to_string();
                    }
                    if let Some(cost) = cost_rate_cents {
                        if cost >= 0 {
                            m.cost_rate_cents = cost;
                        }
                    }
                    if let Some(rate) = hourly_rate_cents {
                        if rate >= 0 {
                            m.hourly_rate_cents = rate;
                        }
                    }
                    if let Some(rr) = rbac_role {
                        m.rbac_role = rr;
                    }
                    if let Some(n) = notes {
                        m.notes = n;
                    }
                    Ok(json!({ "member": m.clone() }))
                } else {
                    Err(SmbError::NotFound(format!("member:{id}")))
                }
            }
            Command::ToggleOnboardingStep {
                member_id,
                step_index,
            } => {
                let Some(member) = self.ws.members.iter().find(|m| m.id == member_id) else {
                    return Err(SmbError::NotFound(format!("member:{member_id}")));
                };
                if step_index >= member.onboarding_steps.len() {
                    return Err(SmbError::Validation("Invalid onboarding step index".into()));
                }
                self.snapshot_for_undo();
                if let Some(m) = self.ws.members.iter_mut().find(|m| m.id == member_id) {
                    let Some(step) = m.onboarding_steps.get_mut(step_index) else {
                        return Err(SmbError::Validation("Invalid onboarding step index".into()));
                    };
                    step.done = !step.done;
                    Ok(json!({ "member": m.clone() }))
                } else {
                    Err(SmbError::NotFound(format!("member:{member_id}")))
                }
            }
            Command::ToggleMemberActive { id } => {
                if !self.ws.members.iter().any(|m| m.id == id) {
                    return Err(SmbError::NotFound(format!("member:{id}")));
                }
                self.snapshot_for_undo();
                if let Some(m) = self.ws.members.iter_mut().find(|m| m.id == id) {
                    m.active = !m.active;
                    Ok(json!({ "member": m.clone() }))
                } else {
                    Err(SmbError::NotFound(format!("member:{id}")))
                }
            }
            Command::ListWikiPages => Ok(json!({ "wiki_pages": self.ws.wiki_pages })),
            Command::AddWikiPage {
                id,
                title,
                category,
                body,
            } => {
                let title = title.trim().to_string();
                if title.is_empty() {
                    return Err(SmbError::Validation("Wiki title cannot be empty".into()));
                }
                let wid = new_id("wik", id, |i| self.ws.wiki_pages.iter().any(|x| x.id == i))?;
                self.snapshot_for_undo();
                let page = WikiPage {
                    id: wid,
                    title,
                    category: category.unwrap_or_else(|| "General".into()),
                    body,
                };
                let val = json!({ "wiki_page": page });
                self.ws.wiki_pages.push(page);
                Ok(val)
            }
            Command::DeleteWikiPage { id } => {
                if !self.ws.wiki_pages.iter().any(|w| w.id == id) {
                    return Err(SmbError::NotFound(format!("wiki:{id}")));
                }
                self.snapshot_for_undo();
                self.ws.wiki_pages.retain(|w| w.id != id);
                Ok(json!({ "deleted": id }))
            }
            Command::ListProducts => Ok(json!({ "products": self.products_view() })),
            Command::AddProduct {
                id,
                sku,
                name,
                unit_price_cents,
                stock_qty,
            } => {
                let name = name.trim().to_string();
                let sku = sku.trim().to_string();
                if name.is_empty() || sku.is_empty() {
                    return Err(SmbError::Validation(
                        "Product SKU and name cannot be empty".into(),
                    ));
                }
                if unit_price_cents < 0 || stock_qty < 0 {
                    return Err(SmbError::Validation(
                        "Product price and stock cannot be negative".into(),
                    ));
                }
                // Linked: StockCraft is the stock system (not undoable here).
                if let Some(res) = self.stock_add_product(&sku, &name, unit_price_cents, stock_qty)
                {
                    return res;
                }
                let pid = new_id("prd", id, |i| self.ws.products.iter().any(|x| x.id == i))?;
                self.snapshot_for_undo();
                let prod = ProductItem {
                    id: pid,
                    sku,
                    name,
                    unit_price_cents,
                    stock_qty,
                };
                let val = json!({ "product": prod });
                self.ws.products.push(prod);
                Ok(val)
            }
            Command::AdjustStock { id, delta_qty } => {
                if let Some(res) = self.stock_adjust(&id, delta_qty) {
                    return res;
                }
                if !self.ws.products.iter().any(|p| p.id == id) {
                    return Err(SmbError::NotFound(format!("product:{id}")));
                }
                self.snapshot_for_undo();
                if let Some(p) = self.ws.products.iter_mut().find(|p| p.id == id) {
                    p.stock_qty = (p.stock_qty + delta_qty).max(0);
                    Ok(json!({ "product": p.clone() }))
                } else {
                    Err(SmbError::NotFound(format!("product:{id}")))
                }
            }
            Command::ExecutiveCockpit => Ok(self.compute_cockpit()),
            Command::Insights { months } => {
                let s = self.compute_summary();
                Ok(insights::insights_json(
                    &self.workspace_view(),
                    months.unwrap_or(6) as usize,
                    self.today(),
                    s.total_cash_cents,
                    s.monthly_burn_cents,
                ))
            }
            Command::AssistantContext => Ok(json!({ "context": assistant::context(self) })),
            Command::Attention => Ok(json!({ "items": self.attention() })),
            Command::BackupStatus => self.backup_status(),
            Command::ListSnapshots => Ok(json!({ "snapshots": self.ws.snapshots })),
            Command::SaveSnapshot { note } => {
                let cockpit = self.compute_cockpit();
                let s = self.compute_summary();
                let mut briefing = cockpit["briefing"].as_str().unwrap_or_default().to_string();
                if let Some(n) = note {
                    let nt = n.trim();
                    if !nt.is_empty() {
                        briefing.push_str(&format!("\nCEO Note: {nt}"));
                    }
                }
                self.snapshot_for_undo();
                let snp = ExecutiveSnapshot {
                    id: format!("snp_{}", &Uuid::new_v4().simple().to_string()[..8]),
                    created_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
                    cash_cents: s.total_cash_cents,
                    burn_cents: s.monthly_burn_cents,
                    runway_label: cockpit["runway_label"]
                        .as_str()
                        .unwrap_or("n/a")
                        .to_string(),
                    open_risks: cockpit["open_risks"].as_u64().unwrap_or(0) as usize,
                    briefing,
                };
                let val = json!({ "snapshot": snp });
                self.ws.snapshots.push(snp);
                Ok(val)
            }
            Command::SearchAll { query } => {
                let q = query.trim().to_ascii_lowercase();
                if q.is_empty() {
                    return Err(SmbError::Validation("Search query cannot be empty".into()));
                }
                let ws = self.workspace_view();
                let clients: Vec<&Client> = if self.active_role.has(Permission::ViewClients) {
                    ws.clients
                        .iter()
                        .filter(|c| {
                            c.name.to_ascii_lowercase().contains(&q)
                                || c.company.to_ascii_lowercase().contains(&q)
                                || c.email.to_ascii_lowercase().contains(&q)
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let invoices: Vec<&Invoice> = if self.active_role.has(Permission::ViewInvoices) {
                    ws.invoices
                        .iter()
                        .filter(|i| {
                            i.title.to_ascii_lowercase().contains(&q)
                                || i.id.to_ascii_lowercase().contains(&q)
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let expenses: Vec<&Expense> = if self.active_role.has(Permission::ViewExpenses) {
                    ws.expenses
                        .iter()
                        .filter(|e| {
                            e.vendor.to_ascii_lowercase().contains(&q)
                                || e.category.to_ascii_lowercase().contains(&q)
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let contracts: Vec<&Contract> = if self.active_role.has(Permission::ViewContracts) {
                    ws.contracts
                        .iter()
                        .filter(|c| c.title.to_ascii_lowercase().contains(&q))
                        .collect()
                } else {
                    Vec::new()
                };
                let tasks: Vec<&TaskItem> = if self.active_role.has(Permission::ViewTasks) {
                    ws.tasks
                        .iter()
                        .filter(|t| {
                            t.title.to_ascii_lowercase().contains(&q)
                                || t.project.to_ascii_lowercase().contains(&q)
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                Ok(json!({
                    "query": query,
                    "clients": clients,
                    "invoices": invoices,
                    "expenses": expenses,
                    "contracts": contracts,
                    "tasks": tasks,
                }))
            }
            Command::ExportCsv { entity } => {
                let csv = export_csv(&role_view::for_role(self, self.active_role), &entity)?;
                Ok(json!({ "entity": entity, "csv": csv }))
            }
            Command::RecordReminder { id } => {
                let today = self.today().format("%Y-%m-%d").to_string();
                let linked_invoice = self
                    .book_links()
                    .map(|l| fleet::bill_invoice(l.db_dir.as_deref(), &id))
                    .transpose()?;
                if let Some(found) = linked_invoice {
                    let inv = found.ok_or_else(|| SmbError::NotFound(format!("invoice:{id}")))?;
                    if !matches!(inv.status.as_str(), "issued" | "overdue") {
                        return Err(SmbError::Validation(format!(
                            "BillCraft invoice {id} is {}; reminders are for issued or overdue invoices",
                            inv.status
                        )));
                    }
                    self.snapshot_for_undo();
                    let pos = match self
                        .ws
                        .bill_reminders
                        .iter()
                        .position(|r| r.invoice_id == id)
                    {
                        Some(p) => p,
                        None => {
                            self.ws.bill_reminders.push(crate::model::BillReminder {
                                invoice_id: id.clone(),
                                count: 0,
                                last: String::new(),
                            });
                            self.ws.bill_reminders.len() - 1
                        }
                    };
                    let r = &mut self.ws.bill_reminders[pos];
                    r.count += 1;
                    r.last = today;
                    return Ok(json!({ "invoice": inv, "reminder": r }));
                }
                let pos = self
                    .ws
                    .invoices
                    .iter()
                    .position(|i| i.id == id)
                    .ok_or_else(|| SmbError::NotFound(format!("invoice:{id}")))?;
                if self.ws.invoices[pos].status != InvoiceStatus::Sent {
                    return Err(SmbError::Validation(format!(
                        "Invoice {id} is {}; reminders are for Sent invoices",
                        self.ws.invoices[pos].status.label()
                    )));
                }
                self.snapshot_for_undo();
                let inv = &mut self.ws.invoices[pos];
                inv.reminder_count += 1;
                inv.last_reminder = today;
                Ok(json!({ "invoice": inv }))
            }
            cmd @ (Command::ListWorkflows
            | Command::GetWorkflow { .. }
            | Command::SaveWorkflow { .. }
            | Command::DeleteWorkflow { .. }
            | Command::SetWorkflowEnabled { .. }
            | Command::WorkflowTemplates
            | Command::AddWorkflowFromTemplate { .. }
            | Command::RunWorkflow { .. }
            | Command::ApproveRun { .. }
            | Command::RejectRun { .. }
            | Command::AnswerRun { .. }
            | Command::ListRuns { .. }
            | Command::GetRun { .. }
            | Command::RunDueWorkflows
            | Command::WorkflowEvent { .. }) => self.workflow_command(cmd),
            cmd @ (Command::LogTime { .. }
            | Command::DeleteTimeEntry { .. }
            | Command::ListTimeEntries { .. }
            | Command::TimeSummary { .. }
            | Command::BillTime { .. }) => self.time_command(cmd),
            Command::BusStatus { root } => {
                let root = self.bus_root(root);
                Ok(self.bus_status(&root))
            }
            // Not undoable: the watch history keeps already-seen events from
            // starting their workflows again.
            Command::WatchBus { root, dry_run } => {
                let root = self.bus_root(root);
                self.bus_watch(&root, dry_run)
            }
            Command::RequestTask {
                title,
                description,
                project,
                priority,
                due_date,
                assignee,
            } => {
                let title = title.trim().to_string();
                if title.is_empty() {
                    return Err(SmbError::Validation("Task title cannot be empty".into()));
                }
                // Linked: filed straight in TaskCraft (not undoable here).
                if let Some(res) = self.task_create(tasking::TaskRequest {
                    title: title.clone(),
                    description,
                    project: project.clone(),
                    priority,
                    due_date,
                    assignee,
                }) {
                    return res;
                }
                self.execute(Command::AddTask {
                    id: None,
                    title,
                    project,
                    priority,
                })
            }
            Command::FleetStatus { db_dir } => {
                let dir = db_dir.as_deref().map(Path::new);
                Ok(fleet::collect_status(dir, self.active_role).to_json(self.active_role))
            }
            Command::FleetSearch {
                query,
                limit,
                db_dir,
            } => {
                let dir = db_dir.as_deref().map(Path::new);
                let lim = limit.unwrap_or(20).clamp(1, 100);
                let hits = fleet::search_fleet(dir, &query, lim, self.active_role);
                Ok(json!({
                    "query": query,
                    "count": hits.len(),
                    "hits": hits,
                }))
            }
            Command::FoundingGuide { country, mode } => {
                let c_filter = country
                    .as_deref()
                    .and_then(model::Jurisdiction::from_str_loose);
                let m_filter = mode
                    .as_deref()
                    .and_then(founding::FounderMode::from_str_loose);
                let guides: Vec<&founding::LegalFormGuide> = founding::LEGAL_FORMS
                    .iter()
                    .filter(|g| c_filter.is_none_or(|c| g.country == c))
                    .filter(|g| m_filter.is_none_or(|m| g.mode == m))
                    .collect();
                Ok(json!({
                    "disclaimer": "Orientation only -- not legal or tax advice. Confirm with a local Notar, Steuerberater, Solicitor, or CPA.",
                    "workspace_jurisdiction": self.ws.jurisdiction.code(),
                    "workspace_currency": self.ws.currency.code(),
                    "count": guides.len(),
                    "guides": guides,
                }))
            }
            Command::SetJurisdiction { country, currency } => {
                let j = model::Jurisdiction::from_str_loose(&country).ok_or_else(|| {
                    SmbError::Validation(format!(
                        "Unknown jurisdiction '{country}' (expected: AT, UK, US)"
                    ))
                })?;
                let cur = match currency {
                    Some(raw) => model::CurrencyCode::from_str_loose(&raw).ok_or_else(|| {
                        SmbError::Validation(format!(
                            "Unknown currency '{raw}' (expected: EUR, GBP, USD)"
                        ))
                    })?,
                    None => j.default_currency(),
                };
                self.snapshot_for_undo();
                self.ws.jurisdiction = j;
                self.ws.currency = cur;
                Ok(json!({
                    "jurisdiction": j.code(),
                    "currency": cur.code(),
                }))
            }
            Command::BootstrapCompany {
                company_name,
                country,
                mode,
                form_id,
                currency,
                reset_demo,
            } => {
                let j = model::Jurisdiction::from_str_loose(&country).ok_or_else(|| {
                    SmbError::Validation(format!(
                        "Unknown jurisdiction '{country}' (expected: AT, UK, US)"
                    ))
                })?;
                let m = founding::FounderMode::from_str_loose(&mode).ok_or_else(|| {
                    SmbError::Validation(format!("Unknown mode '{mode}' (expected: solo or mates)"))
                })?;
                let cur = match currency {
                    Some(raw) => {
                        Some(model::CurrencyCode::from_str_loose(&raw).ok_or_else(|| {
                            SmbError::Validation(format!(
                                "Unknown currency '{raw}' (expected: EUR, GBP, USD)"
                            ))
                        })?)
                    }
                    None => None,
                };
                let known_tasks = self.task_ids();
                let report = founding::bootstrap_company(
                    self,
                    &company_name,
                    j,
                    m,
                    &form_id,
                    cur,
                    reset_demo,
                )
                .map_err(SmbError::Validation)?;
                let mut val = serde_json::to_value(report).unwrap_or_else(|_| json!({}));
                self.file_new_tasks(&known_tasks, &mut val);
                Ok(val)
            }
            Command::ImportSetupcraft { root } => {
                let known_tasks = self.task_ids();
                let d = self.drain_setupcraft(root.as_deref().map(std::path::Path::new))?;
                let mut val = serde_json::to_value(d).unwrap_or_else(|_| json!({}));
                self.file_new_tasks(&known_tasks, &mut val);
                Ok(val)
            }
            Command::ListShareholders => {
                let today = self.today();
                let total_shares: u64 = self.ws.shareholders.iter().map(|s| s.shares).sum();
                let rows: Vec<Value> = self
                    .ws
                    .shareholders
                    .iter()
                    .map(|s| {
                        let vested = s.vested_shares(today);
                        let pct = if total_shares == 0 {
                            0.0
                        } else {
                            (s.shares as f64 / total_shares as f64) * 100.0
                        };
                        json!({
                            "id": s.id,
                            "name": s.name,
                            "role": s.role,
                            "shares": s.shares,
                            "ownership_pct": (pct * 100.0).round() / 100.0,
                            "vested_shares": vested,
                            "vesting_months": s.vesting_months,
                            "cliff_months": s.cliff_months,
                            "start_date": s.start_date,
                            "paid_in_cents": s.paid_in_cents,
                            "eighty_three_b_filed": s.eighty_three_b_filed,
                        })
                    })
                    .collect();
                Ok(json!({
                    "total_shares": total_shares,
                    "currency": self.ws.currency.code(),
                    "count": rows.len(),
                    "shareholders": rows,
                }))
            }
            Command::AddShareholder {
                id,
                name,
                role,
                shares,
                vesting_months,
                cliff_months,
                start_date,
                paid_in_cents,
                eighty_three_b_filed,
            } => {
                let clean = name.trim();
                if clean.is_empty() {
                    return Err(SmbError::Validation("Shareholder name is required".into()));
                }
                if shares == 0 {
                    return Err(SmbError::Validation(
                        "Shares must be greater than zero".into(),
                    ));
                }
                let grant_id = id.unwrap_or_else(|| format!("sh_{}", Uuid::new_v4().simple()));
                self.snapshot_for_undo();
                let grant = ShareholderGrant {
                    id: grant_id,
                    name: clean.to_string(),
                    role: role
                        .filter(|r| !r.trim().is_empty())
                        .unwrap_or_else(|| "Co-Founder".into()),
                    shares,
                    vesting_months: vesting_months.unwrap_or(48),
                    cliff_months: cliff_months.unwrap_or(12),
                    start_date: start_date
                        .filter(|d| !d.trim().is_empty())
                        .unwrap_or_else(today_iso),
                    paid_in_cents: paid_in_cents.unwrap_or(0).max(0),
                    eighty_three_b_filed: eighty_three_b_filed.unwrap_or(false),
                };
                self.ws.shareholders.push(grant.clone());
                Ok(json!({ "shareholder": grant }))
            }
            Command::RemoveShareholder { id } => {
                if !self.ws.shareholders.iter().any(|s| s.id == id) {
                    return Err(SmbError::NotFound(format!("Shareholder '{id}'")));
                }
                self.snapshot_for_undo();
                self.ws.shareholders.retain(|s| s.id != id);
                Ok(json!({ "removed": id }))
            }
            Command::ToggleShareholder83b { id } => {
                if !self.ws.shareholders.iter().any(|s| s.id == id) {
                    return Err(SmbError::NotFound(format!("Shareholder '{id}'")));
                }
                self.snapshot_for_undo();
                let sh = self
                    .ws
                    .shareholders
                    .iter_mut()
                    .find(|s| s.id == id)
                    .ok_or_else(|| SmbError::NotFound(format!("Shareholder '{id}'")))?;
                sh.eighty_three_b_filed = !sh.eighty_three_b_filed;
                Ok(json!({
                    "id": sh.id,
                    "eighty_three_b_filed": sh.eighty_three_b_filed,
                }))
            }
            Command::ResetDemoSeed => {
                self.snapshot_before_clearing();
                // Kept, or the events would start their workflows again.
                let shop_imports = std::mem::take(&mut self.ws.shop_imports);
                self.ws = seed_demo_workspace();
                self.ws.shop_imports = shop_imports;
                Ok(json!({ "reset": true }))
            }
            Command::Undo => Ok(json!({ "undone": self.step_history(true)? })),
            Command::Redo => Ok(json!({ "redone": self.step_history(false)? })),
        }
    }
}

fn require(role: Role, perm: Permission) -> Result<(), SmbError> {
    if role.has(perm) {
        return Ok(());
    }
    Err(SmbError::Forbidden(format!(
        "Role '{}' does not have permission {perm:?}",
        role.label()
    )))
}

/// The id for a new record: the one given, or `<prefix>_<8 hex>`. An id that
/// is already `taken` is refused, because ids are primary keys in SQLite: one
/// duplicate in memory would make every later save fail.
fn new_id(
    prefix: &str,
    given: Option<String>,
    taken: impl Fn(&str) -> bool,
) -> Result<String, SmbError> {
    match given
        .map(|i| i.trim().to_string())
        .filter(|i| !i.is_empty())
    {
        Some(id) if taken(&id) => Err(SmbError::Validation(format!("Duplicate id: {id}"))),
        Some(id) => Ok(id),
        None => Ok(format!(
            "{prefix}_{}",
            &Uuid::new_v4().simple().to_string()[..8]
        )),
    }
}

fn csv_cell(raw: &str) -> String {
    if raw.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", raw.replace('"', "\"\""))
    } else {
        raw.to_string()
    }
}

pub fn export_csv(ws: &SmbWorkspace, entity: &str) -> Result<String, SmbError> {
    let mut out = String::new();
    match entity.trim().to_ascii_lowercase().as_str() {
        "clients" => {
            out.push_str("id,name,company,email\n");
            for c in &ws.clients {
                out.push_str(&format!(
                    "{},{},{},{}\n",
                    csv_cell(&c.id),
                    csv_cell(&c.name),
                    csv_cell(&c.company),
                    csv_cell(&c.email)
                ));
            }
        }
        "invoices" => {
            out.push_str("id,client_id,title,amount_cents,currency,status,due_date\n");
            for i in &ws.invoices {
                out.push_str(&format!(
                    "{},{},{},{},{},{},{}\n",
                    csv_cell(&i.id),
                    csv_cell(&i.client_id),
                    csv_cell(&i.title),
                    i.amount_cents,
                    csv_cell(&i.currency),
                    csv_cell(i.status.label()),
                    csv_cell(&i.due_date)
                ));
            }
        }
        "expenses" => {
            out.push_str("id,vendor,category,amount_cents,currency,date,deductible\n");
            for e in &ws.expenses {
                out.push_str(&format!(
                    "{},{},{},{},{},{},{}\n",
                    csv_cell(&e.id),
                    csv_cell(&e.vendor),
                    csv_cell(&e.category),
                    e.amount_cents,
                    csv_cell(&e.currency),
                    csv_cell(&e.date),
                    e.deductible
                ));
            }
        }
        "contracts" => {
            out.push_str("id,client_id,title,value_cents,currency,status,renewal_date\n");
            for c in &ws.contracts {
                out.push_str(&format!(
                    "{},{},{},{},{},{},{}\n",
                    csv_cell(&c.id),
                    csv_cell(&c.client_id),
                    csv_cell(&c.title),
                    c.value_cents,
                    csv_cell(&c.currency),
                    csv_cell(c.status.label()),
                    csv_cell(&c.renewal_date)
                ));
            }
        }
        "tasks" => {
            out.push_str("id,title,project,priority,done\n");
            for t in &ws.tasks {
                out.push_str(&format!(
                    "{},{},{},{},{}\n",
                    csv_cell(&t.id),
                    csv_cell(&t.title),
                    csv_cell(&t.project),
                    csv_cell(t.priority.label()),
                    t.done
                ));
            }
        }
        "accounts" => {
            out.push_str("id,name,institution,currency,balance_cents\n");
            for a in &ws.accounts {
                out.push_str(&format!(
                    "{},{},{},{},{}\n",
                    csv_cell(&a.id),
                    csv_cell(&a.name),
                    csv_cell(&a.institution),
                    csv_cell(&a.currency),
                    a.balance_cents
                ));
            }
        }
        "assets" => {
            out.push_str("id,name,category,serial,value_cents,assigned_to\n");
            for a in &ws.assets {
                out.push_str(&format!(
                    "{},{},{},{},{},{}\n",
                    csv_cell(&a.id),
                    csv_cell(&a.name),
                    csv_cell(&a.category),
                    csv_cell(&a.serial),
                    a.value_cents,
                    csv_cell(&a.assigned_to)
                ));
            }
        }
        "members" => {
            out.push_str("id,name,role,hourly_rate_cents,active\n");
            for m in &ws.members {
                out.push_str(&format!(
                    "{},{},{},{},{}\n",
                    csv_cell(&m.id),
                    csv_cell(&m.name),
                    csv_cell(&m.role),
                    m.hourly_rate_cents,
                    m.active
                ));
            }
        }
        "wiki" => {
            out.push_str("id,title,category,body\n");
            for w in &ws.wiki_pages {
                out.push_str(&format!(
                    "{},{},{},{}\n",
                    csv_cell(&w.id),
                    csv_cell(&w.title),
                    csv_cell(&w.category),
                    csv_cell(&w.body)
                ));
            }
        }
        "products" => {
            out.push_str("id,sku,name,unit_price_cents,stock_qty\n");
            for p in &ws.products {
                out.push_str(&format!(
                    "{},{},{},{},{}\n",
                    csv_cell(&p.id),
                    csv_cell(&p.sku),
                    csv_cell(&p.name),
                    p.unit_price_cents,
                    p.stock_qty
                ));
            }
        }
        "time" => {
            out.push_str("id,member_id,date,minutes,contract_id,client_id,project,note,billable,invoice_id\n");
            for t in &ws.time_entries {
                out.push_str(&format!(
                    "{},{},{},{},{},{},{},{},{},{}\n",
                    csv_cell(&t.id),
                    csv_cell(&t.member_id),
                    csv_cell(&t.date),
                    t.minutes,
                    csv_cell(&t.contract_id),
                    csv_cell(&t.client_id),
                    csv_cell(&t.project),
                    csv_cell(&t.note),
                    t.billable,
                    csv_cell(&t.invoice_id)
                ));
            }
        }
        other => {
            return Err(SmbError::Validation(format!(
                "Unsupported CSV entity '{other}' (expected clients, invoices, expenses, contracts, tasks, accounts, assets, members, wiki, products or time)"
            )));
        }
    }
    Ok(out)
}

pub fn dispatch(engine: &mut SmbEngine, cmd: Command) -> Value {
    match engine.execute(cmd) {
        Ok(data) => json!({ "ok": true, "data": data }),
        Err(err) => json!({ "ok": false, "error": err.to_string() }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_seed_loads_and_computes_summary() {
        let mut engine = SmbEngine::new_with_demo();
        let st = dispatch(&mut engine, Command::Status);
        assert_eq!(st["ok"], true);
        assert_eq!(st["data"]["clients"], 3);
        assert_eq!(st["data"]["invoices"], 3);
        let summary = engine.compute_summary();
        assert_eq!(summary.paid_revenue_cents, 420_000);
        // The sent invoice only: the draft of 950,00 is not owed yet.
        assert_eq!(summary.outstanding_cents, 185_000);
        let cockpit = engine.compute_cockpit().to_string();
        assert!(cockpit.contains("inv_2026_002"), "{cockpit}");
        assert!(!cockpit.contains("inv_2026_003"), "{cockpit}");
        assert_eq!(summary.total_expenses_cents, 55_400);
        assert_eq!(summary.net_cashflow_cents, 364_600);
    }

    #[test]
    fn hostile_empty_client_and_negative_invoice_rejected() {
        let mut engine = SmbEngine::new_with_demo();
        let r1 = dispatch(
            &mut engine,
            Command::AddClient {
                id: None,
                name: "   ".into(),
                company: None,
                email: None,
                notes: None,
            },
        );
        assert_eq!(r1["ok"], false);

        let r2 = dispatch(
            &mut engine,
            Command::AddInvoice {
                id: None,
                client_id: "cli_tuw".into(),
                title: "Bad".into(),
                amount_cents: -500,
                due_date: None,
                tax: None,
                net: None,
            },
        );
        assert_eq!(r2["ok"], false);
    }

    #[test]
    fn invoice_creation_and_mark_paid_updates_revenue() {
        let mut engine = SmbEngine::new_with_demo();
        let before = engine.compute_summary().paid_revenue_cents;
        let add = dispatch(
            &mut engine,
            Command::AddInvoice {
                id: Some("inv_new".into()),
                client_id: "cli_tuw".into(),
                title: "New Milestone".into(),
                amount_cents: 100_000,
                due_date: None,
                tax: None,
                net: None,
            },
        );
        assert_eq!(add["ok"], true);
        let paid = dispatch(
            &mut engine,
            Command::MarkInvoicePaid {
                id: "inv_new".into(),
            },
        );
        assert_eq!(paid["ok"], true);
        assert_eq!(
            engine.compute_summary().paid_revenue_cents,
            before + 100_000
        );
    }

    #[test]
    fn expense_contract_and_task_crud_work() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddExpense {
                    id: Some("exp_test".into()),
                    vendor: "Conrad".into(),
                    category: "Hardware".into(),
                    amount_cents: 12_500,
                    date: None,
                    deductible: Some(true),
                    notes: None,
                    tax: None,
                    vendor_country: None,
                }
            )["ok"],
            true
        );
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddContract {
                    id: Some("ctr_test".into()),
                    client_id: "cli_happylab".into(),
                    title: "Workshop Q1".into(),
                    value_cents: 250_000,
                    renewal_date: None,
                }
            )["ok"],
            true
        );
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddTask {
                    id: Some("tsk_test".into()),
                    title: "Prepare invoice".into(),
                    project: Some("Ops".into()),
                    priority: Some(TaskPriority::High),
                }
            )["ok"],
            true
        );
        let toggled = dispatch(
            &mut engine,
            Command::ToggleTask {
                id: "tsk_test".into(),
            },
        );
        assert_eq!(toggled["data"]["task"]["done"], true);
    }

    #[test]
    fn undo_redo_restores_workspace_state() {
        let mut engine = SmbEngine::new_with_demo();
        let orig = engine.ws.clients.len();
        let _ = dispatch(
            &mut engine,
            Command::AddClient {
                id: Some("cli_u".into()),
                name: "Undo Client".into(),
                company: None,
                email: None,
                notes: None,
            },
        );
        assert_eq!(engine.ws.clients.len(), orig + 1);
        assert_eq!(dispatch(&mut engine, Command::Undo)["data"]["undone"], true);
        assert_eq!(engine.ws.clients.len(), orig);
        assert_eq!(dispatch(&mut engine, Command::Redo)["data"]["redone"], true);
        assert_eq!(engine.ws.clients.len(), orig + 1);
    }

    #[test]
    fn sqlite_roundtrip_persists_all_pillars() {
        let db_path =
            std::env::temp_dir().join(format!("smbcraft_test_{}.db", Uuid::new_v4().simple()));
        let opened = SmbEngine::open_or_seed(&db_path);
        assert!(opened.is_ok());
        if let Ok(mut eng) = opened {
            let _ = dispatch(
                &mut eng,
                Command::AddClient {
                    id: Some("cli_persist".into()),
                    name: "Persist GmbH".into(),
                    company: Some("Persist".into()),
                    email: None,
                    notes: None,
                },
            );
            let _ = dispatch(
                &mut eng,
                Command::AddInvoice {
                    id: Some("inv_persist".into()),
                    client_id: "cli_persist".into(),
                    title: "Persisted Invoice".into(),
                    amount_cents: 50_000,
                    due_date: None,
                    tax: None,
                    net: None,
                },
            );
            assert!(eng.save_db(&db_path).is_ok());
        }
        let reopened = SmbEngine::open_or_seed(&db_path);
        assert!(reopened.is_ok());
        if let Ok(eng) = reopened {
            assert!(eng.ws.clients.iter().any(|c| c.id == "cli_persist"));
            assert!(eng.ws.invoices.iter().any(|i| i.id == "inv_persist"));
        }
        let _ = std::fs::remove_file(&db_path);
    }

    #[test]
    fn missing_client_for_invoice_or_contract_fails() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddInvoice {
                    id: None,
                    client_id: "nope".into(),
                    title: "X".into(),
                    amount_cents: 100,
                    due_date: None,
                    tax: None,
                    net: None,
                }
            )["ok"],
            false
        );
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddContract {
                    id: None,
                    client_id: "nope".into(),
                    title: "X".into(),
                    value_cents: 100,
                    renewal_date: None,
                }
            )["ok"],
            false
        );
    }

    #[test]
    fn duplicate_client_id_rejected() {
        let mut engine = SmbEngine::new_with_demo();
        let res = dispatch(
            &mut engine,
            Command::AddClient {
                id: Some("cli_tuw".into()),
                name: "Dup".into(),
                company: None,
                email: None,
                notes: None,
            },
        );
        assert_eq!(res["ok"], false);
    }

    #[test]
    fn empty_invoice_title_and_zero_amount_rejected() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddInvoice {
                    id: None,
                    client_id: "cli_tuw".into(),
                    title: "  ".into(),
                    amount_cents: 100,
                    due_date: None,
                    tax: None,
                    net: None,
                }
            )["ok"],
            false
        );
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddInvoice {
                    id: None,
                    client_id: "cli_tuw".into(),
                    title: "Zero".into(),
                    amount_cents: 0,
                    due_date: None,
                    tax: None,
                    net: None,
                }
            )["ok"],
            false
        );
    }

    #[test]
    fn empty_expense_vendor_and_nonpositive_amount_rejected() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddExpense {
                    id: None,
                    vendor: "".into(),
                    category: "Ops".into(),
                    amount_cents: 500,
                    date: None,
                    deductible: None,
                    notes: None,
                    tax: None,
                    vendor_country: None,
                }
            )["ok"],
            false
        );
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddExpense {
                    id: None,
                    vendor: "Shop".into(),
                    category: "Ops".into(),
                    amount_cents: 0,
                    date: None,
                    deductible: None,
                    notes: None,
                    tax: None,
                    vendor_country: None,
                }
            )["ok"],
            false
        );
    }

    #[test]
    fn empty_contract_title_and_zero_value_rejected() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddContract {
                    id: None,
                    client_id: "cli_tuw".into(),
                    title: "  ".into(),
                    value_cents: 1000,
                    renewal_date: None,
                }
            )["ok"],
            false
        );
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddContract {
                    id: None,
                    client_id: "cli_tuw".into(),
                    title: "Zero".into(),
                    value_cents: 0,
                    renewal_date: None,
                }
            )["ok"],
            false
        );
    }

    #[test]
    fn empty_task_title_rejected() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddTask {
                    id: None,
                    title: "   ".into(),
                    project: None,
                    priority: None,
                }
            )["ok"],
            false
        );
    }

    #[test]
    fn mark_invoice_paid_missing_id_fails() {
        let mut engine = SmbEngine::new_with_demo();
        let res = dispatch(
            &mut engine,
            Command::MarkInvoicePaid {
                id: "missing_inv".into(),
            },
        );
        assert_eq!(res["ok"], false);
    }

    #[test]
    fn toggle_task_missing_id_fails_and_double_toggle_restores() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(
                &mut engine,
                Command::ToggleTask {
                    id: "missing_tsk".into(),
                }
            )["ok"],
            false
        );
        let t1 = dispatch(
            &mut engine,
            Command::ToggleTask {
                id: "tsk_001".into(),
            },
        );
        assert_eq!(t1["data"]["task"]["done"], true);
        let t2 = dispatch(
            &mut engine,
            Command::ToggleTask {
                id: "tsk_001".into(),
            },
        );
        assert_eq!(t2["data"]["task"]["done"], false);
    }

    #[test]
    fn list_commands_return_expected_arrays() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(&mut engine, Command::ListClients)["data"]["clients"]
                .as_array()
                .map(Vec::len),
            Some(3)
        );
        assert_eq!(
            dispatch(&mut engine, Command::ListInvoices)["data"]["invoices"]
                .as_array()
                .map(Vec::len),
            Some(3)
        );
        assert_eq!(
            dispatch(&mut engine, Command::ListExpenses)["data"]["expenses"]
                .as_array()
                .map(Vec::len),
            Some(3)
        );
        assert_eq!(
            dispatch(&mut engine, Command::ListContracts)["data"]["contracts"]
                .as_array()
                .map(Vec::len),
            Some(2)
        );
        assert_eq!(
            dispatch(&mut engine, Command::ListTasks)["data"]["tasks"]
                .as_array()
                .map(Vec::len),
            Some(3)
        );
    }

    #[test]
    fn summary_distinguishes_deductible_and_nondeductible_expenses() {
        let mut engine = SmbEngine::new_with_demo();
        let before = engine.compute_summary();
        let _ = dispatch(
            &mut engine,
            Command::AddExpense {
                id: Some("exp_nd".into()),
                vendor: "Cafe".into(),
                category: "Personal".into(),
                amount_cents: 10_000,
                date: None,
                deductible: Some(false),
                notes: None,
                tax: None,
                vendor_country: None,
            },
        );
        let after = engine.compute_summary();
        assert_eq!(
            after.total_expenses_cents,
            before.total_expenses_cents + 10_000
        );
        assert_eq!(
            after.deductible_expenses_cents,
            before.deductible_expenses_cents
        );
        assert_eq!(after.net_cashflow_cents, before.net_cashflow_cents - 10_000);
    }

    #[test]
    fn summary_negative_net_cashflow_when_expenses_exceed_revenue() {
        let mut engine = SmbEngine::new_with_demo();
        let _ = dispatch(
            &mut engine,
            Command::AddExpense {
                id: Some("exp_big".into()),
                vendor: "CNC".into(),
                category: "CapEx".into(),
                amount_cents: 1_000_000,
                date: None,
                deductible: Some(true),
                notes: None,
                tax: None,
                vendor_country: None,
            },
        );
        assert!(engine.compute_summary().net_cashflow_cents < 0);
    }

    #[test]
    fn summary_excludes_non_active_contracts_from_active_value() {
        let mut engine = SmbEngine::new_with_demo();
        let before = engine.compute_summary().active_contract_value_cents;
        engine.ws.contracts.push(Contract {
            id: "ctr_done".into(),
            client_id: "cli_tuw".into(),
            title: "Past".into(),
            value_cents: 999_000,
            currency: "EUR".into(),
            status: ContractStatus::Completed,
            renewal_date: "2025-01-01".into(),
        });
        assert_eq!(engine.compute_summary().active_contract_value_cents, before);
    }

    #[test]
    fn reset_demo_seed_restores_defaults_and_is_undoable() {
        let mut engine = SmbEngine::new_with_demo();
        let _ = dispatch(
            &mut engine,
            Command::AddClient {
                id: Some("cli_extra".into()),
                name: "Extra".into(),
                company: None,
                email: None,
                notes: None,
            },
        );
        assert_eq!(engine.ws.clients.len(), 4);
        assert_eq!(
            dispatch(&mut engine, Command::ResetDemoSeed)["data"]["reset"],
            true
        );
        assert_eq!(engine.ws.clients.len(), 3);
        assert_eq!(dispatch(&mut engine, Command::Undo)["data"]["undone"], true);
        assert_eq!(engine.ws.clients.len(), 4);
    }

    #[test]
    fn undo_on_empty_stack_returns_false_and_new_mutation_clears_redo() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(&mut engine, Command::Undo)["data"]["undone"],
            false
        );
        let _ = dispatch(
            &mut engine,
            Command::AddTask {
                id: Some("t1".into()),
                title: "A".into(),
                project: None,
                priority: None,
            },
        );
        assert_eq!(dispatch(&mut engine, Command::Undo)["data"]["undone"], true);
        assert!(engine.can_redo());
        let _ = dispatch(
            &mut engine,
            Command::AddTask {
                id: Some("t2".into()),
                title: "B".into(),
                project: None,
                priority: None,
            },
        );
        assert!(!engine.can_redo());
    }

    #[test]
    fn undo_stack_caps_at_64_snapshots() {
        let mut engine = SmbEngine::new_with_demo();
        for i in 0..70 {
            let _ = dispatch(
                &mut engine,
                Command::AddTask {
                    id: Some(format!("t_{i}")),
                    title: format!("Task {i}"),
                    project: None,
                    priority: None,
                },
            );
        }
        let mut undo_count = 0;
        while dispatch(&mut engine, Command::Undo)["data"]["undone"] == true {
            undo_count += 1;
        }
        assert_eq!(undo_count, 64);
    }

    #[test]
    fn format_eur_handles_positive_zero_and_negative_cents() {
        use crate::model::format_eur;
        assert_eq!(format_eur(0), "EUR 0.00");
        assert_eq!(format_eur(5), "EUR 0.05");
        assert_eq!(format_eur(420_000), "EUR 4200.00");
        assert_eq!(format_eur(-105), "-EUR 1.05");
    }

    #[test]
    fn enum_from_str_lossy_parsers_handle_variants_and_fallbacks() {
        assert_eq!(InvoiceStatus::from_str_lossy("PAID"), InvoiceStatus::Paid);
        assert_eq!(InvoiceStatus::from_str_lossy(" sent "), InvoiceStatus::Sent);
        assert_eq!(
            InvoiceStatus::from_str_lossy("unknown"),
            InvoiceStatus::Draft
        );
        assert_eq!(
            ContractStatus::from_str_lossy("active"),
            ContractStatus::Active
        );
        assert_eq!(
            ContractStatus::from_str_lossy("Completed"),
            ContractStatus::Completed
        );
        assert_eq!(
            ContractStatus::from_str_lossy("other"),
            ContractStatus::Draft
        );
        assert_eq!(TaskPriority::from_str_lossy("high"), TaskPriority::High);
        assert_eq!(TaskPriority::from_str_lossy("LOW"), TaskPriority::Low);
        assert_eq!(TaskPriority::from_str_lossy("x"), TaskPriority::Medium);
    }

    #[test]
    fn load_from_nonexistent_db_returns_none() {
        let missing =
            std::env::temp_dir().join(format!("smb_missing_{}.db", Uuid::new_v4().simple()));
        let res = db::load_from_db(&missing);
        assert!(res.is_ok());
        assert_eq!(res.ok().flatten(), None);
    }

    #[test]
    fn db_roundtrip_preserves_deductible_false_and_priorities() {
        let db_path =
            std::env::temp_dir().join(format!("smb_flags_{}.db", Uuid::new_v4().simple()));
        if let Ok(mut eng) = SmbEngine::open_or_seed(&db_path) {
            let _ = dispatch(
                &mut eng,
                Command::AddExpense {
                    id: Some("exp_nd2".into()),
                    vendor: "Gift".into(),
                    category: "Other".into(),
                    amount_cents: 2500,
                    date: None,
                    deductible: Some(false),
                    notes: None,
                    tax: None,
                    vendor_country: None,
                },
            );
            let _ = dispatch(
                &mut eng,
                Command::AddTask {
                    id: Some("tsk_hi".into()),
                    title: "Urgent".into(),
                    project: Some("Tax".into()),
                    priority: Some(TaskPriority::High),
                },
            );
            assert!(eng.save_db(&db_path).is_ok());
        }
        if let Ok(eng) = SmbEngine::open_or_seed(&db_path) {
            let exp = eng.ws.expenses.iter().find(|e| e.id == "exp_nd2");
            assert_eq!(exp.map(|e| e.deductible), Some(false));
            let tsk = eng.ws.tasks.iter().find(|t| t.id == "tsk_hi");
            assert_eq!(tsk.map(|t| t.priority), Some(TaskPriority::High));
        }
        let _ = std::fs::remove_file(&db_path);
    }

    #[test]
    fn default_expense_category_when_blank() {
        let mut engine = SmbEngine::new_with_demo();
        let res = dispatch(
            &mut engine,
            Command::AddExpense {
                id: Some("exp_cat".into()),
                vendor: "Post".into(),
                category: "   ".into(),
                amount_cents: 450,
                date: None,
                deductible: None,
                notes: None,
                tax: None,
                vendor_country: None,
            },
        );
        assert_eq!(res["data"]["expense"]["category"], "General");
    }

    #[test]
    fn summary_command_matches_compute_summary() {
        let mut engine = SmbEngine::new_with_demo();
        let expected = engine.compute_summary();
        let res = dispatch(&mut engine, Command::Summary);
        assert_eq!(res["ok"], true);
        assert_eq!(
            res["data"]["paid_revenue_cents"],
            expected.paid_revenue_cents
        );
        assert_eq!(
            res["data"]["net_cashflow_cents"],
            expected.net_cashflow_cents
        );
    }

    #[test]
    fn engine_default_matches_new_with_demo() {
        let a = SmbEngine::default();
        let b = SmbEngine::new_with_demo();
        assert_eq!(a.ws, b.ws);
    }

    #[test]
    fn summary_counts_open_tasks_accurately() {
        let mut engine = SmbEngine::new_with_demo();
        let open_before = engine.compute_summary().open_task_count;
        let _ = dispatch(
            &mut engine,
            Command::ToggleTask {
                id: "tsk_001".into(),
            },
        );
        assert_eq!(engine.compute_summary().open_task_count, open_before - 1);
    }

    #[test]
    fn mark_invoice_paid_updates_outstanding_to_zero_when_all_paid() {
        let mut engine = SmbEngine::new_with_demo();
        let _ = dispatch(
            &mut engine,
            Command::MarkInvoicePaid {
                id: "inv_2026_002".into(),
            },
        );
        let _ = dispatch(
            &mut engine,
            Command::MarkInvoicePaid {
                id: "inv_2026_003".into(),
            },
        );
        assert_eq!(engine.compute_summary().outstanding_cents, 0);
    }

    #[test]
    fn add_client_trims_whitespace() {
        let mut engine = SmbEngine::new_with_demo();
        let res = dispatch(
            &mut engine,
            Command::AddClient {
                id: Some("cli_trim".into()),
                name: "  Max Mustermann  ".into(),
                company: Some("  Muster GmbH  ".into()),
                email: Some("  max@muster.example  ".into()),
                notes: None,
            },
        );
        assert_eq!(res["data"]["client"]["name"], "Max Mustermann");
        assert_eq!(res["data"]["client"]["company"], "Muster GmbH");
        assert_eq!(res["data"]["client"]["email"], "max@muster.example");
    }

    #[test]
    fn add_contract_sets_active_status_and_updates_summary() {
        let mut engine = SmbEngine::new_with_demo();
        let before = engine.compute_summary().active_contract_value_cents;
        let res = dispatch(
            &mut engine,
            Command::AddContract {
                id: Some("ctr_new".into()),
                client_id: "cli_tuw".into(),
                title: "Phase 2".into(),
                value_cents: 200_000,
                renewal_date: Some("2028-01-01".into()),
            },
        );
        assert_eq!(res["data"]["contract"]["status"], "active");
        assert_eq!(
            engine.compute_summary().active_contract_value_cents,
            before + 200_000
        );
    }

    #[test]
    fn delete_client_fails_when_referenced_by_invoice_or_contract() {
        let mut engine = SmbEngine::new_with_demo();
        let res = dispatch(
            &mut engine,
            Command::DeleteClient {
                id: "cli_tuw".into(),
            },
        );
        assert_eq!(res["ok"], false);
    }

    #[test]
    fn delete_client_succeeds_when_unreferenced() {
        let mut engine = SmbEngine::new_with_demo();
        let _ = dispatch(
            &mut engine,
            Command::AddClient {
                id: Some("cli_free".into()),
                name: "Free".into(),
                company: None,
                email: None,
                notes: None,
            },
        );
        let res = dispatch(
            &mut engine,
            Command::DeleteClient {
                id: "cli_free".into(),
            },
        );
        assert_eq!(res["ok"], true);
        assert!(!engine.ws.clients.iter().any(|c| c.id == "cli_free"));
    }

    #[test]
    fn delete_client_missing_id_fails() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(&mut engine, Command::DeleteClient { id: "nope".into() })["ok"],
            false
        );
    }

    #[test]
    fn send_invoice_transitions_draft_to_sent() {
        let mut engine = SmbEngine::new_with_demo();
        let res = dispatch(
            &mut engine,
            Command::SendInvoice {
                id: "inv_2026_003".into(),
            },
        );
        assert_eq!(res["ok"], true);
        assert_eq!(res["data"]["invoice"]["status"], "sent");
    }

    #[test]
    fn send_invoice_missing_id_fails() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(
                &mut engine,
                Command::SendInvoice {
                    id: "missing".into(),
                }
            )["ok"],
            false
        );
    }

    #[test]
    fn send_invoice_does_not_downgrade_paid_invoice() {
        let mut engine = SmbEngine::new_with_demo();
        let res = dispatch(
            &mut engine,
            Command::SendInvoice {
                id: "inv_2026_001".into(),
            },
        );
        assert_eq!(res["data"]["invoice"]["status"], "paid");
    }

    #[test]
    fn delete_expense_removes_item_and_updates_summary() {
        let mut engine = SmbEngine::new_with_demo();
        let before = engine.compute_summary().total_expenses_cents;
        let res = dispatch(
            &mut engine,
            Command::DeleteExpense {
                id: "exp_002".into(),
            },
        );
        assert_eq!(res["ok"], true);
        assert_eq!(engine.compute_summary().total_expenses_cents, before - 4900);
    }

    #[test]
    fn delete_expense_missing_id_fails() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(
                &mut engine,
                Command::DeleteExpense {
                    id: "missing".into(),
                }
            )["ok"],
            false
        );
    }

    #[test]
    fn complete_contract_transitions_active_to_completed() {
        let mut engine = SmbEngine::new_with_demo();
        let before = engine.compute_summary().active_contract_value_cents;
        let res = dispatch(
            &mut engine,
            Command::CompleteContract {
                id: "ctr_002".into(),
            },
        );
        assert_eq!(res["ok"], true);
        assert_eq!(res["data"]["contract"]["status"], "completed");
        assert_eq!(
            engine.compute_summary().active_contract_value_cents,
            before - 350_000
        );
    }

    #[test]
    fn complete_contract_missing_id_fails() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(
                &mut engine,
                Command::CompleteContract {
                    id: "missing".into(),
                }
            )["ok"],
            false
        );
    }

    #[test]
    fn search_all_finds_matches_across_pillars() {
        let mut engine = SmbEngine::new_with_demo();
        let res = dispatch(
            &mut engine,
            Command::SearchAll {
                query: "wien".into(),
            },
        );
        assert_eq!(res["ok"], true);
        assert!(!res["data"]["clients"]
            .as_array()
            .map(Vec::is_empty)
            .unwrap_or(true));
        assert!(!res["data"]["expenses"]
            .as_array()
            .map(Vec::is_empty)
            .unwrap_or(true));
    }

    #[test]
    fn search_all_empty_query_fails() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(
                &mut engine,
                Command::SearchAll {
                    query: "   ".into(),
                }
            )["ok"],
            false
        );
    }

    #[test]
    fn search_all_no_match_returns_empty_arrays() {
        let mut engine = SmbEngine::new_with_demo();
        let res = dispatch(
            &mut engine,
            Command::SearchAll {
                query: "zzzz_nonexistent_zzzz".into(),
            },
        );
        assert_eq!(res["ok"], true);
        assert_eq!(res["data"]["clients"].as_array().map(Vec::len), Some(0));
        assert_eq!(res["data"]["invoices"].as_array().map(Vec::len), Some(0));
    }

    #[test]
    fn export_csv_clients_has_header_and_rows() {
        let mut engine = SmbEngine::new_with_demo();
        let res = dispatch(
            &mut engine,
            Command::ExportCsv {
                entity: "clients".into(),
            },
        );
        assert_eq!(res["ok"], true);
        let csv = res["data"]["csv"].as_str().unwrap_or("");
        assert!(csv.starts_with("id,name,company,email\n"));
        assert!(csv.contains("cli_tuw"));
    }

    #[test]
    fn export_csv_invoices_expenses_contracts_tasks_succeed() {
        let mut engine = SmbEngine::new_with_demo();
        for ent in ["invoices", "expenses", "contracts", "tasks"] {
            let res = dispatch(&mut engine, Command::ExportCsv { entity: ent.into() });
            assert_eq!(res["ok"], true);
            assert!(!res["data"]["csv"].as_str().unwrap_or("").is_empty());
        }
    }

    #[test]
    fn export_csv_invalid_entity_fails() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(
                &mut engine,
                Command::ExportCsv {
                    entity: "widgets".into(),
                }
            )["ok"],
            false
        );
    }

    #[test]
    fn export_csv_escapes_commas_and_quotes() {
        let mut engine = SmbEngine::new_with_demo();
        let _ = dispatch(
            &mut engine,
            Command::AddClient {
                id: Some("cli_csv".into()),
                name: "Doe, \"Jane\"".into(),
                company: Some("Acme, Inc.".into()),
                email: None,
                notes: None,
            },
        );
        let res = dispatch(
            &mut engine,
            Command::ExportCsv {
                entity: "clients".into(),
            },
        );
        let csv = res["data"]["csv"].as_str().unwrap_or("");
        assert!(csv.contains("\"Doe, \"\"Jane\"\"\""));
        assert!(csv.contains("\"Acme, Inc.\""));
    }

    #[test]
    fn command_json_roundtrip_all_new_variants() {
        let cmds = vec![
            Command::DeleteClient { id: "c1".into() },
            Command::SendInvoice { id: "i1".into() },
            Command::DeleteExpense { id: "e1".into() },
            Command::CompleteContract { id: "k1".into() },
            Command::SearchAll { query: "q".into() },
            Command::ExportCsv {
                entity: "invoices".into(),
            },
        ];
        for c in cmds {
            let json = serde_json::to_string(&c);
            assert!(json.is_ok());
            if let Ok(s) = json {
                let back: Result<Command, _> = serde_json::from_str(&s);
                assert_eq!(back.ok(), Some(c));
            }
        }
    }

    #[test]
    fn db_roundtrip_persists_deletions_after_save() {
        let db_path = std::env::temp_dir().join(format!("smb_del_{}.db", Uuid::new_v4().simple()));
        if let Ok(mut eng) = SmbEngine::open_or_seed(&db_path) {
            let _ = dispatch(
                &mut eng,
                Command::DeleteExpense {
                    id: "exp_001".into(),
                },
            );
            assert!(eng.save_db(&db_path).is_ok());
        }
        if let Ok(eng) = SmbEngine::open_or_seed(&db_path) {
            assert!(!eng.ws.expenses.iter().any(|e| e.id == "exp_001"));
        }
        let _ = std::fs::remove_file(&db_path);
    }

    #[test]
    fn invoice_status_labels_match_expected() {
        assert_eq!(InvoiceStatus::Draft.label(), "Draft");
        assert_eq!(InvoiceStatus::Sent.label(), "Sent");
        assert_eq!(InvoiceStatus::Paid.label(), "Paid");
    }

    #[test]
    fn contract_status_labels_match_expected() {
        assert_eq!(ContractStatus::Draft.label(), "Draft");
        assert_eq!(ContractStatus::Active.label(), "Active");
        assert_eq!(ContractStatus::Completed.label(), "Completed");
    }

    #[test]
    fn task_priority_labels_match_expected() {
        assert_eq!(TaskPriority::Low.label(), "Low");
        assert_eq!(TaskPriority::Medium.label(), "Medium");
        assert_eq!(TaskPriority::High.label(), "High");
    }

    #[test]
    fn format_eur_large_value_formats_cleanly() {
        use crate::model::format_eur;
        assert_eq!(format_eur(12_345_678), "EUR 123456.78");
    }

    #[test]
    fn add_invoice_sets_default_due_date_and_draft_status() {
        let mut engine = SmbEngine::new_with_demo();
        let res = dispatch(
            &mut engine,
            Command::AddInvoice {
                id: Some("inv_def".into()),
                client_id: "cli_tuw".into(),
                title: "Default Due".into(),
                amount_cents: 1000,
                due_date: None,
                tax: None,
                net: None,
            },
        );
        assert_eq!(res["data"]["invoice"]["status"], "draft");
        assert_eq!(
            res["data"]["invoice"]["due_date"],
            days_from_today(DEFAULT_PAYMENT_DAYS)
        );
    }

    #[test]
    fn add_task_sets_default_project_and_medium_priority() {
        let mut engine = SmbEngine::new_with_demo();
        let res = dispatch(
            &mut engine,
            Command::AddTask {
                id: Some("tsk_def".into()),
                title: "Default Task".into(),
                project: None,
                priority: None,
            },
        );
        assert_eq!(res["data"]["task"]["project"], "General");
        assert_eq!(res["data"]["task"]["priority"], "medium");
        assert_eq!(res["data"]["task"]["done"], false);
    }

    #[test]
    fn delete_client_is_undoable() {
        let mut engine = SmbEngine::new_with_demo();
        let _ = dispatch(
            &mut engine,
            Command::AddClient {
                id: Some("cli_undo_del".into()),
                name: "Temp".into(),
                company: None,
                email: None,
                notes: None,
            },
        );
        let _ = dispatch(
            &mut engine,
            Command::DeleteClient {
                id: "cli_undo_del".into(),
            },
        );
        assert!(!engine.ws.clients.iter().any(|c| c.id == "cli_undo_del"));
        let _ = dispatch(&mut engine, Command::Undo);
        assert!(engine.ws.clients.iter().any(|c| c.id == "cli_undo_del"));
    }

    #[test]
    fn complete_contract_is_undoable() {
        let mut engine = SmbEngine::new_with_demo();
        let _ = dispatch(
            &mut engine,
            Command::CompleteContract {
                id: "ctr_001".into(),
            },
        );
        assert_eq!(
            engine
                .ws
                .contracts
                .iter()
                .find(|c| c.id == "ctr_001")
                .map(|c| c.status),
            Some(ContractStatus::Completed)
        );
        let _ = dispatch(&mut engine, Command::Undo);
        assert_eq!(
            engine
                .ws
                .contracts
                .iter()
                .find(|c| c.id == "ctr_001")
                .map(|c| c.status),
            Some(ContractStatus::Active)
        );
    }

    #[test]
    fn status_reports_all_five_pillar_counts() {
        let mut engine = SmbEngine::new_with_demo();
        let res = dispatch(&mut engine, Command::Status);
        assert_eq!(res["data"]["app"], "smbcraft");
        assert_eq!(res["data"]["clients"], 3);
        assert_eq!(res["data"]["invoices"], 3);
        assert_eq!(res["data"]["expenses"], 3);
        assert_eq!(res["data"]["contracts"], 2);
        assert_eq!(res["data"]["tasks"], 3);
    }

    #[test]
    fn accounts_add_and_adjust_balance_updates_summary() {
        let mut engine = SmbEngine::new_with_demo();
        let before = engine.compute_summary().total_cash_cents;
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddAccount {
                    id: Some("acc_new".into()),
                    name: "Savings".into(),
                    institution: Some("N26".into()),
                    balance_cents: 100_000,
                }
            )["ok"],
            true
        );
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AdjustAccountBalance {
                    id: "acc_new".into(),
                    delta_cents: 25_000,
                }
            )["ok"],
            true
        );
        assert_eq!(engine.compute_summary().total_cash_cents, before + 125_000);
    }

    #[test]
    fn assets_add_and_delete_updates_summary() {
        let mut engine = SmbEngine::new_with_demo();
        let before = engine.compute_summary().total_asset_value_cents;
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddAsset {
                    id: Some("ast_new".into()),
                    name: "Oscilloscope".into(),
                    category: Some("Lab".into()),
                    serial: Some("OSC-1".into()),
                    value_cents: 50_000,
                    assigned_to: None,
                }
            )["ok"],
            true
        );
        assert_eq!(
            engine.compute_summary().total_asset_value_cents,
            before + 50_000
        );
        assert_eq!(
            dispatch(
                &mut engine,
                Command::DeleteAsset {
                    id: "ast_new".into()
                }
            )["ok"],
            true
        );
        assert_eq!(engine.compute_summary().total_asset_value_cents, before);
    }

    #[test]
    fn team_members_add_and_toggle_active() {
        let mut engine = SmbEngine::new_with_demo();
        let before = engine.compute_summary().active_member_count;
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddMember {
                    id: Some("mem_new".into()),
                    name: "Ada".into(),
                    role: Some("Rust Dev".into()),
                    hourly_rate_cents: 11_000,
                }
            )["ok"],
            true
        );
        assert_eq!(engine.compute_summary().active_member_count, before + 1);
        assert_eq!(
            dispatch(
                &mut engine,
                Command::ToggleMemberActive {
                    id: "mem_new".into()
                }
            )["data"]["member"]["active"],
            false
        );
        assert_eq!(engine.compute_summary().active_member_count, before);
    }

    #[test]
    fn wiki_add_and_delete_works() {
        let mut engine = SmbEngine::new_with_demo();
        let before = engine.compute_summary().wiki_page_count;
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddWikiPage {
                    id: Some("wik_new".into()),
                    title: "Release SOP".into(),
                    category: Some("Ops".into()),
                    body: "Run xtask ci".into(),
                }
            )["ok"],
            true
        );
        assert_eq!(engine.compute_summary().wiki_page_count, before + 1);
        assert_eq!(
            dispatch(
                &mut engine,
                Command::DeleteWikiPage {
                    id: "wik_new".into()
                }
            )["ok"],
            true
        );
        assert_eq!(engine.compute_summary().wiki_page_count, before);
    }

    #[test]
    fn products_add_and_adjust_stock_clamps_at_zero() {
        let mut engine = SmbEngine::new_with_demo();
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddProduct {
                    id: Some("prd_new".into()),
                    sku: "SKU-99".into(),
                    name: "Sensor".into(),
                    unit_price_cents: 4500,
                    stock_qty: 5,
                }
            )["ok"],
            true
        );
        let res = dispatch(
            &mut engine,
            Command::AdjustStock {
                id: "prd_new".into(),
                delta_qty: -20,
            },
        );
        assert_eq!(res["data"]["product"]["stock_qty"], 0);
    }

    #[test]
    fn export_csv_supports_all_new_pillars() {
        let mut engine = SmbEngine::new_with_demo();
        for ent in ["accounts", "assets", "members", "wiki", "products"] {
            let res = dispatch(&mut engine, Command::ExportCsv { entity: ent.into() });
            assert_eq!(res["ok"], true);
            assert!(!res["data"]["csv"].as_str().unwrap_or("").is_empty());
        }
    }

    #[test]
    fn sqlite_roundtrip_persists_folded_in_pillars() {
        let db_path = std::env::temp_dir().join(format!("smb_fold_{}.db", Uuid::new_v4().simple()));
        if let Ok(mut eng) = SmbEngine::open_or_seed(&db_path) {
            let _ = dispatch(
                &mut eng,
                Command::AddAccount {
                    id: Some("acc_p".into()),
                    name: "Persisted Acc".into(),
                    institution: None,
                    balance_cents: 99_000,
                },
            );
            let _ = dispatch(
                &mut eng,
                Command::AddProduct {
                    id: Some("prd_p".into()),
                    sku: "P-1".into(),
                    name: "Persisted SKU".into(),
                    unit_price_cents: 1000,
                    stock_qty: 7,
                },
            );
            assert!(eng.save_db(&db_path).is_ok());
        }
        if let Ok(eng) = SmbEngine::open_or_seed(&db_path) {
            assert!(eng.ws.accounts.iter().any(|a| a.id == "acc_p"));
            assert!(eng.ws.products.iter().any(|p| p.id == "prd_p"));
        }
        let _ = std::fs::remove_file(&db_path);
    }

    #[test]
    fn executive_cockpit_computes_runway_and_risks() {
        let mut engine = SmbEngine::new_with_demo();
        let res = dispatch(&mut engine, Command::ExecutiveCockpit);
        assert_eq!(res["ok"], true);
        // The demo's sent invoice is one; its draft no longer counts.
        let risks = res["data"]["risks"].as_array().map_or(0, Vec::len);
        assert!(risks >= 1, "{res}");
        assert_eq!(res["data"]["open_risks"].as_u64(), Some(risks as u64));
        assert!(res["data"]["briefing"]
            .as_str()
            .unwrap_or("")
            .contains("CEO Briefing"));
    }

    #[test]
    fn executive_cockpit_reports_infinite_runway_when_zero_burn() {
        let mut engine = SmbEngine::new_with_demo();
        engine.ws.expenses.clear();
        let res = dispatch(&mut engine, Command::ExecutiveCockpit);
        assert_eq!(res["data"]["runway_label"], "Infinite (zero burn)");
    }

    #[test]
    fn a_duplicate_id_is_refused_and_the_workspace_still_saves() {
        let mut e = SmbEngine::new_with_demo();
        let client_id = e.ws.clients[0].id.clone();
        let adds = [
            json!({"command": "add_client", "id": client_id, "name": "X"}),
            json!({"command": "add_invoice", "id": e.ws.invoices[0].id, "client_id": client_id, "title": "X", "amount_cents": 1}),
            json!({"command": "add_expense", "id": e.ws.expenses[0].id, "vendor": "X", "category": "", "amount_cents": 1}),
            json!({"command": "add_contract", "id": e.ws.contracts[0].id, "client_id": client_id, "title": "X", "value_cents": 1}),
            json!({"command": "add_task", "id": e.ws.tasks[0].id, "title": "X"}),
            json!({"command": "add_account", "id": e.ws.accounts[0].id, "name": "X", "balance_cents": 0}),
            json!({"command": "add_asset", "id": e.ws.assets[0].id, "name": "X", "value_cents": 0}),
            json!({"command": "add_member", "id": e.ws.members[0].id, "name": "X", "hourly_rate_cents": 0}),
            json!({"command": "add_wiki_page", "id": e.ws.wiki_pages[0].id, "title": "X", "body": ""}),
            json!({"command": "add_product", "id": e.ws.products[0].id, "sku": "X", "name": "X", "unit_price_cents": 0, "stock_qty": 0}),
        ];
        for add in adds {
            let cmd: Result<Command, _> = serde_json::from_value(add.clone());
            assert!(cmd.is_ok(), "{add}: {:?}", cmd.err());
            if let Ok(cmd) = cmd {
                assert_eq!(dispatch(&mut e, cmd)["ok"], false, "accepted {add}");
            }
        }
        let path = std::env::temp_dir().join(format!("smbcraft_dup_{}.db", Uuid::new_v4()));
        let saved = e.save_db(&path);
        let _ = std::fs::remove_file(&path);
        assert!(saved.is_ok(), "{saved:?}");
    }

    #[test]
    fn runway_uses_recent_monthly_spending_not_the_all_time_total() {
        let mut e = SmbEngine::new_with_demo();
        e.set_today(chrono::NaiveDate::from_ymd_opt(2026, 12, 22));
        let mut one = e.ws.expenses[0].clone();
        one.amount_cents = 100_000;
        // Two years at 1000 a month.
        e.ws.expenses = (0..24)
            .map(|i| {
                let mut x = one.clone();
                x.id = format!("exp_{i}");
                x.date = (e.today() - chrono::Duration::days(1 + 30 * i)).to_string();
                x
            })
            .collect();
        let s = e.compute_summary();
        assert_eq!(s.total_expenses_cents, 2_400_000);
        assert_eq!(s.monthly_burn_cents, 100_000);
        let months = s.total_cash_cents as f64 / 100_000.0;
        assert_eq!(
            e.compute_cockpit()["runway_label"],
            format!("{months:.1} months")
        );
    }

    #[test]
    fn executive_cockpit_flags_low_stock_sku() {
        let mut engine = SmbEngine::new_with_demo();
        let _ = dispatch(
            &mut engine,
            Command::AddProduct {
                id: Some("prd_low".into()),
                sku: "LOW-1".into(),
                name: "Critical Part".into(),
                unit_price_cents: 1000,
                stock_qty: 2,
            },
        );
        let res = dispatch(&mut engine, Command::ExecutiveCockpit);
        let risks = res["data"]["risks"].as_array().cloned().unwrap_or_default();
        assert!(risks
            .iter()
            .any(|r| r.as_str().unwrap_or("").contains("LOW-1")));
    }

    #[test]
    fn save_snapshot_appends_note_and_persists_in_sqlite() {
        let db_path = std::env::temp_dir().join(format!("smb_snp_{}.db", Uuid::new_v4().simple()));
        if let Ok(mut eng) = SmbEngine::open_or_seed(&db_path) {
            let res = dispatch(
                &mut eng,
                Command::SaveSnapshot {
                    note: Some("Q4 board review".into()),
                },
            );
            assert_eq!(res["ok"], true);
            assert!(res["data"]["snapshot"]["briefing"]
                .as_str()
                .unwrap_or("")
                .contains("Q4 board review"));
            assert!(eng.save_db(&db_path).is_ok());
        }
        if let Ok(eng) = SmbEngine::open_or_seed(&db_path) {
            assert_eq!(eng.ws.snapshots.len(), 2);
        }
        let _ = std::fs::remove_file(&db_path);
    }

    #[test]
    fn list_snapshots_returns_seed_snapshot() {
        let mut engine = SmbEngine::new_with_demo();
        let res = dispatch(&mut engine, Command::ListSnapshots);
        assert_eq!(res["ok"], true);
        assert_eq!(res["data"]["snapshots"].as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn save_snapshot_is_undoable() {
        let mut engine = SmbEngine::new_with_demo();
        let _ = dispatch(&mut engine, Command::SaveSnapshot { note: None });
        assert_eq!(engine.ws.snapshots.len(), 2);
        let _ = dispatch(&mut engine, Command::Undo);
        assert_eq!(engine.ws.snapshots.len(), 1);
    }

    #[test]
    fn rbac_stockroom_cannot_access_ceo_finance_or_hr() {
        let mut engine = SmbEngine::new_with_demo();
        engine.set_role(Role::Stockroom);

        for blocked in [
            Command::ExecutiveCockpit,
            Command::SaveSnapshot { note: None },
            Command::ListSnapshots,
            Command::Summary,
            Command::ListInvoices,
            Command::ListExpenses,
            Command::ListAccounts,
            Command::ListContracts,
            Command::ListClients,
            Command::ListMembers,
            Command::ResetDemoSeed,
            Command::ExportCsv {
                entity: "invoices".into(),
            },
        ] {
            let res = dispatch(&mut engine, blocked);
            assert_eq!(res["ok"], false);
            assert!(res["error"]
                .as_str()
                .unwrap_or("")
                .contains("Access denied"));
        }
    }

    #[test]
    fn rbac_stockroom_can_access_catalog_assets_tasks_and_wiki() {
        let mut engine = SmbEngine::new_with_demo();
        engine.set_role(Role::Stockroom);

        assert_eq!(dispatch(&mut engine, Command::ListProducts)["ok"], true);
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AdjustStock {
                    id: "prd_kit".into(),
                    delta_qty: 3
                }
            )["ok"],
            true
        );
        assert_eq!(dispatch(&mut engine, Command::ListAssets)["ok"], true);
        assert_eq!(dispatch(&mut engine, Command::ListTasks)["ok"], true);
        assert_eq!(dispatch(&mut engine, Command::ListWikiPages)["ok"], true);
        assert_eq!(
            dispatch(
                &mut engine,
                Command::ExportCsv {
                    entity: "products".into()
                }
            )["ok"],
            true
        );
    }

    #[test]
    fn rbac_stockroom_search_redacts_finance_and_clients() {
        let mut engine = SmbEngine::new_with_demo();
        engine.set_role(Role::Stockroom);
        let res = dispatch(
            &mut engine,
            Command::SearchAll {
                query: "wien".into(),
            },
        );
        assert_eq!(res["ok"], true);
        assert_eq!(res["data"]["clients"].as_array().map(Vec::len), Some(0));
        assert_eq!(res["data"]["invoices"].as_array().map(Vec::len), Some(0));
        assert_eq!(res["data"]["expenses"].as_array().map(Vec::len), Some(0));
    }

    #[test]
    fn rbac_finance_can_manage_invoices_but_not_ceo_cockpit() {
        let mut engine = SmbEngine::new_with_demo();
        engine.set_role(Role::Finance);
        assert_eq!(dispatch(&mut engine, Command::Summary)["ok"], true);
        assert_eq!(dispatch(&mut engine, Command::ListInvoices)["ok"], true);
        assert_eq!(
            dispatch(&mut engine, Command::ExecutiveCockpit)["ok"],
            false
        );
        assert_eq!(
            dispatch(&mut engine, Command::SaveSnapshot { note: None })["ok"],
            false
        );
    }

    #[test]
    fn rbac_viewer_is_strictly_read_only() {
        let mut engine = SmbEngine::new_with_demo();
        engine.set_role(Role::Viewer);
        assert_eq!(dispatch(&mut engine, Command::ListProducts)["ok"], true);
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AdjustStock {
                    id: "prd_kit".into(),
                    delta_qty: 1
                }
            )["ok"],
            false
        );
        assert_eq!(
            dispatch(
                &mut engine,
                Command::AddTask {
                    id: None,
                    title: "Nope".into(),
                    project: None,
                    priority: None
                }
            )["ok"],
            false
        );
    }

    #[test]
    fn onboard_employee_creates_member_tasks_and_assigns_asset() {
        let mut engine = SmbEngine::new_with_demo();
        let tasks_before = engine.ws.tasks.len();
        let res = dispatch(
            &mut engine,
            Command::OnboardEmployee {
                name: "Lukas".into(),
                role_title: "Warehouse Lead".into(),
                department: Some("Logistics".into()),
                email: Some("lukas@studio.example".into()),
                hourly_rate_cents: 4500,
                rbac_role: Role::Stockroom,
                assign_asset_id: Some("ast_yahboom".into()),
            },
        );
        assert_eq!(res["ok"], true);
        let mid = res["data"]["member"]["id"]
            .as_str()
            .unwrap_or("")
            .to_string();
        assert_eq!(engine.ws.tasks.len(), tasks_before + 2);
        assert_eq!(
            engine
                .ws
                .assets
                .iter()
                .find(|a| a.id == "ast_yahboom")
                .map(|a| a.assigned_to.as_str()),
            Some("Lukas")
        );

        let tog = dispatch(
            &mut engine,
            Command::ToggleOnboardingStep {
                member_id: mid.clone(),
                step_index: 0,
            },
        );
        assert_eq!(tog["ok"], true);
        assert_eq!(tog["data"]["member"]["onboarding_steps"][0]["done"], true);

        let upd = dispatch(
            &mut engine,
            Command::UpdateMember {
                id: mid,
                role: Some("Senior Warehouse Lead".into()),
                department: None,
                email: None,
                hourly_rate_cents: Some(5000),
                cost_rate_cents: Some(3000),
                rbac_role: None,
                notes: Some("Forklift certified".into()),
            },
        );
        assert_eq!(upd["ok"], true);
        assert_eq!(upd["data"]["member"]["hourly_rate_cents"], 5000);
    }
}
