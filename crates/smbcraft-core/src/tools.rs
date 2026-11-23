//! The MCP tool catalog: one definition per tool that drives the MCP
//! `tools/list` schema, the `smbcraft-mcp tools` reference, HELP.md and the
//! desktop Help page, so documentation cannot drift from the server.

use crate::auth::{Permission, Role};
use serde_json::{json, Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgKind {
    Str,
    Int,
    Bool,
}

impl ArgKind {
    pub fn json_type(self) -> &'static str {
        match self {
            ArgKind::Str => "string",
            ArgKind::Int => "integer",
            ArgKind::Bool => "boolean",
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
}

impl Group {
    pub const ALL: [Group; 6] = [
        Group::Overview,
        Group::Sales,
        Group::Money,
        Group::Operations,
        Group::People,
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

use ArgKind::{Bool, Int, Str};
use Permission as P;

const ID: Arg = arg(
    "id",
    Str,
    true,
    "Record id, as returned by the matching list tool.",
);

pub const TOOLS: &[Tool] = &[
    // Overview & executive
    Tool { name: "smb_status", group: Group::Overview, description: "Get SMBCraft workspace status and entity counts.", args: &[], permission: None, writes: false, example: "{}" },
    Tool { name: "smb_summary", group: Group::Overview, description: "Compute P&L cashflow summary (paid revenue, outstanding, expenses, net, active contracts, open tasks).", args: &[], permission: Some(P::ViewDashboard), writes: false, example: "{}" },
    Tool { name: "smb_executive_cockpit", group: Group::Overview, description: "Compute CEO & CFO Executive Cockpit (treasury cash, burn, runway, open risks, and board briefing).", args: &[], permission: Some(P::ViewCockpit), writes: false, example: "{}" },
    Tool { name: "smb_insights", group: Group::Overview, description: "Dashboard insights: monthly cash flow (paid, due, expenses), receivables aging, expense/asset/contract rollups, value per client, cash trend and task/onboarding completion.", args: &[Arg { name: "months", kind: Int, required: false, help: "Months of monthly cash flow to return (default 6).", choices: &[], range: Some((1, 120)) }], permission: Some(P::ViewDashboard), writes: false, example: r#"{"months": 6}"# },
    Tool { name: "smb_assistant_context", group: Group::Overview, description: "Plain-text business context for the active role (only sections the role may view), as SMBCraft's assistant sends it to a model.", args: &[], permission: None, writes: false, example: "{}" },
    Tool { name: "smb_save_snapshot", group: Group::Overview, description: "Save a timestamped CEO executive snapshot to SQLite.", args: &[arg("note", Str, false, "Optional note stored with the snapshot.")], permission: Some(P::ManageSnapshots), writes: true, example: r#"{"note": "Board review"}"# },
    Tool { name: "smb_list_snapshots", group: Group::Overview, description: "List all saved CEO executive snapshots in SMBCraft.", args: &[], permission: Some(P::ManageSnapshots), writes: false, example: "{}" },
    // Clients, invoices & contracts
    Tool { name: "smb_list_clients", group: Group::Sales, description: "List all clients in SMBCraft.", args: &[], permission: Some(P::ViewClients), writes: false, example: "{}" },
    Tool { name: "smb_add_client", group: Group::Sales, description: "Add a client to SMBCraft.", args: &[arg("name", Str, true, "Contact name."), arg("company", Str, false, "Company name."), arg("email", Str, false, "Contact email."), arg("notes", Str, false, "Free-text notes.")], permission: Some(P::EditClients), writes: true, example: r#"{"name": "Ada Lovelace", "company": "Analytical Engines", "email": "ada@example.com"}"# },
    Tool { name: "smb_delete_client", group: Group::Sales, description: "Delete an unreferenced client by id (fails while invoices or contracts point at it).", args: &[ID], permission: Some(P::EditClients), writes: true, example: r#"{"id": "cli_example"}"# },
    Tool { name: "smb_list_invoices", group: Group::Sales, description: "List all invoices in SMBCraft.", args: &[], permission: Some(P::ViewInvoices), writes: false, example: "{}" },
    Tool { name: "smb_add_invoice", group: Group::Sales, description: "Create a Draft invoice linked to a client_id (amount in cents).", args: &[arg("client_id", Str, true, "Client id from smb_list_clients."), arg("title", Str, true, "Invoice title."), arg("amount_cents", Int, true, "Amount in euro cents (150000 = EUR 1500.00)."), arg("due_date", Str, false, "Due date as YYYY-MM-DD (default 2026-12-31).")], permission: Some(P::EditInvoices), writes: true, example: r#"{"client_id": "cli_tuw", "title": "Sprint 2", "amount_cents": 150000, "due_date": "2026-12-31"}"# },
    Tool { name: "smb_send_invoice", group: Group::Sales, description: "Transition a Draft invoice to Sent.", args: &[ID], permission: Some(P::EditInvoices), writes: true, example: r#"{"id": "inv_2026_003"}"# },
    Tool { name: "smb_mark_invoice_paid", group: Group::Sales, description: "Mark an invoice as Paid by id.", args: &[ID], permission: Some(P::EditInvoices), writes: true, example: r#"{"id": "inv_2026_002"}"# },
    Tool { name: "smb_list_contracts", group: Group::Sales, description: "List all contracts in SMBCraft.", args: &[], permission: Some(P::ViewContracts), writes: false, example: "{}" },
    Tool { name: "smb_add_contract", group: Group::Sales, description: "Create an active contract linked to a client_id (value in cents).", args: &[arg("client_id", Str, true, "Client id from smb_list_clients."), arg("title", Str, true, "Contract title."), arg("value_cents", Int, true, "Contract value in euro cents.")], permission: Some(P::EditContracts), writes: true, example: r#"{"client_id": "cli_storytold", "title": "Support retainer 2027", "value_cents": 600000}"# },
    Tool { name: "smb_complete_contract", group: Group::Sales, description: "Mark an Active contract as Completed.", args: &[ID], permission: Some(P::EditContracts), writes: true, example: r#"{"id": "ctr_002"}"# },
    // Expenses & accounts
    Tool { name: "smb_list_expenses", group: Group::Money, description: "List all expenses in SMBCraft.", args: &[], permission: Some(P::ViewExpenses), writes: false, example: "{}" },
    Tool { name: "smb_add_expense", group: Group::Money, description: "Log a business expense (amount in cents).", args: &[arg("vendor", Str, true, "Who was paid."), arg("category", Str, true, "Category, e.g. Infrastructure or Compliance & Tax."), arg("amount_cents", Int, true, "Amount in euro cents."), arg("deductible", Bool, false, "Tax-deductible (default true).")], permission: Some(P::EditExpenses), writes: true, example: r#"{"vendor": "Hetzner", "category": "Infrastructure", "amount_cents": 4900, "deductible": true}"# },
    Tool { name: "smb_delete_expense", group: Group::Money, description: "Delete an expense by id.", args: &[ID], permission: Some(P::EditExpenses), writes: true, example: r#"{"id": "exp_001"}"# },
    Tool { name: "smb_list_accounts", group: Group::Money, description: "List all bank and cash accounts in SMBCraft.", args: &[], permission: Some(P::ViewAccounts), writes: false, example: "{}" },
    Tool { name: "smb_add_account", group: Group::Money, description: "Add a bank or cash account (balance in cents).", args: &[arg("name", Str, true, "Account name."), arg("institution", Str, false, "Bank or institution."), arg("balance_cents", Int, true, "Opening balance in euro cents.")], permission: Some(P::EditAccounts), writes: true, example: r#"{"name": "Reserve", "institution": "Erste Bank", "balance_cents": 500000}"# },
    // Tasks, assets & catalog
    Tool { name: "smb_list_tasks", group: Group::Operations, description: "List all operational tasks in SMBCraft.", args: &[], permission: Some(P::ViewTasks), writes: false, example: "{}" },
    Tool { name: "smb_add_task", group: Group::Operations, description: "Add an operational task.", args: &[arg("title", Str, true, "What needs doing."), arg("project", Str, false, "Project or area (default General)."), Arg { name: "priority", kind: Str, required: false, help: "low, medium or high (default medium).", choices: &["low", "medium", "high"], range: None }], permission: Some(P::EditTasks), writes: true, example: r#"{"title": "Renew domain", "project": "IT", "priority": "high"}"# },
    Tool { name: "smb_toggle_task", group: Group::Operations, description: "Toggle a task done/open state by id.", args: &[ID], permission: Some(P::EditTasks), writes: true, example: r#"{"id": "tsk_001"}"# },
    Tool { name: "smb_list_assets", group: Group::Operations, description: "List all registered company assets in SMBCraft.", args: &[], permission: Some(P::ViewAssets), writes: false, example: "{}" },
    Tool { name: "smb_add_asset", group: Group::Operations, description: "Register a company asset or hardware item (value in cents).", args: &[arg("name", Str, true, "Asset name."), arg("category", Str, false, "Category, e.g. Hardware (default Equipment)."), arg("serial", Str, false, "Serial or inventory number."), arg("value_cents", Int, true, "Value in euro cents.")], permission: Some(P::EditAssets), writes: true, example: r#"{"name": "Label printer", "category": "Hardware", "serial": "LP-0042", "value_cents": 18900}"# },
    Tool { name: "smb_list_products", group: Group::Operations, description: "List all catalog products and stock levels in SMBCraft.", args: &[], permission: Some(P::ViewCatalog), writes: false, example: "{}" },
    Tool { name: "smb_add_product", group: Group::Operations, description: "Add a product/SKU to the catalog.", args: &[arg("sku", Str, true, "Stock-keeping unit code."), arg("name", Str, true, "Product name."), arg("unit_price_cents", Int, true, "Unit price in euro cents."), arg("stock_qty", Int, true, "Units in stock.")], permission: Some(P::EditCatalog), writes: true, example: r#"{"sku": "KIT-02", "name": "Starter kit v2", "unit_price_cents": 4900, "stock_qty": 25}"# },
    Tool { name: "smb_adjust_stock", group: Group::Operations, description: "Adjust a catalog product stock_qty by delta_qty.", args: &[ID, arg("delta_qty", Int, true, "Units to add (negative to remove).")], permission: Some(P::EditCatalog), writes: true, example: r#"{"id": "prd_kit", "delta_qty": -1}"# },
    // Team & knowledge
    Tool { name: "smb_list_members", group: Group::People, description: "List all team members and contractors in SMBCraft.", args: &[], permission: Some(P::ViewTeam), writes: false, example: "{}" },
    Tool { name: "smb_add_member", group: Group::People, description: "Add a team member or contractor.", args: &[arg("name", Str, true, "Full name."), arg("role", Str, false, "Job title."), arg("hourly_rate_cents", Int, true, "Hourly rate in euro cents.")], permission: Some(P::EditTeam), writes: true, example: r#"{"name": "Klara", "role": "Stockroom Lead", "hourly_rate_cents": 4200}"# },
    Tool { name: "smb_list_wiki_pages", group: Group::People, description: "List all internal wiki SOP pages in SMBCraft.", args: &[], permission: Some(P::ViewWiki), writes: false, example: "{}" },
    Tool { name: "smb_add_wiki_page", group: Group::People, description: "Add an internal SOP or wiki playbook page.", args: &[arg("title", Str, true, "Page title."), arg("category", Str, false, "Category, e.g. SOP (default General)."), arg("body", Str, true, "Page text; one step per line works well.")], permission: Some(P::EditWiki), writes: true, example: r#"{"title": "Month-end close", "category": "SOP", "body": "Reconcile accounts\nSend open invoices"}"# },
    // Search & export
    Tool { name: "smb_search", group: Group::Data, description: "Search across clients, invoices, expenses, contracts, and tasks.", args: &[arg("query", Str, true, "Text to look for (case-insensitive).")], permission: None, writes: false, example: r#"{"query": "wien"}"# },
    Tool { name: "smb_export_csv", group: Group::Data, description: "Export one entity as RFC 4180 CSV (the role needs view access to that entity).", args: &[Arg { name: "entity", kind: Str, required: true, help: "Which records to export.", choices: &["clients", "invoices", "expenses", "contracts", "tasks", "accounts", "assets", "members", "wiki", "products"], range: None }], permission: None, writes: false, example: r#"{"entity": "invoices"}"# },
];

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
                "| `{}`{} | {} | {} | {} |\n",
                t.name,
                if t.writes { " (writes)" } else { "" },
                t.description,
                args,
                roles_text(t)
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
                "    roles: {} | example: {}\n",
                roles_text(t),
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
            .is_some_and(|e| e.len() == 10));
    }
}
