use crate::auth::Role;
use serde::{Deserialize, Serialize};

/// Jurisdiction and currency live in `craft_biz::founding`, shared with
/// SetupCraft (folded 2026-12-16); same serde names as before.
pub use craft_biz::founding::{CurrencyCode, Jurisdiction};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum InvoiceStatus {
    #[default]
    Draft,
    Sent,
    Paid,
}

impl InvoiceStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Draft => "Draft",
            Self::Sent => "Sent",
            Self::Paid => "Paid",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "sent" => Self::Sent,
            "paid" => Self::Paid,
            _ => Self::Draft,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ContractStatus {
    #[default]
    Draft,
    Active,
    Completed,
}

impl ContractStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Draft => "Draft",
            Self::Active => "Active",
            Self::Completed => "Completed",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "active" => Self::Active,
            "completed" => Self::Completed,
            _ => Self::Draft,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TaskPriority {
    Low,
    #[default]
    Medium,
    High,
}

impl TaskPriority {
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "low" => Self::Low,
            "high" => Self::High,
            _ => Self::Medium,
        }
    }
}

/// A client's postal address and VAT id, as an invoice must print them.
/// Empty until set (`set_client_address`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClientAddress {
    pub street: String,
    pub postcode: String,
    pub city: String,
    /// Two-letter country code, upper case.
    pub country: String,
    /// VAT id (UID), needed for reverse charge and intra-EU supplies.
    pub uid: String,
}

