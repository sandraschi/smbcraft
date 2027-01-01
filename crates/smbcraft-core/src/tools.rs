//! The MCP tool catalog: one definition per tool that drives the MCP
//! `tools/list` schema, the `smbcraft-mcp tools` reference, HELP.md and the
//! desktop Help page, so documentation cannot drift from the server.

use crate::auth::{Permission, Role};
use crate::model::TaskPriority;
use crate::Command;
use serde_json::{json, Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgKind {
    Str,
    Int,
    Bool,
    Object,
    StrList,
}

impl ArgKind {
    pub fn json_type(self) -> &'static str {
        match self {
            ArgKind::Str => "string",
            ArgKind::Int => "integer",
            ArgKind::Bool => "boolean",
            ArgKind::Object => "object",
            ArgKind::StrList => "array",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Arg {
    pub name: &'static str,
    pub kind: ArgKind,
    pub required: bool,
    pub help: &'static str,
    pub choices: &'static [&'static str],
    pub range: Option<(i64, i64)>,
}

const fn arg(name: &'static str, kind: ArgKind, required: bool, help: &'static str) -> Arg {
    Arg {
        name,
        kind,
        required,
        help,
        choices: &[],
        range: None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Overview,
    Sales,
    Money,
    Operations,
    People,
    Data,
    Workflows,
    Shop,
    Time,
}

impl Group {
    pub const ALL: [Group; 9] = [
        Group::Overview,
        Group::Sales,
        Group::Money,
        Group::Operations,
        Group::People,
        Group::Time,
        Group::Workflows,
        Group::Shop,
        Group::Data,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Group::Overview => "Overview & executive",
            Group::Sales => "Clients, invoices & contracts",
            Group::Money => "Expenses & accounts",
            Group::Operations => "Tasks, assets & catalog",
            Group::People => "Team & knowledge",
            Group::Data => "Search & export",
            Group::Workflows => "Workflows",
            Group::Shop => "Craft bus",
            Group::Time => "Timesheets",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Tool {
    pub name: &'static str,
    pub group: Group,
    pub description: &'static str,
    pub args: &'static [Arg],
    /// What the active role needs; `None` means every role may call it
    /// (export_csv checks per entity).
    pub permission: Option<Permission>,
    /// A further check the server makes at call time, in words.
    pub extra: Option<&'static str>,
    /// Changes data (and is persisted to the database).
    pub writes: bool,
    /// Example `arguments` object that works on the demo workspace.
    pub example: &'static str,
}

impl Tool {
    /// Roles allowed to call the tool.
    pub fn roles(&self) -> Vec<Role> {
        Role::all()
            .iter()
            .copied()
            .filter(|r| self.permission.is_none_or(|p| r.has(p)))
            .collect()
    }

    pub fn input_schema(&self) -> Value {
        let mut props = Map::new();
        for a in self.args {
            let mut p = Map::new();
            p.insert("type".into(), json!(a.kind.json_type()));
            p.insert("description".into(), json!(a.help));
            if !a.choices.is_empty() {
                p.insert("enum".into(), json!(a.choices));
            }
            if a.kind == ArgKind::StrList {
                p.insert("items".into(), json!({ "type": "string" }));
            }
            if let Some((lo, hi)) = a.range {
                p.insert("minimum".into(), json!(lo));
                p.insert("maximum".into(), json!(hi));
            }
            props.insert(a.name.into(), Value::Object(p));
        }
        let required: Vec<&str> = self
            .args
            .iter()
            .filter(|a| a.required)
            .map(|a| a.name)
            .collect();
        let mut schema = json!({ "type": "object", "properties": props });
        if !required.is_empty() {
            schema["required"] = json!(required);
        }
        schema
    }
}

use ArgKind::{Bool, Int, Object, Str, StrList};
use Permission as P;

const ID: Arg = arg(
    "id",
    Str,
    true,
    "Record id, as returned by the matching list tool.",
);

pub const TOOLS: &[Tool] = &[
    // Overview & executive
    Tool { name: "smb_status", group: Group::Overview, description: "Get SMBCraft workspace status and entity counts.", args: &[], permission: None, extra: None, writes: false, example: "{}" },
    Tool { name: "smb_summary", group: Group::Overview, description: "Compute P&L cashflow summary (paid revenue, outstanding, expenses, net, active contracts, open tasks).", args: &[], permission: Some(P::ViewDashboard), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_executive_cockpit", group: Group::Overview, description: "Compute CEO & CFO Executive Cockpit (treasury cash, burn, runway, open risks, and board briefing).", args: &[], permission: Some(P::ViewCockpit), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_insights", group: Group::Overview, description: "Dashboard insights: monthly cash flow (paid, due, expenses), receivables aging, expense/asset/contract rollups, value per client, cash trend and task/onboarding completion.", args: &[Arg { name: "months", kind: Int, required: false, help: "Months of monthly cash flow to return (default 6).", choices: &[], range: Some((1, 120)) }], permission: Some(P::ViewDashboard), extra: None, writes: false, example: r#"{"months": 6}"# },
    Tool { name: "smb_assistant_context", group: Group::Overview, description: "Plain-text business context for the active role (only sections the role may view), as SMBCraft's assistant sends it to a model.", args: &[], permission: None, extra: None, writes: false, example: "{}" },
    Tool { name: "smb_attention", group: Group::Overview, description: "What needs a person today, most pressing first and limited to the active role: short runway, overdue and unsent invoices, contracts about to renew or ended, high-priority tasks, low stock and waiting workflow runs; linked to the embedded crafts also working-time findings, leave requests, expense claims, accounts at risk and open tickets.", args: &[], permission: None, extra: None, writes: false, example: "{}" },
    Tool { name: "smb_backup_status", group: Group::Overview, description: "Whether the data is safe: where the two backup copies are, when each was last made and passed its restore test, and what is wrong. Read only; setup and restore are on the Backup page and in `smbcraft-mcp backup`.", args: &[], permission: Some(P::AdminReset), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_save_snapshot", group: Group::Overview, description: "Save a timestamped CEO executive snapshot to SQLite.", args: &[arg("note", Str, false, "Optional note stored with the snapshot.")], permission: Some(P::ManageSnapshots), extra: None, writes: true, example: r#"{"note": "Board review"}"# },
    Tool { name: "smb_list_snapshots", group: Group::Overview, description: "List all saved CEO executive snapshots in SMBCraft.", args: &[], permission: Some(P::ManageSnapshots), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_fleet_status", group: Group::Overview, description: "Read-only live KPIs and online status across all 15 embedded omnibus craft databases (BillCraft, SpendCraft, GainCraft, TaskCraft, DeskCraft, StockCraft, AssetCraft, TeamCraft, HireCraft, etc.).", args: &[arg("db_dir", Str, false, "Optional folder holding sibling craft *.db files (default per-user %LOCALAPPDATA%).")], permission: None, extra: Some("only crafts the role may view"), writes: false, example: "{}" },
    Tool { name: "smb_founding_guide", group: Group::Overview, description: "Company founding & legal-form orientation guides and step checklists for Solo (Einzelfirma / Sole Trader / LLC) or Startup with Mates in Austria (AT), UK, or US.", args: &[Arg { name: "country", kind: Str, required: false, help: "AT, UK, or US.", choices: &["AT", "UK", "US"], range: None }, Arg { name: "mode", kind: Str, required: false, help: "solo or mates.", choices: &["solo", "mates"], range: None }], permission: None, extra: None, writes: false, example: r#"{"country": "AT", "mode": "mates"}"# },
    Tool { name: "smb_founding_bootstrap", group: Group::Overview, description: "Configure SMBCraft jurisdiction/currency and seed founding checklist tasks, country playbook wiki pages, and an operating bank account for a new company.", args: &[arg("company_name", Str, true, "New company or trade name."), Arg { name: "country", kind: Str, required: true, help: "AT, UK, or US.", choices: &["AT", "UK", "US"], range: None }, Arg { name: "mode", kind: Str, required: true, help: "solo or mates.", choices: &["solo", "mates"], range: None }, arg("form_id", Str, true, "Legal form id from smb_founding_guide (e.g. at_epu, at_flexco, at_gmbh, uk_sole, uk_ltd, us_llc, us_multi_llc, us_de_ccorp).")], permission: Some(P::AdminReset), extra: None, writes: true, example: r#"{"company_name": "Joe Shmoe Labs", "country": "AT", "mode": "mates", "form_id": "at_flexco"}"# },
    Tool { name: "smb_setup_import", group: Group::Overview, description: "Import what SetupCraft sent over the craft-biz bus: company.founding from its founding desk (jurisdiction, currency, legal form, founding tasks and playbook, checklist ticks, cap table, one task per queued grant application) and company.onboarded from its wizard. Running it again adds nothing new.", args: &[arg("root", Str, false, "Bus folder (default CRAFT_BIZ_BUS, else %LOCALAPPDATA%\\craft-biz\\bus).")], permission: Some(P::AdminReset), extra: None, writes: true, example: "{}" },
    Tool { name: "smb_list_shareholders", group: Group::Overview, description: "List co-founder and shareholder equity grants, ownership %, cliff/vesting progress, and 83(b) status.", args: &[], permission: Some(P::ViewTeam), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_add_shareholder", group: Group::Overview, description: "Add a founder or shareholder equity grant with vesting schedule (default 48m, 12m cliff).", args: &[arg("name", Str, true, "Founder or shareholder full name."), arg("role", Str, false, "Role, e.g. CEO / Co-Founder."), arg("shares", Int, true, "Number of shares granted."), arg("vesting_months", Int, false, "Total vesting months (default 48, 0 = immediate)."), arg("cliff_months", Int, false, "Cliff months before first vesting (default 12)."), arg("paid_in_cents", Int, false, "Capital paid in cents."), arg("eighty_three_b_filed", Bool, false, "Whether IRS Section 83(b) election was filed (US C-Corp).")], permission: Some(P::AdminReset), extra: None, writes: true, example: r#"{"name": "Joe Shmoe", "role": "CEO", "shares": 5000000, "vesting_months": 48, "cliff_months": 12, "paid_in_cents": 250000}"# },
    Tool { name: "smb_remove_shareholder", group: Group::Overview, description: "Remove a shareholder grant from the cap table by id.", args: &[ID], permission: Some(P::AdminReset), extra: None, writes: true, example: r#"{"id": "sh_founder_1"}"# },
    // Clients, invoices & contracts
    Tool { name: "smb_list_clients", group: Group::Sales, description: "List all clients in SMBCraft.", args: &[], permission: Some(P::ViewClients), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_add_client", group: Group::Sales, description: "Add a client to SMBCraft.", args: &[arg("name", Str, true, "Contact name."), arg("company", Str, false, "Company name."), arg("email", Str, false, "Contact email."), arg("notes", Str, false, "Free-text notes.")], permission: Some(P::EditClients), extra: None, writes: true, example: r#"{"name": "Ada Lovelace", "company": "Analytical Engines", "email": "ada@example.com"}"# },
    Tool { name: "smb_delete_client", group: Group::Sales, description: "Delete an unreferenced client by id (fails while invoices or contracts point at it).", args: &[ID], permission: Some(P::EditClients), extra: None, writes: true, example: r#"{"id": "cli_example"}"# },
    Tool { name: "smb_set_client_address", group: Group::Sales, description: "Set a client's postal address and VAT id, as invoices print them. New invoices for the client carry it, and a draft without an address gets it when it is sent.", args: &[ID, arg("street", Str, true, "Street and number."), arg("postcode", Str, true, "Postcode."), arg("city", Str, true, "City."), arg("country", Str, true, "Two-letter country code, e.g. AT or DE."), arg("uid", Str, false, "The client's VAT id; needed for reverse charge and intra-EU invoices.")], permission: Some(P::EditClients), extra: None, writes: true, example: r#"{"id": "cli_example", "street": "Beispielgasse 1", "postcode": "1010", "city": "Wien", "country": "AT"}"# },
    Tool { name: "smb_company_details", group: Group::Sales, description: "Your company as invoices print it (name, address, VAT id, bank account, legal form, register data, small-business status) and the list of what is still missing before an invoice can be issued. Kept in BillCraft; only for companies that use it.", args: &[], permission: Some(P::ViewInvoices), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_set_company_details", group: Group::Sales, description: "Change the named fields of your company as invoices print it; fields left out stay as they are. Returns the details and what is still missing. Kept in BillCraft; only for companies that use it.", args: &[arg("name", Str, false, "Company name."), arg("street", Str, false, "Street and number."), arg("postcode", Str, false, "Postcode."), arg("city", Str, false, "City."), arg("country", Str, false, "Two-letter country code."), arg("uid", Str, false, "Your VAT id (ATU...)."), arg("email", Str, false, "Contact email printed on invoices."), arg("iban", Str, false, "Bank account for payments."), arg("legal_form", Str, false, "For example GmbH, FlexCo, e.U., Einzelunternehmen."), arg("seat", Str, false, "Registered seat."), arg("register_number", Str, false, "Company register number (FN)."), arg("register_court", Str, false, "Company register court."), arg("small_business", Bool, false, "Exempt small business: no VAT on invoices.")], permission: Some(P::AdminReset), extra: None, writes: true, example: r#"{"street": "Beispielgasse 1", "postcode": "1010", "city": "Wien", "country": "AT", "uid": "ATU00000000"}"# },
    Tool { name: "smb_list_invoices", group: Group::Sales, description: "List the invoices: BillCraft's when SMBCraft runs linked to the embedded crafts (amount = gross, issued and overdue shown as Sent, canceled left out), otherwise SMBCraft's own.", args: &[], permission: Some(P::ViewInvoices), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_add_invoice", group: Group::Sales, description: "Create a Draft invoice for a client_id. Linked to the embedded crafts it is created in BillCraft (id INV-SMB-<date>-<code>, one line; amount_cents is the total the client pays unless net is true; tax defaults to 20 %, or to none for an exempt small business; reverse_charge and intra_eu need the client's VAT id from smb_set_client_address; the client's stored address is put on the invoice); otherwise in SMBCraft, where tax and net are refused.", args: &[arg("client_id", Str, true, "Client id from smb_list_clients."), arg("title", Str, true, "Invoice title."), arg("amount_cents", Int, true, "Amount in euro cents (150000 = EUR 1500.00)."), arg("due_date", Str, false, "Due date as YYYY-MM-DD (default 30 days from today)."), Arg { name: "tax", kind: Str, required: false, help: "VAT treatment: a rate in percent, or reverse_charge (service to a business abroad), intra_eu (goods to a business in another EU country), export (goods to a third country).", choices: crate::billing::InvoiceTax::CHOICES, range: None }, arg("net", Bool, false, "amount_cents is the net amount (default false: the total paid).")], permission: Some(P::EditInvoices), extra: None, writes: true, example: r#"{"client_id": "cli_tuw", "title": "Sprint 2", "amount_cents": 150000, "due_date": "2026-12-31"}"# },
    Tool { name: "smb_send_invoice", group: Group::Sales, description: "Send a Draft invoice. Linked to the embedded crafts this issues it in BillCraft (retention date stamped, GainCraft notified).", args: &[ID], permission: Some(P::EditInvoices), extra: None, writes: true, example: r#"{"id": "inv_2026_003"}"# },
    Tool { name: "smb_mark_invoice_paid", group: Group::Sales, description: "Mark an invoice as Paid by id. Linked to the embedded crafts this marks the BillCraft invoice paid (issuing a draft first) and notifies GainCraft.", args: &[ID], permission: Some(P::EditInvoices), extra: None, writes: true, example: r#"{"id": "inv_2026_002"}"# },
    Tool { name: "smb_record_reminder", group: Group::Sales, description: "Record a payment reminder for a Sent invoice (or an issued or overdue BillCraft invoice when linked): raises its reminder level and dates it today.", args: &[ID], permission: Some(P::EditInvoices), extra: None, writes: true, example: r#"{"id": "inv_2026_002"}"# },
    Tool { name: "smb_list_contracts", group: Group::Sales, description: "List contracts: ContractCraft's contracts in SMBCraft's shape (ids C-<year>-<n>; draft, under review and pending signature show as draft, executed as active, terminated and expired as completed, cancelled left out; value is the annual value; renewal_date is the current term end) when SMBCraft runs linked to the embedded crafts, otherwise SMBCraft's own contracts.", args: &[], permission: Some(P::ViewContracts), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_add_contract", group: Group::Sales, description: "Create a contract for a client_id (value in cents). Unlinked it is active at once. Linked to the embedded crafts it becomes a ContractCraft draft (client as counterparty, value as annual value, fixed term from today to renewal_date) with placeholder text, to be reviewed, sealed and executed in ContractCraft; ContractCraft numbers it.", args: &[arg("client_id", Str, true, "Client id from smb_list_clients."), arg("title", Str, true, "Contract title."), arg("value_cents", Int, true, "Contract value in euro cents (annual value in ContractCraft)."), arg("renewal_date", Str, false, "Term end or renewal date, YYYY-MM-DD.")], permission: Some(P::EditContracts), extra: None, writes: true, example: r#"{"client_id": "cli_storytold", "title": "Support retainer 2027", "value_cents": 600000}"# },
    Tool { name: "smb_complete_contract", group: Group::Sales, description: "Mark an active contract as completed. Linked to the embedded crafts this moves an executed ContractCraft contract to expired; drafts are refused (finish or cancel them in ContractCraft).", args: &[ID], permission: Some(P::EditContracts), extra: None, writes: true, example: r#"{"id": "ctr_002"}"# },
    // Expenses & accounts
    Tool { name: "smb_list_expenses", group: Group::Money, description: "List expenses: BuchCraft's booked expense lines and SMBCraft's open draft bookings (net of input VAT; ids BK-<entry>-<account> and BD-<draft>) when SMBCraft runs linked to the embedded crafts, otherwise SMBCraft's own expenses.", args: &[], permission: Some(P::ViewExpenses), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_add_expense", group: Group::Money, description: "Log a paid vendor bill (amount_cents is the gross amount paid). Linked to the embedded crafts it becomes a BuchCraft draft booking for the bookkeeper to approve: purchase-invoice book, EKR expense account from the category (category_matched says whether a keyword matched), input VAT split off when deductible, against the bank account. Without tax the key is chosen and tax_why says how: the account's usual key for an Austrian vendor (travel: 10 %), reverse charge for a service from abroad, intra-EU acquisition for goods from another EU country, none for goods from a third country. Unlinked, tax and vendor_country are refused.", args: &[arg("vendor", Str, true, "Who was paid."), arg("category", Str, true, "Category, e.g. Infrastructure, Travel or Compliance & Tax."), arg("amount_cents", Int, true, "Amount paid in euro cents."), arg("deductible", Bool, false, "Tax-deductible (default true)."), Arg { name: "tax", kind: Str, required: false, help: "Input tax: a rate in percent, 0 for none, reverse_charge or intra_eu. Default: chosen from category and vendor country.", choices: crate::booking::ExpenseTax::CHOICES, range: None }, arg("vendor_country", Str, false, "Two-letter country code of the vendor (default AT).")], permission: Some(P::EditExpenses), extra: None, writes: true, example: r#"{"vendor": "Hetzner", "category": "Infrastructure", "amount_cents": 4900, "deductible": true}"# },
    Tool { name: "smb_delete_expense", group: Group::Money, description: "Delete an expense by id. Linked to the embedded crafts this discards an open BuchCraft draft (BD-...) or books a reversal (Storno) of a booked entry (BK-...); the ledger keeps both.", args: &[ID], permission: Some(P::EditExpenses), extra: None, writes: true, example: r#"{"id": "exp_001"}"# },
    Tool { name: "smb_list_accounts", group: Group::Money, description: "List all bank and cash accounts in SMBCraft.", args: &[], permission: Some(P::ViewAccounts), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_add_account", group: Group::Money, description: "Add a bank or cash account (balance in cents).", args: &[arg("name", Str, true, "Account name."), arg("institution", Str, false, "Bank or institution."), arg("balance_cents", Int, true, "Opening balance in euro cents.")], permission: Some(P::EditAccounts), extra: None, writes: true, example: r#"{"name": "Reserve", "institution": "Erste Bank", "balance_cents": 500000}"# },
    // Tasks, assets & catalog
    Tool { name: "smb_list_tasks", group: Group::Operations, description: "List the tasks: TaskCraft's issues (canceled left out, key as id, project key as project) when SMBCraft runs linked to the embedded crafts, otherwise SMBCraft's own.", args: &[], permission: Some(P::ViewTasks), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_request_task", group: Group::Operations, description: "Ask for a task with details: filed in TaskCraft (first project, labels smbcraft and the project) when SMBCraft runs linked to the embedded crafts (the app, the MCP server on a database), otherwise added to SMBCraft's own tasks. Workflows use this.", args: &[arg("title", Str, true, "What needs doing."), arg("description", Str, false, "Details for whoever picks it up."), arg("project", Str, false, "Project or area (a label in TaskCraft)."), Arg { name: "priority", kind: Str, required: false, help: "low, medium or high (default medium).", choices: &["low", "medium", "high"], range: None }, arg("due_date", Str, false, "Due date as YYYY-MM-DD."), arg("assignee", Str, false, "TaskCraft person handle.")], permission: Some(P::EditTasks), extra: None, writes: true, example: r#"{"title": "Reorder MUG-01", "project": "Stock", "priority": "high", "due_date": "2026-12-04"}"# },
    Tool { name: "smb_add_task", group: Group::Operations, description: "Add an operational task. Linked to the embedded crafts it becomes a TaskCraft issue in the first project (a project SMB is made when there is none).", args: &[arg("title", Str, true, "What needs doing."), arg("project", Str, false, "Project or area (default General)."), Arg { name: "priority", kind: Str, required: false, help: "low, medium or high (default medium).", choices: &["low", "medium", "high"], range: None }], permission: Some(P::EditTasks), extra: None, writes: true, example: r#"{"title": "Renew domain", "project": "IT", "priority": "high"}"# },
    Tool { name: "smb_toggle_task", group: Group::Operations, description: "Toggle a task done/open state by id. Linked to the embedded crafts this moves the TaskCraft issue (e.g. OPS-12) to done or back to todo; TaskCraft's blockers apply.", args: &[ID], permission: Some(P::EditTasks), extra: None, writes: true, example: r#"{"id": "tsk_001"}"# },
    Tool { name: "smb_list_assets", group: Group::Operations, description: "List all registered company assets in SMBCraft.", args: &[], permission: Some(P::ViewAssets), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_add_asset", group: Group::Operations, description: "Register a company asset or hardware item (value in cents).", args: &[arg("name", Str, true, "Asset name."), arg("category", Str, false, "Category, e.g. Hardware (default Equipment)."), arg("serial", Str, false, "Serial or inventory number."), arg("value_cents", Int, true, "Value in euro cents.")], permission: Some(P::EditAssets), extra: None, writes: true, example: r#"{"name": "Label printer", "category": "Hardware", "serial": "LP-0042", "value_cents": 18900}"# },
    Tool { name: "smb_list_products", group: Group::Operations, description: "List catalog products and stock levels: StockCraft's items (SKU as id, price = moving-average unit cost) when SMBCraft runs linked to the embedded crafts, otherwise SMBCraft's own catalog.", args: &[], permission: Some(P::ViewCatalog), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_add_product", group: Group::Operations, description: "Add a product/SKU to the catalog. Linked to the embedded crafts it becomes a StockCraft item; unit_price_cents is then its opening unit cost and stock_qty is booked as a goods receipt.", args: &[arg("sku", Str, true, "Stock-keeping unit code."), arg("name", Str, true, "Product name."), arg("unit_price_cents", Int, true, "Unit price in euro cents."), arg("stock_qty", Int, true, "Units in stock.")], permission: Some(P::EditCatalog), extra: None, writes: true, example: r#"{"sku": "KIT-02", "name": "Starter kit v2", "unit_price_cents": 4900, "stock_qty": 25}"# },
    Tool { name: "smb_adjust_stock", group: Group::Operations, description: "Adjust a product's stock by delta_qty. Linked to the embedded crafts (id = SKU) this books a StockCraft goods receipt at the current average cost or goods out, and refuses to go below zero; SMBCraft alone clamps at zero.", args: &[ID, arg("delta_qty", Int, true, "Units to add (negative to remove).")], permission: Some(P::EditCatalog), extra: None, writes: true, example: r#"{"id": "prd_kit", "delta_qty": -1}"# },
    // Team & knowledge
    Tool { name: "smb_list_members", group: Group::People, description: "List all team members and contractors in SMBCraft.", args: &[], permission: Some(P::ViewTeam), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_add_member", group: Group::People, description: "Add a team member or contractor.", args: &[arg("name", Str, true, "Full name."), arg("role", Str, false, "Job title."), arg("hourly_rate_cents", Int, true, "Hourly rate in euro cents.")], permission: Some(P::EditTeam), extra: None, writes: true, example: r#"{"name": "Klara", "role": "Stockroom Lead", "hourly_rate_cents": 4200}"# },
    Tool { name: "smb_set_member_rates", group: Group::People, description: "Set a team member's billing rate (what clients pay per hour) and cost rate (what an hour costs the business; drives profit per contract).", args: &[ID, arg("hourly_rate_cents", Int, false, "Billing rate per hour in euro cents."), arg("cost_rate_cents", Int, false, "Cost per hour in euro cents (0 = not set).")], permission: Some(P::EditTeam), extra: None, writes: true, example: r#"{"id": "mem_steve", "cost_rate_cents": 7800}"# },
    Tool { name: "smb_list_wiki_pages", group: Group::People, description: "List all internal wiki SOP pages in SMBCraft.", args: &[], permission: Some(P::ViewWiki), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_add_wiki_page", group: Group::People, description: "Add an internal SOP or wiki playbook page.", args: &[arg("title", Str, true, "Page title."), arg("category", Str, false, "Category, e.g. SOP (default General)."), arg("body", Str, true, "Page text; one step per line works well.")], permission: Some(P::EditWiki), extra: None, writes: true, example: r#"{"title": "Month-end close", "category": "SOP", "body": "Reconcile accounts\nSend open invoices"}"# },
    // Timesheets
    Tool { name: "smb_log_time", group: Group::Time, description: "Log time for a team member, optionally on a contract (its client is taken from it) or for a client. Time with a client is billable unless billable is false.", args: &[arg("member_id", Str, true, "Member id from smb_list_members."), arg("minutes", Int, true, "Minutes worked (1-1440)."), arg("date", Str, false, "YYYY-MM-DD, not in the future (default today)."), arg("contract_id", Str, false, "Contract the time belongs to."), arg("client_id", Str, false, "Client, when there is no contract."), arg("project", Str, false, "Project or area."), arg("note", Str, false, "What was done."), arg("billable", Bool, false, "Override the default (billable when a client is known).")], permission: Some(P::EditTime), extra: None, writes: true, example: r#"{"member_id": "mem_steve", "minutes": 90, "contract_id": "ctr_001", "note": "Sensor wiring"}"# },
    Tool { name: "smb_list_time", group: Group::Time, description: "Time entries, newest first, with hours and (for roles that see the team) their value at the member's rate.", args: &[arg("member_id", Str, false, "Only this member."), arg("from", Str, false, "From YYYY-MM-DD."), arg("to", Str, false, "To YYYY-MM-DD."), arg("unbilled_only", Bool, false, "Only billable time not yet invoiced.")], permission: Some(P::ViewTime), extra: None, writes: false, example: r#"{"member_id": "mem_sandra"}"# },
    Tool { name: "smb_delete_time_entry", group: Group::Time, description: "Delete a time entry that is not billed yet.", args: &[ID], permission: Some(P::EditTime), extra: None, writes: true, example: r#"{"id": "tim_003"}"# },
    Tool { name: "smb_time_summary", group: Group::Time, description: "Hours per member (billable share), time value against contract value per contract (used %), and unbilled time per client.", args: &[arg("from", Str, false, "Member hours from YYYY-MM-DD."), arg("to", Str, false, "Member hours to YYYY-MM-DD.")], permission: Some(P::ViewTime), extra: Some("money per client and contract only for roles that see the team or invoices, money per member only for roles that see the team"), writes: false, example: "{}" },
    Tool { name: "smb_bill_time", group: Group::Time, description: "Bill a client's unbilled billable time (up to a date) at the members' rates. Linked to the embedded crafts, it sends BillCraft one timesheet.approved per rate and BillCraft drafts INV-TS-<client>-<date>; otherwise it makes one Draft invoice in SMBCraft. Either way the entries are then locked to that invoice.", args: &[arg("client_id", Str, true, "Client id."), arg("until", Str, false, "Include time up to YYYY-MM-DD (default today).")], permission: Some(P::EditInvoices), extra: Some("and timesheet access"), writes: true, example: r#"{"client_id": "cli_storytold"}"# },
    // Workflows
    Tool { name: "smb_list_workflows", group: Group::Workflows, description: "List workflows with their trigger, run-as role, whether the caller may run them, whether they are due, and the last run.", args: &[], permission: Some(P::ViewWorkflows), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_get_workflow", group: Group::Workflows, description: "Get one workflow with its steps in JSON and in words.", args: &[ID], permission: Some(P::ViewWorkflows), extra: None, writes: false, example: r#"{"id": "wf_reminders"}"# },
    Tool { name: "smb_workflow_templates", group: Group::Workflows, description: "List the ready-made workflows: payment reminders, month-end close, weekly briefing, runway alarm, low-stock reorder, SOP to tasks, stand-up digest, contract renewals, onboarding tasks.", args: &[], permission: Some(P::ViewWorkflows), extra: None, writes: false, example: "{}" },
    Tool { name: "smb_add_workflow_from_template", group: Group::Workflows, description: "Add a workflow from a template; edit it afterwards with smb_save_workflow.", args: &[Arg { name: "template", kind: Str, required: true, help: "Template key.", choices: crate::workflows::TEMPLATE_KEYS, range: None }], permission: Some(P::EditWorkflows), extra: Some("and the caller's role must cover the workflow's run-as role"), writes: true, example: r#"{"template": "low_stock_reorder"}"# },
    Tool { name: "smb_save_workflow", group: Group::Workflows, description: "Create or replace a workflow. An empty or unknown id creates one; a known id replaces it. Writing tool steps must follow an approval step.", args: &[arg("workflow", Object, true, "Workflow JSON: name, description, run_as, trigger, steps. See HELP.md > Workflows for the step kinds.")], permission: Some(P::EditWorkflows), extra: Some("and the caller's role must cover the workflow's run-as role"), writes: true, example: r#"{"workflow": {"name": "Open tasks to wiki", "run_as": "ops", "trigger": {"kind": "manual"}, "steps": [{"kind": "query", "source": {"kind": "open_tasks"}, "into": "open"}, {"kind": "compose", "template": "- {{item.title}}", "into": "list", "for_each": "open", "separator": "\n"}, {"kind": "approval", "message": "Post {{open.count}} tasks?"}, {"kind": "tool", "tool": "smb_add_wiki_page", "args": {"title": "Open tasks {{today}}", "body": "{{list}}"}}]}}"# },
    Tool { name: "smb_delete_workflow", group: Group::Workflows, description: "Delete a workflow. Its past runs stay in the run history.", args: &[ID], permission: Some(P::EditWorkflows), extra: Some("and the caller's role must cover the workflow's run-as role"), writes: true, example: r#"{"id": "wf_standup"}"# },
    Tool { name: "smb_set_workflow_enabled", group: Group::Workflows, description: "Turn a workflow's trigger on or off (manual runs still work).", args: &[ID, arg("enabled", Bool, true, "true to enable.")], permission: Some(P::EditWorkflows), extra: Some("and the caller's role must cover the workflow's run-as role"), writes: true, example: r#"{"id": "wf_standup", "enabled": false}"# },
    Tool { name: "smb_run_workflow", group: Group::Workflows, description: "Start a run. It goes on until it ends, or waits at an approval step (a person approves in SMBCraft or with the CLI; agents cannot approve) or at an AI step (answer with smb_answer_run).", args: &[ID, arg("dry_run", Bool, false, "Approvals pass through and writing tools are listed, not called (default false).")], permission: Some(P::EditWorkflows), extra: Some("and the caller's role must cover the workflow's run-as role"), writes: true, example: r#"{"id": "wf_sop"}"# },
    Tool { name: "smb_answer_run", group: Group::Workflows, description: "Hand in the answers for a run waiting at an AI step, one per prompt in order; the run then continues.", args: &[ID, arg("answers", StrList, true, "One answer per prompt of the run.")], permission: Some(P::EditWorkflows), extra: Some("and the caller's role must cover the workflow's run-as role"), writes: true, example: r#"{"id": "run_from_smb_run_workflow", "answers": ["Draft text"]}"# },
    Tool { name: "smb_reject_run", group: Group::Workflows, description: "Stop a waiting run; nothing after the current step happens.", args: &[ID], permission: Some(P::EditWorkflows), extra: None, writes: true, example: r#"{"id": "run_from_smb_run_workflow"}"# },
    Tool { name: "smb_list_runs", group: Group::Workflows, description: "Recent runs, newest first, optionally for one workflow.", args: &[arg("workflow_id", Str, false, "Only runs of this workflow.")], permission: Some(P::ViewWorkflows), extra: None, writes: false, example: r#"{"workflow_id": "wf_sop"}"# },
    Tool { name: "smb_get_run", group: Group::Workflows, description: "One run with its log, waiting approval or prompts, and the values it produced.", args: &[ID], permission: Some(P::ViewWorkflows), extra: Some("full details only when the caller's role covers the run-as role, else a summary"), writes: false, example: r#"{"id": "run_from_smb_run_workflow"}"# },
    Tool { name: "smb_run_due_workflows", group: Group::Workflows, description: "Start every enabled workflow whose schedule or condition is due.", args: &[], permission: Some(P::EditWorkflows), extra: Some("runs only workflows the caller's role covers; the rest are listed as skipped"), writes: true, example: "{}" },
    Tool { name: "smb_workflow_event", group: Group::Workflows, description: "Start the workflows that listen for an event, as another craft (e.g. ShopCraft) would send it.", args: &[arg("event", Str, true, "Event kind, e.g. order.paid."), arg("payload", Object, false, "Event data, readable in steps as {{event.<field>}}.")], permission: Some(P::EditWorkflows), extra: Some("starts only workflows the caller's role covers"), writes: true, example: r#"{"event": "order.paid", "payload": {"order": "demo"}}"# },
    // ShopCraft link
    Tool { name: "smb_bus_status", group: Group::Shop, description: "Craft-biz bus of the embedded crafts (BillCraft, StockCraft, TaskCraft): events waiting, applied and rejected per craft, the reasons of recent rejections, and SMBCraft's history of watched and sent events. The crafts drain their own inboxes: BillCraft books ShopCraft orders, StockCraft moves stock for shop sales.", args: &[arg("root", Str, false, "Bus folder (default CRAFT_BIZ_BUS, else %LOCALAPPDATA%\\craft-biz\\bus).")], permission: None, extra: Some("counts, rejection details and history only for crafts the role may view"), writes: false, example: "{}" },
    Tool { name: "smb_bus_watch", group: Group::Shop, description: "Record what the embedded crafts applied or rejected on the bus since the last watch and start the workflows listening for the applied kinds (order.paid, channel.sale_committed, ...). Events older than a day are recorded without starting workflows. Inboxes are never touched.", args: &[arg("root", Str, false, "Bus folder (default as smb_bus_status)."), arg("dry_run", Bool, false, "Report what would be recorded and start nothing (default false).")], permission: Some(P::EditWorkflows), extra: Some("watches billcraft with invoice viewing, stockcraft with catalog viewing and taskcraft with task viewing"), writes: true, example: r#"{"dry_run": true}"# },
    // Search & export
    Tool { name: "smb_search", group: Group::Data, description: "Search across clients, invoices, expenses, contracts, and tasks.", args: &[arg("query", Str, true, "Text to look for (case-insensitive).")], permission: None, extra: None, writes: false, example: r#"{"query": "wien"}"# },
    Tool { name: "smb_fleet_search", group: Group::Data, description: "Search across embedded omnibus craft SQLite databases (WikiCraft, GainCraft, BillCraft, SpendCraft, TaskCraft, DeskCraft, StockCraft, HireCraft).", args: &[arg("query", Str, true, "Text to search for (min 2 chars, case-insensitive)."), Arg { name: "limit", kind: Int, required: false, help: "Maximum hits to return (default 20).", choices: &[], range: Some((1, 100)) }, arg("db_dir", Str, false, "Optional folder holding sibling craft *.db files.")], permission: None, extra: Some("only crafts the role may view"), writes: false, example: r#"{"query": "demo"}"# },
    Tool { name: "smb_export_csv", group: Group::Data, description: "Export one entity as RFC 4180 CSV (the role needs view access to that entity).", args: &[Arg { name: "entity", kind: Str, required: true, help: "Which records to export.", choices: &["clients", "invoices", "expenses", "contracts", "tasks", "accounts", "assets", "members", "wiki", "products", "time"], range: None }], permission: None, extra: None, writes: false, example: r#"{"entity": "invoices"}"# },
];

fn s(args: &Value, k: &str) -> String {
    args[k].as_str().unwrap_or_default().to_string()
}

fn opt(args: &Value, k: &str) -> Option<String> {
    args[k].as_str().map(str::to_string)
}

fn int(args: &Value, k: &str) -> i64 {
    args[k].as_i64().unwrap_or(0)
}

/// The command a tool call runs. Shared by the MCP server and workflow steps.
pub fn command_for(name: &str, args: &Value) -> Result<Command, String> {
    Ok(match name {
        "smb_status" => Command::Status,
        "smb_summary" => Command::Summary,
        "smb_add_client" => Command::AddClient {
            id: None,
            name: s(args, "name"),
            company: opt(args, "company"),
            email: opt(args, "email"),
            notes: opt(args, "notes"),
        },
        "smb_add_invoice" => Command::AddInvoice {
            id: None,
            client_id: s(args, "client_id"),
            title: s(args, "title"),
            amount_cents: int(args, "amount_cents"),
            due_date: opt(args, "due_date"),
            tax: opt(args, "tax"),
            net: args["net"].as_bool(),
        },
        "smb_set_client_address" => Command::SetClientAddress {
            id: s(args, "id"),
            street: s(args, "street"),
            postcode: s(args, "postcode"),
            city: s(args, "city"),
            country: s(args, "country"),
            uid: opt(args, "uid"),
        },
        "smb_company_details" => Command::CompanyDetails,
        "smb_set_company_details" => Command::SetCompanyDetails {
            details: serde_json::from_value(args.clone())
                .map_err(|e| format!("bad company details: {e}"))?,
        },
        "smb_mark_invoice_paid" => Command::MarkInvoicePaid { id: s(args, "id") },
        "smb_record_reminder" => Command::RecordReminder { id: s(args, "id") },
        "smb_add_expense" => Command::AddExpense {
            id: None,
            vendor: s(args, "vendor"),
            category: args["category"].as_str().unwrap_or("General").to_string(),
            amount_cents: int(args, "amount_cents"),
            date: None,
            deductible: args["deductible"].as_bool(),
            notes: None,
            tax: opt(args, "tax"),
            vendor_country: opt(args, "vendor_country"),
        },
        "smb_add_contract" => Command::AddContract {
            id: None,
            client_id: s(args, "client_id"),
            title: s(args, "title"),
            value_cents: int(args, "value_cents"),
            renewal_date: opt(args, "renewal_date"),
        },
        "smb_request_task" => Command::RequestTask {
            title: s(args, "title"),
            description: opt(args, "description"),
            project: opt(args, "project"),
            priority: args["priority"].as_str().map(TaskPriority::from_str_lossy),
            due_date: opt(args, "due_date"),
            assignee: opt(args, "assignee"),
        },
        "smb_add_task" => Command::AddTask {
            id: None,
            title: s(args, "title"),
            project: opt(args, "project"),
            priority: args["priority"].as_str().map(TaskPriority::from_str_lossy),
        },
        "smb_send_invoice" => Command::SendInvoice { id: s(args, "id") },
        "smb_complete_contract" => Command::CompleteContract { id: s(args, "id") },
        "smb_delete_expense" => Command::DeleteExpense { id: s(args, "id") },
        "smb_delete_client" => Command::DeleteClient { id: s(args, "id") },
        "smb_search" => Command::SearchAll {
            query: s(args, "query"),
        },
        "smb_export_csv" => Command::ExportCsv {
            entity: s(args, "entity"),
        },
        "smb_add_account" => Command::AddAccount {
            id: None,
            name: s(args, "name"),
            institution: opt(args, "institution"),
            balance_cents: int(args, "balance_cents"),
        },
        "smb_add_asset" => Command::AddAsset {
            id: None,
            name: s(args, "name"),
            category: opt(args, "category"),
            serial: opt(args, "serial"),
            value_cents: int(args, "value_cents"),
            assigned_to: None,
        },
        "smb_add_member" => Command::AddMember {
            id: None,
            name: s(args, "name"),
            role: opt(args, "role"),
            hourly_rate_cents: int(args, "hourly_rate_cents"),
        },
        "smb_add_wiki_page" => Command::AddWikiPage {
            id: None,
            title: s(args, "title"),
            category: opt(args, "category"),
            body: s(args, "body"),
        },
        "smb_add_product" => Command::AddProduct {
            id: None,
            sku: s(args, "sku"),
            name: s(args, "name"),
            unit_price_cents: int(args, "unit_price_cents"),
            stock_qty: int(args, "stock_qty"),
        },
        "smb_executive_cockpit" => Command::ExecutiveCockpit,
        "smb_insights" => Command::Insights {
            months: args["months"].as_u64().map(|m| m.min(120) as u32),
        },
        "smb_assistant_context" => Command::AssistantContext,
        "smb_attention" => Command::Attention,
        "smb_backup_status" => Command::BackupStatus,
        "smb_save_snapshot" => Command::SaveSnapshot {
            note: opt(args, "note"),
        },
        "smb_list_clients" => Command::ListClients,
        "smb_list_invoices" => Command::ListInvoices,
        "smb_list_expenses" => Command::ListExpenses,
        "smb_list_contracts" => Command::ListContracts,
        "smb_list_tasks" => Command::ListTasks,
        "smb_list_accounts" => Command::ListAccounts,
        "smb_list_assets" => Command::ListAssets,
        "smb_list_members" => Command::ListMembers,
        "smb_list_wiki_pages" => Command::ListWikiPages,
        "smb_list_products" => Command::ListProducts,
        "smb_list_snapshots" => Command::ListSnapshots,
        "smb_toggle_task" => Command::ToggleTask { id: s(args, "id") },
        "smb_adjust_stock" => Command::AdjustStock {
            id: s(args, "id"),
            delta_qty: int(args, "delta_qty"),
        },
        "smb_list_workflows" => Command::ListWorkflows,
        "smb_get_workflow" => Command::GetWorkflow { id: s(args, "id") },
        "smb_workflow_templates" => Command::WorkflowTemplates,
        "smb_add_workflow_from_template" => Command::AddWorkflowFromTemplate {
            template: s(args, "template"),
        },
        "smb_save_workflow" => Command::SaveWorkflow {
            workflow: serde_json::from_value(args["workflow"].clone())
                .map_err(|e| format!("workflow: {e}"))?,
        },
        "smb_delete_workflow" => Command::DeleteWorkflow { id: s(args, "id") },
        "smb_set_workflow_enabled" => Command::SetWorkflowEnabled {
            id: s(args, "id"),
            enabled: args["enabled"].as_bool().unwrap_or(true),
        },
        "smb_run_workflow" => Command::RunWorkflow {
            id: s(args, "id"),
            dry_run: args["dry_run"].as_bool().unwrap_or(false),
        },
        "smb_answer_run" => Command::AnswerRun {
            id: s(args, "id"),
            answers: args["answers"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|v| v.as_str().unwrap_or_default().to_string())
                        .collect()
                })
                .unwrap_or_default(),
        },
        "smb_reject_run" => Command::RejectRun { id: s(args, "id") },
        "smb_list_runs" => Command::ListRuns {
            workflow_id: opt(args, "workflow_id"),
        },
        "smb_get_run" => Command::GetRun { id: s(args, "id") },
        "smb_run_due_workflows" => Command::RunDueWorkflows,
        "smb_log_time" => Command::LogTime {
            id: None,
            member_id: s(args, "member_id"),
            date: opt(args, "date"),
            minutes: int(args, "minutes"),
            contract_id: opt(args, "contract_id"),
            client_id: opt(args, "client_id"),
            project: opt(args, "project"),
            note: opt(args, "note"),
            billable: args["billable"].as_bool(),
        },
        "smb_set_member_rates" => Command::UpdateMember {
            id: s(args, "id"),
            role: None,
            department: None,
            email: None,
            hourly_rate_cents: args["hourly_rate_cents"].as_i64(),
            cost_rate_cents: args["cost_rate_cents"].as_i64(),
            rbac_role: None,
            notes: None,
        },
        "smb_list_time" => Command::ListTimeEntries {
            member_id: opt(args, "member_id"),
            from: opt(args, "from"),
            to: opt(args, "to"),
            unbilled_only: args["unbilled_only"].as_bool().unwrap_or(false),
        },
        "smb_delete_time_entry" => Command::DeleteTimeEntry { id: s(args, "id") },
        "smb_time_summary" => Command::TimeSummary {
            from: opt(args, "from"),
            to: opt(args, "to"),
        },
        "smb_bill_time" => Command::BillTime {
            client_id: s(args, "client_id"),
            until: opt(args, "until"),
        },
        "smb_bus_status" => Command::BusStatus {
            root: opt(args, "root"),
        },
        "smb_bus_watch" => Command::WatchBus {
            root: opt(args, "root"),
            dry_run: args["dry_run"].as_bool().unwrap_or(false),
        },
        "smb_workflow_event" => Command::WorkflowEvent {
            event: s(args, "event"),
            payload: args["payload"].clone(),
        },
        "smb_fleet_status" => Command::FleetStatus {
            db_dir: opt(args, "db_dir"),
        },
        "smb_fleet_search" => Command::FleetSearch {
            query: s(args, "query"),
            limit: args["limit"].as_u64().map(|v| v as usize),
            db_dir: opt(args, "db_dir"),
        },
        "smb_founding_guide" => Command::FoundingGuide {
            country: opt(args, "country"),
            mode: opt(args, "mode"),
        },
        "smb_setup_import" => Command::ImportSetupcraft {
            root: opt(args, "root"),
        },
        "smb_founding_bootstrap" => Command::BootstrapCompany {
            company_name: s(args, "company_name"),
            country: s(args, "country"),
            mode: s(args, "mode"),
            form_id: s(args, "form_id"),
            currency: opt(args, "currency"),
            reset_demo: args["reset_demo"].as_bool().unwrap_or(false),
        },
        "smb_list_shareholders" => Command::ListShareholders,
        "smb_add_shareholder" => Command::AddShareholder {
            id: None,
            name: s(args, "name"),
            role: opt(args, "role"),
            shares: args["shares"].as_u64().unwrap_or(0),
            vesting_months: args["vesting_months"].as_u64().map(|v| v as u32),
            cliff_months: args["cliff_months"].as_u64().map(|v| v as u32),
            start_date: opt(args, "start_date"),
            paid_in_cents: args["paid_in_cents"].as_i64(),
            eighty_three_b_filed: args["eighty_three_b_filed"].as_bool(),
        },
        "smb_remove_shareholder" => Command::RemoveShareholder { id: s(args, "id") },
        other => return Err(format!("Unknown tool: {other}")),
    })
}

pub fn find(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.name == name)
}

/// `tools/list` result.
pub fn tools_list_json() -> Value {
    json!({
        "tools": TOOLS.iter().map(|t| json!({
            "name": t.name,
            "description": t.description,
            "inputSchema": t.input_schema(),
        })).collect::<Vec<_>>()
    })
}

/// The value `--role` / `SMBCRAFT_ROLE` takes for a role.
pub fn role_arg(r: Role) -> &'static str {
    match r {
        Role::Ceo => "ceo",
        Role::Finance => "finance",
        Role::Ops => "ops",
        Role::Stockroom => "stockroom",
        Role::Viewer => "viewer",
        Role::Bookkeeper => "bookkeeper",
        Role::Hr => "hr",
        Role::TaxAdviser => "tax_adviser",
    }
}

/// Who may call a tool, as `--role` values.
pub fn roles_text(t: &Tool) -> String {
    let roles = t.roles();
    if roles.len() == Role::all().len() {
        "all roles".into()
    } else {
        roles
            .iter()
            .map(|r| role_arg(*r))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Markdown reference, grouped, for HELP.md and `smbcraft-mcp tools --markdown`.
pub fn markdown_reference() -> String {
    let mut out = String::new();
    for g in Group::ALL {
        out.push_str(&format!("\n### {}\n\n", g.label()));
        out.push_str("| Tool | What it does | Arguments | Roles |\n|---|---|---|---|\n");
        for t in TOOLS.iter().filter(|t| t.group == g) {
            let args = if t.args.is_empty() {
                "none".to_string()
            } else {
                t.args
                    .iter()
                    .map(|a| {
                        let mut s = format!(
                            "`{}`{} {}",
                            a.name,
                            if a.required { "" } else { "?" },
                            a.kind.json_type()
                        );
                        if !a.choices.is_empty() {
                            s.push_str(&format!(" ({})", a.choices.join("/")));
                        }
                        if let Some((lo, hi)) = a.range {
                            s.push_str(&format!(" ({lo}-{hi})"));
                        }
                        s
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            out.push_str(&format!(
                "| `{}`{} | {} | {} | {}{} |\n",
                t.name,
                if t.writes { " (writes)" } else { "" },
                t.description,
                args,
                roles_text(t),
                t.extra.map(|e| format!(", {e}")).unwrap_or_default()
            ));
        }
    }
    out.push_str("\n`?` marks an optional argument. Amounts are integer euro cents.\n");
    out
}

/// Plain-text reference for a terminal.
pub fn text_reference() -> String {
    let mut out = String::new();
    for g in Group::ALL {
        out.push_str(&format!("\n{}\n", g.label().to_uppercase()));
        for t in TOOLS.iter().filter(|t| t.group == g) {
            out.push_str(&format!(
                "  {}{}\n    {}\n",
                t.name,
                if t.writes { "  [writes]" } else { "" },
                t.description
            ));
            for a in t.args {
                out.push_str(&format!(
                    "    - {} ({}{}): {}\n",
                    a.name,
                    a.kind.json_type(),
                    if a.required { ", required" } else { "" },
                    a.help
                ));
            }
            out.push_str(&format!(
                "    roles: {}{} | example: {}\n",
                roles_text(t),
                t.extra.map(|e| format!(", {e}")).unwrap_or_default(),
                t.example.replace('\n', "\\n")
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_examples_are_valid_json_objects() {
        let mut names: Vec<&str> = TOOLS.iter().map(|t| t.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), TOOLS.len());
        for t in TOOLS {
            let v: Value = serde_json::from_str(t.example).unwrap_or(Value::Null);
            assert!(v.is_object(), "{} example is not an object", t.name);
            for a in t.args.iter().filter(|a| a.required) {
                assert!(
                    v.get(a.name).is_some(),
                    "{} example lacks {}",
                    t.name,
                    a.name
                );
            }
        }
    }

    #[test]
    fn schema_marks_required_arguments_and_keeps_constraints() {
        let s = find("smb_add_invoice")
            .map(Tool::input_schema)
            .unwrap_or_default();
        let req: Vec<&str> = s["required"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        assert!(req.contains(&"amount_cents") && !req.contains(&"due_date"));
        let ins = find("smb_insights")
            .map(Tool::input_schema)
            .unwrap_or_default();
        assert_eq!(ins["properties"]["months"]["maximum"], 120);
        let csv = find("smb_export_csv")
            .map(Tool::input_schema)
            .unwrap_or_default();
        assert!(csv["properties"]["entity"]["enum"]
            .as_array()
            .is_some_and(|e| e.len() == 11));
    }
}