impl ClientAddress {
    /// Street, postcode, city and country are all there.
    pub fn is_complete(&self) -> bool {
        ![&self.street, &self.postcode, &self.city, &self.country]
            .iter()
            .any(|s| s.trim().is_empty())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Client {
    pub id: String,
    pub name: String,
    pub company: String,
    pub email: String,
    pub notes: String,
    #[serde(default)]
    pub address: ClientAddress,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invoice {
    pub id: String,
    pub client_id: String,
    pub title: String,
    pub amount_cents: i64,
    pub currency: String,
    pub status: InvoiceStatus,
    pub due_date: String,
    /// Payment reminders recorded so far (the dunning level).
    #[serde(default)]
    pub reminder_count: u32,
    /// Date of the last recorded reminder, YYYY-MM-DD or empty.
    #[serde(default)]
    pub last_reminder: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Expense {
    pub id: String,
    pub vendor: String,
    pub category: String,
    pub amount_cents: i64,
    pub currency: String,
    pub date: String,
    pub deductible: bool,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contract {
    pub id: String,
    pub client_id: String,
    pub title: String,
    pub value_cents: i64,
    pub currency: String,
    pub status: ContractStatus,
    pub renewal_date: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskItem {
    pub id: String,
    pub title: String,
    pub project: String,
    pub priority: TaskPriority,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub institution: String,
    pub currency: String,
    pub balance_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub id: String,
    pub name: String,
    pub category: String,
    pub serial: String,
    pub value_cents: i64,
    pub assigned_to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingStep {
    pub label: String,
    pub done: bool,
}

pub fn default_onboarding_steps(all_done: bool) -> Vec<OnboardingStep> {
    [
        "Signed contract & NDA",
        "Assigned workstation / hardware",
        "Provisioned SMBCraft access role",
        "Completed SOP & Wiki briefing",
        "First-week check-in",
    ]
    .into_iter()
    .map(|s| OnboardingStep {
        label: s.into(),
        done: all_done,
    })
    .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamMember {
    pub id: String,
    pub name: String,
    pub role: String,
    pub hourly_rate_cents: i64,
    /// What an hour costs the business (wage, overhead); 0 = not set, and
    /// cost then falls back to the billing rate.
    #[serde(default)]
    pub cost_rate_cents: i64,
    pub active: bool,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub department: String,
    #[serde(default)]
    pub start_date: String,
    #[serde(default)]
    pub rbac_role: Role,
    #[serde(default)]
    pub onboarding_steps: Vec<OnboardingStep>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WikiPage {
    pub id: String,
    pub title: String,
    pub category: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductItem {
    pub id: String,
    pub sku: String,
    pub name: String,
    pub unit_price_cents: i64,
    pub stock_qty: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutiveSnapshot {
    pub id: String,
    pub created_at: String,
    pub cash_cents: i64,
    pub burn_cents: i64,
    pub runway_label: String,
    pub open_risks: usize,
    pub briefing: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerSummary {
    pub paid_revenue_cents: i64,
    pub outstanding_cents: i64,
    pub total_expenses_cents: i64,
    /// Average spending per month over the last 90 days
    /// ([`crate::insights::monthly_burn`]); runway is cash divided by this.
    #[serde(default)]
    pub monthly_burn_cents: i64,
    pub deductible_expenses_cents: i64,
    pub net_cashflow_cents: i64,
    pub active_contract_value_cents: i64,
    pub total_cash_cents: i64,
    pub total_asset_value_cents: i64,
    pub client_count: usize,
    pub invoice_count: usize,
    pub expense_count: usize,
    pub contract_count: usize,
    pub open_task_count: usize,
    pub active_member_count: usize,
    pub wiki_page_count: usize,
    pub product_count: usize,
    /// Linked crafts that could not be read: the figures above leave their
    /// records out and must not be shown as complete.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unreadable: Vec<UnreadableCraft>,
}

impl LedgerSummary {
    /// One of these crafts could not be read.
    pub fn lacks(&self, crafts: &[&str]) -> bool {
        self.unreadable
            .iter()
            .any(|u| crafts.contains(&u.craft.as_str()))
    }
}

/// An embedded craft whose database is there but cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnreadableCraft {
    /// Its name, e.g. BillCraft.
    pub craft: String,
    pub reason: String,
}

/// Reminders sent for one BillCraft invoice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BillReminder {
    pub invoice_id: String,
    pub count: u32,
    /// YYYY-MM-DD of the latest reminder.
    pub last: String,
}

/// Time a team member spent, optionally on a contract or for a client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeEntry {
    pub id: String,
    pub member_id: String,
    /// YYYY-MM-DD
    pub date: String,
    pub minutes: i64,
    #[serde(default)]
    pub contract_id: String,
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub project: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub billable: bool,
    /// Invoice this time was billed on; empty while unbilled.
    #[serde(default)]
    pub invoice_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareholderGrant {
    pub id: String,
    pub name: String,
    pub role: String,
    pub shares: u64,
    pub vesting_months: u32,
    pub cliff_months: u32,
    pub start_date: String,
    pub paid_in_cents: i64,
    #[serde(default)]
    pub eighty_three_b_filed: bool,
}

impl ShareholderGrant {
    /// Whole completed months between `start_date` (`YYYY-MM-DD`) and `as_of`.
    pub fn months_elapsed(&self, as_of: chrono::NaiveDate) -> u32 {
        let Ok(start) = chrono::NaiveDate::parse_from_str(self.start_date.trim(), "%Y-%m-%d")
        else {
            return 0;
        };
        if as_of <= start {
            return 0;
        }
        use chrono::Datelike;
        let mut months =
            (as_of.year() - start.year()) * 12 + (as_of.month() as i32 - start.month() as i32);
        if as_of.day() < start.day() {
            months -= 1;
        }
        months.max(0) as u32
    }

    /// Vested shares at `as_of` respecting the cliff and monthly schedule.
    pub fn vested_shares(&self, as_of: chrono::NaiveDate) -> u64 {
        if self.vesting_months == 0 {
            return self.shares;
        }
        let elapsed = self.months_elapsed(as_of);
        if elapsed < self.cliff_months {
            return 0;
        }
        if elapsed >= self.vesting_months {
            return self.shares;
        }
        self.shares.saturating_mul(elapsed as u64) / (self.vesting_months as u64)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmbWorkspace {
    pub title: String,
    pub clients: Vec<Client>,
    pub invoices: Vec<Invoice>,
    pub expenses: Vec<Expense>,
    pub contracts: Vec<Contract>,
    pub tasks: Vec<TaskItem>,
    #[serde(default)]
    pub accounts: Vec<Account>,
    #[serde(default)]
    pub assets: Vec<Asset>,
    #[serde(default)]
    pub members: Vec<TeamMember>,
    #[serde(default)]
    pub wiki_pages: Vec<WikiPage>,
    #[serde(default)]
    pub products: Vec<ProductItem>,
    #[serde(default)]
    pub snapshots: Vec<ExecutiveSnapshot>,
    #[serde(default)]
    pub workflows: Vec<crate::workflows::Workflow>,
    #[serde(default)]
    pub workflow_runs: Vec<crate::workflows::WorkflowRun>,
    /// Bus events seen applied or rejected by the embedded crafts, and the
    /// events SMBCraft sent (newest last).
    #[serde(default)]
    pub shop_imports: Vec<crate::shopbus::ImportRecord>,
    /// Payment reminders for BillCraft invoices (BillCraft keeps no reminder
    /// count; the workflows that send reminders keep it here).
    #[serde(default)]
    pub bill_reminders: Vec<BillReminder>,
    #[serde(default)]
    pub time_entries: Vec<TimeEntry>,
    #[serde(default)]
    pub jurisdiction: Jurisdiction,
    #[serde(default)]
    pub currency: CurrencyCode,
    #[serde(default)]
    pub founding_checklist_done: Vec<String>,
    #[serde(default)]
    pub shareholders: Vec<ShareholderGrant>,
    /// These are the demo company's records, not the user's. Every screen
    /// that shows figures says so while this is set.
    #[serde(default)]
    pub demo: bool,
}

impl SmbWorkspace {
    /// Take the demo company's records out and drop the mark; does nothing
    /// without the mark. Records the user added stay, and so do the demo
    /// clients, contracts and people they refer to.
    pub(crate) fn drop_demo_records(&mut self) {
        if !self.demo {
            return;
        }
        let demo = seed_demo_workspace();
        self.time_entries
            .retain(|t| demo.time_entries.iter().all(|d| d.id != t.id));
        self.invoices
            .retain(|i| demo.invoices.iter().all(|d| d.id != i.id));
        let (times, invoices) = (&self.time_entries, &self.invoices);
        self.contracts.retain(|c| {
            demo.contracts.iter().all(|d| d.id != c.id)
                || times.iter().any(|t| t.contract_id == c.id)
        });
        let contracts = &self.contracts;
        self.clients.retain(|c| {
            demo.clients.iter().all(|d| d.id != c.id)
                || times.iter().any(|t| t.client_id == c.id)
                || invoices.iter().any(|i| i.client_id == c.id)
                || contracts.iter().any(|k| k.client_id == c.id)
        });
        self.members.retain(|m| {
            demo.members.iter().all(|d| d.id != m.id) || times.iter().any(|t| t.member_id == m.id)
        });
        self.expenses
            .retain(|e| demo.expenses.iter().all(|d| d.id != e.id));
        self.tasks
            .retain(|t| demo.tasks.iter().all(|d| d.id != t.id));
        self.accounts
            .retain(|a| demo.accounts.iter().all(|d| d.id != a.id));
        self.assets
            .retain(|a| demo.assets.iter().all(|d| d.id != a.id));
        self.wiki_pages
            .retain(|w| demo.wiki_pages.iter().all(|d| d.id != w.id));
        self.products
            .retain(|p| demo.products.iter().all(|d| d.id != p.id));
        // Every snapshot taken so far holds the demo's figures.
        self.snapshots.clear();
        self.demo = false;
    }
}

/// A company with no records: what a new database starts with. The empty
/// title marks a company that has not been named yet.
pub fn empty_workspace() -> SmbWorkspace {
    SmbWorkspace {
        title: String::new(),
        clients: Vec::new(),
        invoices: Vec::new(),
        expenses: Vec::new(),
        contracts: Vec::new(),
        tasks: Vec::new(),
        accounts: Vec::new(),
        assets: Vec::new(),
        members: Vec::new(),
        wiki_pages: Vec::new(),
        products: Vec::new(),
        snapshots: Vec::new(),
        workflows: Vec::new(),
        workflow_runs: Vec::new(),
        shop_imports: Vec::new(),
        bill_reminders: Vec::new(),
        time_entries: Vec::new(),
        jurisdiction: Jurisdiction::default(),
        currency: CurrencyCode::default(),
        founding_checklist_done: Vec::new(),
        shareholders: Vec::new(),
        demo: false,
    }
}

/// Title of the demo company; a database from before the `demo` flag that
/// carries it is recognised as the demo.
pub const DEMO_TITLE: &str = "Vienna Studio Backoffice";

pub fn format_money(cents: i64, currency: CurrencyCode) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.unsigned_abs();
    format!("{sign}{} {}.{:02}", currency.code(), abs / 100, abs % 100)
}

pub fn format_eur(cents: i64) -> String {
    format_money(cents, CurrencyCode::Eur)
}

pub fn seed_demo_workspace() -> SmbWorkspace {
    SmbWorkspace {
        title: DEMO_TITLE.into(),
        demo: true,
        clients: vec![
            Client {
                id: "cli_tuw".into(),
                name: "Prof. Lukas Weber".into(),
                company: "TU Wien Robotics Lab".into(),
                email: "weber@robotics.tuwien.example".into(),
                notes: "Boomy & SaschiRob workshop partner.".into(),
                address: ClientAddress::default(),
            },
            Client {
                id: "cli_happylab".into(),
                name: "Anna Gruber".into(),
                company: "Happylab Wien".into(),
                email: "anna@happylab.example".into(),
                notes: "Makerspace & CNC/laser prototyping.".into(),
                address: ClientAddress::default(),
            },
            Client {
                id: "cli_storytold".into(),
                name: "Brandon Thomas".into(),
                company: "Storytold / ArtCraft".into(),
                email: "beta@getartcraft.example".into(),
                notes: "Pure-Rust ArtCraft ecosystem partner.".into(),
                address: ClientAddress::default(),
            },
        ],
        invoices: vec![
            Invoice {
                id: "inv_2026_001".into(),
                client_id: "cli_tuw".into(),
                title: "ROS 2 Bridge & Hardware Integration".into(),
                amount_cents: 420_000,
                currency: "EUR".into(),
                status: InvoiceStatus::Paid,
                due_date: "2026-11-10".into(),
                reminder_count: 0,
                last_reminder: String::new(),
            },
            Invoice {
                id: "inv_2026_002".into(),
                client_id: "cli_storytold".into(),
                title: "ArtCraft Pure-Rust UI Audit".into(),
                amount_cents: 185_000,
                currency: "EUR".into(),
                status: InvoiceStatus::Sent,
                due_date: "2026-12-05".into(),
                reminder_count: 0,
                last_reminder: String::new(),
            },
            Invoice {
                id: "inv_2026_003".into(),
                client_id: "cli_happylab".into(),
                title: "Workshop Curriculum & CAD Kit".into(),
                amount_cents: 95_000,
                currency: "EUR".into(),
                status: InvoiceStatus::Draft,
                due_date: "2026-12-15".into(),
                reminder_count: 0,
                last_reminder: String::new(),
            },
        ],
        expenses: vec![
            Expense {
                id: "exp_001".into(),
                vendor: "Happylab Wien".into(),
                category: "Hardware & Fabrication".into(),
                amount_cents: 18_500,
                currency: "EUR".into(),
                date: "2026-11-04".into(),
                deductible: true,
                notes: "Aluminum chassis laser cut & standoffs".into(),
            },
            Expense {
                id: "exp_002".into(),
                vendor: "Hetzner Online".into(),
                category: "Infrastructure".into(),
                amount_cents: 4_900,
                currency: "EUR".into(),
                date: "2026-11-01".into(),
                deductible: true,
                notes: "Build & release mirror".into(),
            },
            Expense {
                id: "exp_003".into(),
                vendor: "WKO Wien".into(),
                category: "Compliance & Tax".into(),
                amount_cents: 32_000,
                currency: "EUR".into(),
                date: "2026-11-12".into(),
                deductible: true,
                notes: "Quarterly chamber & filing fees".into(),
            },
        ],
        contracts: vec![
            Contract {
                id: "ctr_001".into(),
                client_id: "cli_tuw".into(),
                title: "Annual Robotics Consulting Retainer".into(),
                value_cents: 1_200_000,
                currency: "EUR".into(),
                status: ContractStatus::Active,
                renewal_date: "2027-06-30".into(),
            },
            Contract {
                id: "ctr_002".into(),
                client_id: "cli_storytold".into(),
                title: "ArtCraft Community Beta Submission".into(),
                value_cents: 350_000,
                currency: "EUR".into(),
                status: ContractStatus::Active,
                renewal_date: "2027-01-31".into(),
            },
        ],
        tasks: vec![
            TaskItem {
                id: "tsk_001".into(),
                title: "Send Q4 VAT summary to tax advisor".into(),
                project: "Bookkeeping".into(),
                priority: TaskPriority::High,
                done: false,
            },
            TaskItem {
                id: "tsk_002".into(),
                title: "Follow up on inv_2026_002 payment".into(),
                project: "Billing".into(),
                priority: TaskPriority::Medium,
                done: false,
            },
            TaskItem {
                id: "tsk_003".into(),
                title: "Archive signed TU Wien SOW".into(),
                project: "Contracts".into(),
                priority: TaskPriority::Low,
                done: true,
            },
        ],
        accounts: vec![
            Account {
                id: "acc_erste".into(),
                name: "Operating Checking".into(),
                institution: "Erste Bank Wien".into(),
                currency: "EUR".into(),
                balance_cents: 1_845_000,
            },
            Account {
                id: "acc_tax".into(),
                name: "VAT & Tax Reserve".into(),
                institution: "Erste Bank Wien".into(),
                currency: "EUR".into(),
                balance_cents: 620_000,
            },
        ],
        assets: vec![
            Asset {
                id: "ast_goliath".into(),
                name: "Goliath Workstation (RTX 4090)".into(),
                category: "Compute".into(),
                serial: "GOL-2026-01".into(),
                value_cents: 380_000,
                assigned_to: "Sandra Schipal".into(),
            },
            Asset {
                id: "ast_yahboom".into(),
                name: "SaschiRob / Yahboom Rover".into(),
                category: "Robotics".into(),
                serial: "YAH-2026-07".into(),
                value_cents: 65_000,
                assigned_to: "Robotics Lab".into(),
            },
        ],
        members: vec![
            TeamMember {
                id: "mem_sandra".into(),
                name: "Sandra Schipal".into(),
                role: "Founder & Principal Architect".into(),
                hourly_rate_cents: 14_000,
                cost_rate_cents: 9_000,
                active: true,
                email: "sandra@vienna-studio.example".into(),
                department: "Executive".into(),
                start_date: "2024-01-01".into(),
                rbac_role: Role::Ceo,
                onboarding_steps: default_onboarding_steps(true),
                notes: "Principal architect and CEO.".into(),
            },
            TeamMember {
                id: "mem_steve".into(),
                name: "Steve".into(),
                role: "Strategy & Hardware Advisor".into(),
                hourly_rate_cents: 12_000,
                cost_rate_cents: 7_500,
                active: true,
                email: "steve@vienna-studio.example".into(),
                department: "Operations".into(),
                start_date: "2025-03-15".into(),
                rbac_role: Role::Ops,
                onboarding_steps: default_onboarding_steps(true),
                notes: "Hardware strategy & beta evaluation.".into(),
            },
        ],
        wiki_pages: vec![
            WikiPage {
                id: "wik_vat".into(),
                title: "Austrian Quarterly VAT Filing SOP".into(),
                category: "Finance".into(),
                body: "Export invoices and deductible expenses to CSV before the 15th of the following month.".into(),
            },
            WikiPage {
                id: "wik_onboard".into(),
                title: "New Client Intake Checklist".into(),
                category: "CRM".into(),
                body: "1. Add client in Clients. 2. Log signed SOW in Contracts. 3. Schedule kick-off task.".into(),
            },
        ],
        products: vec![
            ProductItem {
                id: "prd_kit".into(),
                sku: "ROB-KIT-01".into(),
                name: "Boomy ROS 2 Workshop Kit".into(),
                unit_price_cents: 29_900,
                stock_qty: 12,
            },
            ProductItem {
                id: "prd_audit".into(),
                sku: "SVC-AUD-01".into(),
                name: "Pure-Rust Architecture Audit (Day)".into(),
                unit_price_cents: 112_000,
                stock_qty: 99,
            },
        ],
        snapshots: vec![ExecutiveSnapshot {
            id: "snp_init".into(),
            created_at: "2026-11-22".into(),
            cash_cents: 2_465_000,
            burn_cents: 55_400,
            runway_label: "44.5 months".into(),
            open_risks: 2,
            briefing: "Initial baseline snapshot: cash EUR 24650.00, net cashflow EUR 3646.00."
                .into(),
        }],
        workflows: crate::workflows::demo_workflows(),
        workflow_runs: Vec::new(),
        shop_imports: Vec::new(),
        bill_reminders: Vec::new(),
        jurisdiction: Jurisdiction::Austria,
        currency: CurrencyCode::Eur,
        founding_checklist_done: Vec::new(),
        shareholders: Vec::new(),
        time_entries: [
            ("tim_001", "mem_sandra", "2026-11-17", 240, "ctr_001", "cli_tuw", "ROS 2 bridge debugging", true),
            ("tim_002", "mem_steve", "2026-11-18", 180, "ctr_002", "cli_storytold", "Beta evaluation", true),
            ("tim_003", "mem_sandra", "2026-11-19", 90, "", "", "VAT preparation", false),
            ("tim_004", "mem_sandra", "2026-11-20", 300, "ctr_002", "cli_storytold", "UI audit fixes", true),
            ("tim_005", "mem_steve", "2026-11-21", 120, "ctr_001", "cli_tuw", "Hardware sourcing", true),
        ]
        .into_iter()
        .map(|(id, member, date, minutes, contract, client, note, billable)| TimeEntry {
            id: id.into(),
            member_id: member.into(),
            date: date.into(),
            minutes,
            contract_id: contract.into(),
            client_id: client.into(),
            project: if contract.is_empty() { "Admin".into() } else { String::new() },
            note: note.into(),
            billable,
            invoice_id: String::new(),
        })
        .collect(),
    }
}
