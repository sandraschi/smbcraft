#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::todo)]
#![deny(clippy::unimplemented)]

use clap::{Parser, Subcommand};
use serde_json::{json, Value};
use smbcraft_core::auth::Role;
use smbcraft_core::model::TaskPriority;
use smbcraft_core::{dispatch, Command, SmbEngine};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

#[derive(Parser, Debug)]
#[command(
    name = "smbcraft-mcp",
    version,
    about = "SMBCraft CLI & MCP 2026-07-28 Stdio Server"
)]
struct Cli {
    /// Optional path to an SMBCraft SQLite database
    #[arg(long, global = true)]
    db: Option<PathBuf>,

    /// Access role (ceo, finance, ops, stockroom, viewer). Also reads SMBCRAFT_ROLE.
    #[arg(long, global = true)]
    role: Option<String>,

    /// Output compact JSON
    #[arg(long, global = true, default_value_t = false)]
    json: bool,

    #[command(subcommand)]
    command: CliCommand,
}

#[derive(Subcommand, Debug)]
enum CliCommand {
    /// Print workspace status
    Status,
    /// Print financial & operational P&L summary
    Summary,
    /// List clients
    Clients,
    /// List invoices
    Invoices,
    /// List expenses
    Expenses,
    /// List contracts
    Contracts,
    /// List tasks
    Tasks,
    /// List bank/cash accounts
    Accounts,
    /// List company assets
    Assets,
    /// List team members
    Members,
    /// List internal wiki SOP pages
    Wiki,
    /// List catalog products & stock
    Products,
    /// Print CEO & CFO Executive Cockpit (treasury, runway, risks, briefing)
    Cockpit,
    /// List saved executive snapshots
    Snapshots,
    /// Search across all backoffice entities
    Search { query: String },
    /// Export an entity table as CSV (clients, invoices, expenses, contracts, tasks, accounts, assets, members, wiki, products)
    ExportCsv { entity: String },
    /// Add a client
    AddClient {
        #[arg(long)]
        name: String,
        #[arg(long)]
        company: Option<String>,
        #[arg(long)]
        email: Option<String>,
        #[arg(long)]
        notes: Option<String>,
    },
    /// Delete an unreferenced client
    DeleteClient { id: String },
    /// Create a draft invoice (amount in cents)
    AddInvoice {
        #[arg(long)]
        client_id: String,
        #[arg(long)]
        title: String,
        #[arg(long)]
        amount_cents: i64,
        #[arg(long)]
        due_date: Option<String>,
    },
    /// Transition a Draft invoice to Sent
    SendInvoice { id: String },
    /// Mark an invoice as Paid
    PayInvoice { id: String },
    /// Log a business expense (amount in cents)
    AddExpense {
        #[arg(long)]
        vendor: String,
        #[arg(long, default_value = "General")]
        category: String,
        #[arg(long)]
        amount_cents: i64,
        #[arg(long, default_value_t = false)]
        non_deductible: bool,
    },
    /// Delete an expense
    DeleteExpense { id: String },
    /// Create an active contract (value in cents)
    AddContract {
        #[arg(long)]
        client_id: String,
        #[arg(long)]
        title: String,
        #[arg(long)]
        value_cents: i64,
        #[arg(long)]
        renewal_date: Option<String>,
    },
    /// Mark an Active contract as Completed
    CompleteContract { id: String },
    /// Add an operational task
    AddTask {
        #[arg(long)]
        title: String,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        priority: Option<String>,
    },
    /// Toggle task completion
    ToggleTask { id: String },
    /// Add a bank or cash account (balance in cents)
    AddAccount {
        #[arg(long)]
        name: String,
        #[arg(long)]
        institution: Option<String>,
        #[arg(long)]
        balance_cents: i64,
    },
    /// Register a company asset (value in cents)
    AddAsset {
        #[arg(long)]
        name: String,
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        serial: Option<String>,
        #[arg(long)]
        value_cents: i64,
    },
    /// Add a team member or contractor
    AddMember {
        #[arg(long)]
        name: String,
        #[arg(long)]
        role: Option<String>,
        #[arg(long)]
        hourly_rate_cents: i64,
    },
    /// Add an internal wiki SOP page
    AddWiki {
        #[arg(long)]
        title: String,
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        body: String,
    },
    /// Add a catalog product SKU
    AddProduct {
        #[arg(long)]
        sku: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        unit_price_cents: i64,
        #[arg(long)]
        stock_qty: i64,
    },
    /// Adjust product stock quantity by delta
    AdjustStock { id: String, delta_qty: i64 },
    /// Save an executive CEO snapshot
    SaveSnapshot {
        #[arg(long)]
        note: Option<String>,
    },
    /// Dashboard insights: monthly cash flow, receivables aging, rollups
    Insights {
        #[arg(long, default_value_t = 6)]
        months: u32,
    },
    /// Print the role-filtered business context the assistant sends to a model
    Context,
    /// Ask the configured AI provider a question about the business
    Ask {
        question: String,
        /// Do not send business data with the question
        #[arg(long, default_value_t = false)]
        no_context: bool,
    },
    /// List the models the configured AI provider offers
    AiModels,
    /// Show AI provider settings, or change them when any option is given
    AiSettings {
        /// ollama, lmstudio, deepseek, openai, openrouter, anthropic, custom
        #[arg(long)]
        preset: Option<String>,
        #[arg(long)]
        endpoint: Option<String>,
        #[arg(long)]
        model: Option<String>,
        /// Name of the environment variable that holds the API key
        #[arg(long)]
        key_env: Option<String>,
        /// Send business data with questions (true/false)
        #[arg(long)]
        ground: Option<bool>,
    },
    /// Run pure JSON-RPC MCP 2026-07-28 server over stdio
    Mcp,
}

fn parse_preset(raw: &str) -> Option<smbcraft_ai::Preset> {
    use smbcraft_ai::Preset;
    match raw
        .trim()
        .to_ascii_lowercase()
        .replace(['-', '_', ' '], "")
        .as_str()
    {
        "ollama" => Some(Preset::Ollama),
        "lmstudio" => Some(Preset::LmStudio),
        "deepseek" => Some(Preset::DeepSeek),
        "openai" => Some(Preset::OpenAi),
        "openrouter" => Some(Preset::OpenRouter),
        "anthropic" | "claude" => Some(Preset::Anthropic),
        "custom" => Some(Preset::Custom),
        _ => None,
    }
}

fn print_value(v: &Value, compact: bool) {
    let text = if compact {
        serde_json::to_string(v)
    } else {
        serde_json::to_string_pretty(v)
    };
    if let Ok(t) = text {
        println!("{t}");
    }
}

/// AI commands talk to a provider, not the command bus. Returns the exit code.
fn run_ai_command(cmd: &CliCommand, engine: &SmbEngine, db_path: &Path, compact: bool) -> i32 {
    let path = smbcraft_ai::settings_path(db_path);
    let mut settings = smbcraft_ai::load(&path);
    let env = |n: &str| std::env::var(n).ok();
    let res = match cmd {
        CliCommand::Ask {
            question,
            no_context,
        } => {
            let context = (!no_context).then(|| smbcraft_core::assistant::context(engine));
            smbcraft_ai::ask(&settings, context.as_deref(), &[], question, &env).map(|answer| {
                json!({
                    "answer": answer,
                    "model": settings.model,
                    "endpoint": settings.endpoint,
                    "local": settings.is_local(),
                    "grounded": settings.ground && !no_context,
                })
            })
        }
        CliCommand::AiModels => smbcraft_ai::list_models(&settings, &env)
            .map(|models| json!({ "endpoint": settings.endpoint, "models": models })),
        CliCommand::AiSettings {
            preset,
            endpoint,
            model,
            key_env,
            ground,
        } => {
            let changing = preset.is_some()
                || endpoint.is_some()
                || model.is_some()
                || key_env.is_some()
                || ground.is_some();
            let mut outcome = Ok(());
            if let Some(raw) = preset {
                match parse_preset(raw) {
                    Some(p) => settings.apply_preset(p),
                    None => outcome = Err(format!("Unknown preset '{raw}'")),
                }
            }
            if let Some(v) = endpoint {
                settings.endpoint = v.clone();
            }
            if let Some(v) = model {
                settings.model = v.clone();
            }
            if let Some(v) = key_env {
                settings.key_env = v.clone();
            }
            if let Some(v) = ground {
                settings.ground = *v;
            }
            outcome
                .and_then(|()| {
                    if changing {
                        smbcraft_ai::save(&path, &settings)
                    } else {
                        Ok(())
                    }
                })
                .map(|()| {
                    let key = match settings.key_status(&env) {
                        smbcraft_ai::KeyStatus::NotNeeded => "not needed".to_string(),
                        smbcraft_ai::KeyStatus::Present(v) => format!("{v} is set"),
                        smbcraft_ai::KeyStatus::Missing(v) => format!("{v} is NOT set"),
                    };
                    json!({
                        "settings": settings,
                        "settings_file": path.display().to_string(),
                        "api_key": key,
                        "local": settings.is_local(),
                        "saved": changing,
                    })
                })
        }
        _ => Err("not an AI command".to_string()),
    };
    match res {
        Ok(data) => {
            print_value(&json!({ "ok": true, "data": data }), compact);
            0
        }
        Err(error) => {
            print_value(&json!({ "ok": false, "error": error }), compact);
            1
        }
    }
}

fn mcp_tools_list() -> Value {
    json!({
        "tools": [
            {
                "name": "smb_status",
                "description": "Get SMBCraft workspace status and entity counts.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "smb_summary",
                "description": "Compute P&L cashflow summary (paid revenue, outstanding, expenses, net, active contracts, open tasks).",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "smb_add_client",
                "description": "Add a client to SMBCraft.",
                "inputSchema": {
                    "type": "object",
                    "required": ["name"],
                    "properties": {
                        "name": { "type": "string" },
                        "company": { "type": "string" },
                        "email": { "type": "string" },
                        "notes": { "type": "string" }
                    }
                }
            },
            {
                "name": "smb_add_invoice",
                "description": "Create an invoice linked to a client_id (amount in cents).",
                "inputSchema": {
                    "type": "object",
                    "required": ["client_id", "title", "amount_cents"],
                    "properties": {
                        "client_id": { "type": "string" },
                        "title": { "type": "string" },
                        "amount_cents": { "type": "integer" },
                        "due_date": { "type": "string" }
                    }
                }
            },
            {
                "name": "smb_mark_invoice_paid",
                "description": "Mark an invoice as Paid by id.",
                "inputSchema": {
                    "type": "object",
                    "required": ["id"],
                    "properties": { "id": { "type": "string" } }
                }
            },
            {
                "name": "smb_add_expense",
                "description": "Log a business expense (amount in cents).",
                "inputSchema": {
                    "type": "object",
                    "required": ["vendor", "category", "amount_cents"],
                    "properties": {
                        "vendor": { "type": "string" },
                        "category": { "type": "string" },
                        "amount_cents": { "type": "integer" },
                        "deductible": { "type": "boolean" }
                    }
                }
            },
            {
                "name": "smb_add_contract",
                "description": "Create an active contract linked to a client_id (value in cents).",
                "inputSchema": {
                    "type": "object",
                    "required": ["client_id", "title", "value_cents"],
                    "properties": {
                        "client_id": { "type": "string" },
                        "title": { "type": "string" },
                        "value_cents": { "type": "integer" }
                    }
                }
            },
            {
                "name": "smb_add_task",
                "description": "Add an operational task.",
                "inputSchema": {
                    "type": "object",
                    "required": ["title"],
                    "properties": {
                        "title": { "type": "string" },
                        "project": { "type": "string" },
                        "priority": { "type": "string", "enum": ["low", "medium", "high"] }
                    }
                }
            },
            {
                "name": "smb_send_invoice",
                "description": "Transition a Draft invoice to Sent.",
                "inputSchema": {
                    "type": "object",
                    "required": ["id"],
                    "properties": { "id": { "type": "string" } }
                }
            },
            {
                "name": "smb_complete_contract",
                "description": "Mark an Active contract as Completed.",
                "inputSchema": {
                    "type": "object",
                    "required": ["id"],
                    "properties": { "id": { "type": "string" } }
                }
            },
            {
                "name": "smb_delete_expense",
                "description": "Delete an expense by id.",
                "inputSchema": {
                    "type": "object",
                    "required": ["id"],
                    "properties": { "id": { "type": "string" } }
                }
            },
            {
                "name": "smb_delete_client",
                "description": "Delete an unreferenced client by id.",
                "inputSchema": {
                    "type": "object",
                    "required": ["id"],
                    "properties": { "id": { "type": "string" } }
                }
            },
            {
                "name": "smb_search",
                "description": "Search across clients, invoices, expenses, contracts, and tasks.",
                "inputSchema": {
                    "type": "object",
                    "required": ["query"],
                    "properties": { "query": { "type": "string" } }
                }
            },
            {
                "name": "smb_export_csv",
                "description": "Export clients, invoices, expenses, contracts, or tasks as CSV.",
                "inputSchema": {
                    "type": "object",
                    "required": ["entity"],
                    "properties": { "entity": { "type": "string", "enum": ["clients", "invoices", "expenses", "contracts", "tasks", "accounts", "assets", "members", "wiki", "products"] } }
                }
            },
            {
                "name": "smb_add_account",
                "description": "Add a bank or cash account (balance in cents).",
                "inputSchema": {
                    "type": "object",
                    "required": ["name", "balance_cents"],
                    "properties": {
                        "name": { "type": "string" },
                        "institution": { "type": "string" },
                        "balance_cents": { "type": "integer" }
                    }
                }
            },
            {
                "name": "smb_add_asset",
                "description": "Register a company asset or hardware item (value in cents).",
                "inputSchema": {
                    "type": "object",
                    "required": ["name", "value_cents"],
                    "properties": {
                        "name": { "type": "string" },
                        "category": { "type": "string" },
                        "serial": { "type": "string" },
                        "value_cents": { "type": "integer" }
                    }
                }
            },
            {
                "name": "smb_add_member",
                "description": "Add a team member or contractor.",
                "inputSchema": {
                    "type": "object",
                    "required": ["name", "hourly_rate_cents"],
                    "properties": {
                        "name": { "type": "string" },
                        "role": { "type": "string" },
                        "hourly_rate_cents": { "type": "integer" }
                    }
                }
            },
            {
                "name": "smb_add_wiki_page",
                "description": "Add an internal SOP or wiki playbook page.",
                "inputSchema": {
                    "type": "object",
                    "required": ["title", "body"],
                    "properties": {
                        "title": { "type": "string" },
                        "category": { "type": "string" },
                        "body": { "type": "string" }
                    }
                }
            },
            {
                "name": "smb_add_product",
                "description": "Add a product/SKU to the catalog.",
                "inputSchema": {
                    "type": "object",
                    "required": ["sku", "name", "unit_price_cents", "stock_qty"],
                    "properties": {
                        "sku": { "type": "string" },
                        "name": { "type": "string" },
                        "unit_price_cents": { "type": "integer" },
                        "stock_qty": { "type": "integer" }
                    }
                }
            },
            {
                "name": "smb_executive_cockpit",
                "description": "Compute CEO & CFO Executive Cockpit (treasury cash, burn, runway, open risks, and board briefing).",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "smb_insights",
                "description": "Dashboard insights: monthly cash flow (paid, due, expenses), receivables aging, expense/asset/contract rollups, value per client, cash trend and task/onboarding completion.",
                "inputSchema": {
                    "type": "object",
                    "properties": { "months": { "type": "integer", "minimum": 1, "maximum": 120 } }
                }
            },
            {
                "name": "smb_assistant_context",
                "description": "Plain-text business context for the active role (only sections the role may view), as SMBCraft's assistant sends it to a model.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "smb_save_snapshot",
                "description": "Save a timestamped CEO executive snapshot to SQLite.",
                "inputSchema": {
                    "type": "object",
                    "properties": { "note": { "type": "string" } }
                }
            },
            {
                "name": "smb_list_clients",
                "description": "List all clients in SMBCraft.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "smb_list_invoices",
                "description": "List all invoices in SMBCraft.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "smb_list_expenses",
                "description": "List all expenses in SMBCraft.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "smb_list_contracts",
                "description": "List all contracts in SMBCraft.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "smb_list_tasks",
                "description": "List all operational tasks in SMBCraft.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "smb_list_accounts",
                "description": "List all bank and cash accounts in SMBCraft.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "smb_list_assets",
                "description": "List all registered company assets in SMBCraft.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "smb_list_members",
                "description": "List all team members and contractors in SMBCraft.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "smb_list_wiki_pages",
                "description": "List all internal wiki SOP pages in SMBCraft.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "smb_list_products",
                "description": "List all catalog products and stock levels in SMBCraft.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "smb_list_snapshots",
                "description": "List all saved CEO executive snapshots in SMBCraft.",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "smb_toggle_task",
                "description": "Toggle a task done/open state by id.",
                "inputSchema": {
                    "type": "object",
                    "required": ["id"],
                    "properties": { "id": { "type": "string" } }
                }
            },
            {
                "name": "smb_adjust_stock",
                "description": "Adjust a catalog product stock_qty by delta_qty.",
                "inputSchema": {
                    "type": "object",
                    "required": ["id", "delta_qty"],
                    "properties": {
                        "id": { "type": "string" },
                        "delta_qty": { "type": "integer" }
                    }
                }
            }
        ]
    })
}

fn call_mcp_tool(engine: &mut SmbEngine, name: &str, args: &Value) -> Value {
    let cmd = match name {
        "smb_status" => Command::Status,
        "smb_summary" => Command::Summary,
        "smb_add_client" => Command::AddClient {
            id: None,
            name: args["name"].as_str().unwrap_or_default().to_string(),
            company: args["company"].as_str().map(str::to_string),
            email: args["email"].as_str().map(str::to_string),
            notes: args["notes"].as_str().map(str::to_string),
        },
        "smb_add_invoice" => Command::AddInvoice {
            id: None,
            client_id: args["client_id"].as_str().unwrap_or_default().to_string(),
            title: args["title"].as_str().unwrap_or_default().to_string(),
            amount_cents: args["amount_cents"].as_i64().unwrap_or(0),
            due_date: args["due_date"].as_str().map(str::to_string),
        },
        "smb_mark_invoice_paid" => Command::MarkInvoicePaid {
            id: args["id"].as_str().unwrap_or_default().to_string(),
        },
        "smb_add_expense" => Command::AddExpense {
            id: None,
            vendor: args["vendor"].as_str().unwrap_or_default().to_string(),
            category: args["category"].as_str().unwrap_or("General").to_string(),
            amount_cents: args["amount_cents"].as_i64().unwrap_or(0),
            date: None,
            deductible: args["deductible"].as_bool(),
            notes: None,
        },
        "smb_add_contract" => Command::AddContract {
            id: None,
            client_id: args["client_id"].as_str().unwrap_or_default().to_string(),
            title: args["title"].as_str().unwrap_or_default().to_string(),
            value_cents: args["value_cents"].as_i64().unwrap_or(0),
            renewal_date: None,
        },
        "smb_add_task" => Command::AddTask {
            id: None,
            title: args["title"].as_str().unwrap_or_default().to_string(),
            project: args["project"].as_str().map(str::to_string),
            priority: args["priority"].as_str().map(TaskPriority::from_str_lossy),
        },
        "smb_send_invoice" => Command::SendInvoice {
            id: args["id"].as_str().unwrap_or_default().to_string(),
        },
        "smb_complete_contract" => Command::CompleteContract {
            id: args["id"].as_str().unwrap_or_default().to_string(),
        },
        "smb_delete_expense" => Command::DeleteExpense {
            id: args["id"].as_str().unwrap_or_default().to_string(),
        },
        "smb_delete_client" => Command::DeleteClient {
            id: args["id"].as_str().unwrap_or_default().to_string(),
        },
        "smb_search" => Command::SearchAll {
            query: args["query"].as_str().unwrap_or_default().to_string(),
        },
        "smb_export_csv" => Command::ExportCsv {
            entity: args["entity"].as_str().unwrap_or_default().to_string(),
        },
        "smb_add_account" => Command::AddAccount {
            id: None,
            name: args["name"].as_str().unwrap_or_default().to_string(),
            institution: args["institution"].as_str().map(str::to_string),
            balance_cents: args["balance_cents"].as_i64().unwrap_or(0),
        },
        "smb_add_asset" => Command::AddAsset {
            id: None,
            name: args["name"].as_str().unwrap_or_default().to_string(),
            category: args["category"].as_str().map(str::to_string),
            serial: args["serial"].as_str().map(str::to_string),
            value_cents: args["value_cents"].as_i64().unwrap_or(0),
            assigned_to: None,
        },
        "smb_add_member" => Command::AddMember {
            id: None,
            name: args["name"].as_str().unwrap_or_default().to_string(),
            role: args["role"].as_str().map(str::to_string),
            hourly_rate_cents: args["hourly_rate_cents"].as_i64().unwrap_or(0),
        },
        "smb_add_wiki_page" => Command::AddWikiPage {
            id: None,
            title: args["title"].as_str().unwrap_or_default().to_string(),
            category: args["category"].as_str().map(str::to_string),
            body: args["body"].as_str().unwrap_or_default().to_string(),
        },
        "smb_add_product" => Command::AddProduct {
            id: None,
            sku: args["sku"].as_str().unwrap_or_default().to_string(),
            name: args["name"].as_str().unwrap_or_default().to_string(),
            unit_price_cents: args["unit_price_cents"].as_i64().unwrap_or(0),
            stock_qty: args["stock_qty"].as_i64().unwrap_or(0),
        },
        "smb_executive_cockpit" => Command::ExecutiveCockpit,
        "smb_insights" => Command::Insights {
            months: args["months"].as_u64().map(|m| m.min(120) as u32),
        },
        "smb_assistant_context" => Command::AssistantContext,
        "smb_save_snapshot" => Command::SaveSnapshot {
            note: args["note"].as_str().map(str::to_string),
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
        "smb_toggle_task" => Command::ToggleTask {
            id: args["id"].as_str().unwrap_or_default().to_string(),
        },
        "smb_adjust_stock" => Command::AdjustStock {
            id: args["id"].as_str().unwrap_or_default().to_string(),
            delta_qty: args["delta_qty"].as_i64().unwrap_or(0),
        },
        other => {
            return json!({
                "isError": true,
                "content": [{ "type": "text", "text": format!("Unknown tool: {other}") }]
            });
        }
    };

    let result = dispatch(engine, cmd);
    let is_err = !result["ok"].as_bool().unwrap_or(false);
    let text = serde_json::to_string_pretty(&result).unwrap_or_else(|_| result.to_string());
    json!({
        "isError": is_err,
        "content": [{ "type": "text", "text": text }]
    })
}

pub fn process_jsonrpc_line(engine: &mut SmbEngine, line: &str) -> Option<Value> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let req: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(err) => {
            return Some(json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": format!("Parse error: {err}") }
            }));
        }
    };

    let id = req.get("id").cloned();
    let method = req["method"].as_str().unwrap_or("");
    let req_id = id?;

    let response = match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "protocolVersion": "2026-07-28",
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": "smbcraft-mcp", "version": env!("CARGO_PKG_VERSION") }
            }
        }),
        "ping" => json!({ "jsonrpc": "2.0", "id": req_id, "result": {} }),
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": mcp_tools_list()
        }),
        "tools/call" => {
            let name = req["params"]["name"].as_str().unwrap_or("");
            let args = &req["params"]["arguments"];
            let result = call_mcp_tool(engine, name, args);
            json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": result
            })
        }
        other => json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "error": { "code": -32601, "message": format!("Method not found: {other}") }
        }),
    };

    Some(response)
}

fn run_mcp_stdio(engine: &mut SmbEngine, db_path: Option<&Path>) -> io::Result<()> {
    eprintln!("smbcraft-mcp stdio server listening (protocol 2026-07-28)");
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();

    for line_res in stdin.lock().lines() {
        let line = line_res?;
        if let Some(resp) = process_jsonrpc_line(engine, &line) {
            if let Some(path) = db_path {
                if let Err(err) = engine.save_db(path) {
                    eprintln!("Failed to persist db {}: {err}", path.display());
                }
            }
            let serialized = serde_json::to_string(&resp)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            writeln!(stdout, "{serialized}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

fn main() {
    let cli = Cli::parse();
    let db_path = cli
        .db
        .clone()
        .unwrap_or_else(smbcraft_core::db::default_db_path);
    let mut engine = match SmbEngine::open_or_seed(&db_path) {
        Ok(eng) => eng,
        Err(err) => {
            eprintln!("Failed to open db {}: {err}", db_path.display());
            SmbEngine::new_with_demo()
        }
    };

    let raw_role = cli
        .role
        .clone()
        .or_else(|| std::env::var("SMBCRAFT_ROLE").ok());
    if let Some(raw) = raw_role {
        match Role::from_str_strict(&raw) {
            Some(r) => engine.set_role(r),
            None => {
                eprintln!("Invalid role '{raw}' (expected: ceo, finance, ops, stockroom, viewer)");
                std::process::exit(2);
            }
        }
    }

    if matches!(
        cli.command,
        CliCommand::Ask { .. } | CliCommand::AiModels | CliCommand::AiSettings { .. }
    ) {
        std::process::exit(run_ai_command(&cli.command, &engine, &db_path, cli.json));
    }

    if let CliCommand::Mcp = cli.command {
        if let Err(err) = run_mcp_stdio(&mut engine, Some(db_path.as_path())) {
            eprintln!("MCP stdio error: {err}");
            std::process::exit(1);
        }
        return;
    }

    let is_write = matches!(
        cli.command,
        CliCommand::AddClient { .. }
            | CliCommand::DeleteClient { .. }
            | CliCommand::AddInvoice { .. }
            | CliCommand::SendInvoice { .. }
            | CliCommand::PayInvoice { .. }
            | CliCommand::AddExpense { .. }
            | CliCommand::DeleteExpense { .. }
            | CliCommand::AddContract { .. }
            | CliCommand::CompleteContract { .. }
            | CliCommand::AddTask { .. }
            | CliCommand::ToggleTask { .. }
            | CliCommand::AddAccount { .. }
            | CliCommand::AddAsset { .. }
            | CliCommand::AddMember { .. }
            | CliCommand::AddWiki { .. }
            | CliCommand::AddProduct { .. }
            | CliCommand::AdjustStock { .. }
            | CliCommand::SaveSnapshot { .. }
    );

    let core_cmd = match cli.command {
        CliCommand::Status => Command::Status,
        CliCommand::Summary => Command::Summary,
        CliCommand::Clients => Command::ListClients,
        CliCommand::Invoices => Command::ListInvoices,
        CliCommand::Expenses => Command::ListExpenses,
        CliCommand::Contracts => Command::ListContracts,
        CliCommand::Tasks => Command::ListTasks,
        CliCommand::Accounts => Command::ListAccounts,
        CliCommand::Assets => Command::ListAssets,
        CliCommand::Members => Command::ListMembers,
        CliCommand::Wiki => Command::ListWikiPages,
        CliCommand::Products => Command::ListProducts,
        CliCommand::Cockpit => Command::ExecutiveCockpit,
        CliCommand::Snapshots => Command::ListSnapshots,
        CliCommand::Search { query } => Command::SearchAll { query },
        CliCommand::ExportCsv { entity } => Command::ExportCsv { entity },
        CliCommand::AddClient {
            name,
            company,
            email,
            notes,
        } => Command::AddClient {
            id: None,
            name,
            company,
            email,
            notes,
        },
        CliCommand::DeleteClient { id } => Command::DeleteClient { id },
        CliCommand::AddInvoice {
            client_id,
            title,
            amount_cents,
            due_date,
        } => Command::AddInvoice {
            id: None,
            client_id,
            title,
            amount_cents,
            due_date,
        },
        CliCommand::SendInvoice { id } => Command::SendInvoice { id },
        CliCommand::PayInvoice { id } => Command::MarkInvoicePaid { id },
        CliCommand::AddExpense {
            vendor,
            category,
            amount_cents,
            non_deductible,
        } => Command::AddExpense {
            id: None,
            vendor,
            category,
            amount_cents,
            date: None,
            deductible: Some(!non_deductible),
            notes: None,
        },
        CliCommand::DeleteExpense { id } => Command::DeleteExpense { id },
        CliCommand::AddContract {
            client_id,
            title,
            value_cents,
            renewal_date,
        } => Command::AddContract {
            id: None,
            client_id,
            title,
            value_cents,
            renewal_date,
        },
        CliCommand::CompleteContract { id } => Command::CompleteContract { id },
        CliCommand::AddTask {
            title,
            project,
            priority,
        } => Command::AddTask {
            id: None,
            title,
            project,
            priority: priority.as_deref().map(TaskPriority::from_str_lossy),
        },
        CliCommand::ToggleTask { id } => Command::ToggleTask { id },
        CliCommand::AddAccount {
            name,
            institution,
            balance_cents,
        } => Command::AddAccount {
            id: None,
            name,
            institution,
            balance_cents,
        },
        CliCommand::AddAsset {
            name,
            category,
            serial,
            value_cents,
        } => Command::AddAsset {
            id: None,
            name,
            category,
            serial,
            value_cents,
            assigned_to: None,
        },
        CliCommand::AddMember {
            name,
            role,
            hourly_rate_cents,
        } => Command::AddMember {
            id: None,
            name,
            role,
            hourly_rate_cents,
        },
        CliCommand::AddWiki {
            title,
            category,
            body,
        } => Command::AddWikiPage {
            id: None,
            title,
            category,
            body,
        },
        CliCommand::AddProduct {
            sku,
            name,
            unit_price_cents,
            stock_qty,
        } => Command::AddProduct {
            id: None,
            sku,
            name,
            unit_price_cents,
            stock_qty,
        },
        CliCommand::AdjustStock { id, delta_qty } => Command::AdjustStock { id, delta_qty },
        CliCommand::SaveSnapshot { note } => Command::SaveSnapshot { note },
        CliCommand::Insights { months } => Command::Insights {
            months: Some(months),
        },
        CliCommand::Context => Command::AssistantContext,
        CliCommand::Mcp
        | CliCommand::Ask { .. }
        | CliCommand::AiModels
        | CliCommand::AiSettings { .. } => return,
    };

    let res = dispatch(&mut engine, core_cmd);
    if is_write && res["ok"].as_bool() == Some(true) {
        if let Err(err) = engine.save_db(&db_path) {
            eprintln!("Failed to persist db {}: {err}", db_path.display());
            std::process::exit(1);
        }
    }
    if cli.json {
        if let Ok(text) = serde_json::to_string(&res) {
            println!("{text}");
        }
    } else if let Ok(text) = serde_json::to_string_pretty(&res) {
        println!("{text}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_initialize_and_tools_list_protocol() {
        let mut engine = SmbEngine::new_with_demo();
        let init_req = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
        let init_resp = process_jsonrpc_line(&mut engine, init_req);
        assert!(init_resp.is_some());
        if let Some(v) = init_resp {
            assert_eq!(v["result"]["protocolVersion"], "2026-07-28");
            assert_eq!(v["result"]["serverInfo"]["name"], "smbcraft-mcp");
        }

        let list_req = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#;
        let list_resp = process_jsonrpc_line(&mut engine, list_req);
        assert!(list_resp.is_some());
        if let Some(v) = list_resp {
            let count = v["result"]["tools"].as_array().map(Vec::len).unwrap_or(0);
            assert_eq!(count, 36);
        }
    }

    #[test]
    fn mcp_insights_and_context_respect_the_role() {
        let mut engine = SmbEngine::new_with_demo();
        let call = |name: &str| {
            format!(
                r#"{{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{{"name":"{name}","arguments":{{"months":3}}}}}}"#
            )
        };
        let ins = process_jsonrpc_line(&mut engine, &call("smb_insights")).unwrap_or_default();
        assert_eq!(ins["result"]["isError"], false);
        let text = ins["result"]["content"][0]["text"].as_str().unwrap_or("");
        assert!(text.contains("receivables_aging") && text.contains("monthly_flow"));

        engine.set_role(Role::Stockroom);
        let denied = process_jsonrpc_line(&mut engine, &call("smb_insights")).unwrap_or_default();
        assert_eq!(denied["result"]["isError"], true);
        let ctx =
            process_jsonrpc_line(&mut engine, &call("smb_assistant_context")).unwrap_or_default();
        let ctx_text = ctx["result"]["content"][0]["text"].as_str().unwrap_or("");
        assert!(ctx_text.contains("Catalog") && !ctx_text.contains("## Invoices"));
    }

    #[test]
    fn ai_preset_names_parse_loosely() {
        assert_eq!(
            parse_preset("LM Studio"),
            Some(smbcraft_ai::Preset::LmStudio)
        );
        assert_eq!(
            parse_preset("open-router"),
            Some(smbcraft_ai::Preset::OpenRouter)
        );
        assert_eq!(parse_preset("claude"), Some(smbcraft_ai::Preset::Anthropic));
        assert_eq!(parse_preset("nope"), None);
    }

    #[test]
    fn mcp_tool_call_summary_and_invoice() {
        let mut engine = SmbEngine::new_with_demo();
        let sum_req = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"smb_summary","arguments":{}}}"#;
        let sum_resp = process_jsonrpc_line(&mut engine, sum_req);
        assert!(sum_resp.is_some());
        if let Some(v) = sum_resp {
            assert_eq!(v["result"]["isError"], false);
        }

        let inv_req = r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"smb_add_invoice","arguments":{"client_id":"cli_tuw","title":"MCP Invoice","amount_cents":50000}}}"#;
        let inv_resp = process_jsonrpc_line(&mut engine, inv_req);
        assert!(inv_resp.is_some());
        if let Some(v) = inv_resp {
            assert_eq!(v["result"]["isError"], false);
        }
    }

    #[test]
    fn mcp_notification_produces_no_output() {
        let mut engine = SmbEngine::new_with_demo();
        let notif = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
        assert!(process_jsonrpc_line(&mut engine, notif).is_none());
    }

    #[test]
    fn mcp_blank_line_returns_none() {
        let mut engine = SmbEngine::new_with_demo();
        assert!(process_jsonrpc_line(&mut engine, "   \n").is_none());
    }

    #[test]
    fn mcp_malformed_json_returns_parse_error() {
        let mut engine = SmbEngine::new_with_demo();
        let resp = process_jsonrpc_line(&mut engine, "{not json");
        assert!(resp.is_some());
        if let Some(v) = resp {
            assert_eq!(v["error"]["code"], -32700);
        }
    }

    #[test]
    fn mcp_unknown_method_returns_method_not_found() {
        let mut engine = SmbEngine::new_with_demo();
        let resp = process_jsonrpc_line(&mut engine, r#"{"jsonrpc":"2.0","id":9,"method":"foo"}"#);
        assert!(resp.is_some());
        if let Some(v) = resp {
            assert_eq!(v["error"]["code"], -32601);
        }
    }

    #[test]
    fn mcp_ping_returns_empty_object() {
        let mut engine = SmbEngine::new_with_demo();
        let resp =
            process_jsonrpc_line(&mut engine, r#"{"jsonrpc":"2.0","id":10,"method":"ping"}"#);
        assert!(resp.is_some());
        if let Some(v) = resp {
            assert_eq!(v["result"], json!({}));
        }
    }

    #[test]
    fn mcp_unknown_tool_returns_is_error_true() {
        let mut engine = SmbEngine::new_with_demo();
        let req = r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"nope","arguments":{}}}"#;
        let resp = process_jsonrpc_line(&mut engine, req);
        assert!(resp.is_some());
        if let Some(v) = resp {
            assert_eq!(v["result"]["isError"], true);
        }
    }

    #[test]
    fn mcp_status_tool_returns_ok() {
        let mut engine = SmbEngine::new_with_demo();
        let req = r#"{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"smb_status","arguments":{}}}"#;
        let resp = process_jsonrpc_line(&mut engine, req);
        assert!(resp.is_some());
        if let Some(v) = resp {
            assert_eq!(v["result"]["isError"], false);
        }
    }

    #[test]
    fn mcp_client_contract_expense_task_and_pay_sequence() {
        let mut engine = SmbEngine::new_with_demo();
        for (id, name, args) in [
            (20, "smb_add_client", json!({"name": "MCP Client"})),
            (
                21,
                "smb_add_expense",
                json!({"vendor": "MCP Vendor", "category": "Ops", "amount_cents": 2500}),
            ),
            (
                22,
                "smb_add_contract",
                json!({"client_id": "cli_tuw", "title": "MCP Contract", "value_cents": 10000}),
            ),
            (
                23,
                "smb_add_task",
                json!({"title": "MCP Task", "priority": "high"}),
            ),
            (24, "smb_mark_invoice_paid", json!({"id": "inv_2026_002"})),
        ] {
            let req = json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "tools/call",
                "params": { "name": name, "arguments": args }
            })
            .to_string();
            let resp = process_jsonrpc_line(&mut engine, &req);
            assert!(resp.is_some());
            if let Some(v) = resp {
                assert_eq!(v["result"]["isError"], false);
            }
        }
    }

    #[test]
    fn mcp_send_invoice_and_complete_contract_succeed() {
        let mut engine = SmbEngine::new_with_demo();
        for (id, name, args) in [
            (30, "smb_send_invoice", json!({"id": "inv_2026_003"})),
            (31, "smb_complete_contract", json!({"id": "ctr_002"})),
        ] {
            let req = json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "tools/call",
                "params": { "name": name, "arguments": args }
            })
            .to_string();
            let resp = process_jsonrpc_line(&mut engine, &req);
            assert!(resp.is_some());
            if let Some(v) = resp {
                assert_eq!(v["result"]["isError"], false);
            }
        }
    }

    #[test]
    fn mcp_export_csv_valid_and_invalid_entity() {
        let mut engine = SmbEngine::new_with_demo();
        let ok_req = json!({
            "jsonrpc": "2.0",
            "id": 32,
            "method": "tools/call",
            "params": { "name": "smb_export_csv", "arguments": { "entity": "invoices" } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &ok_req) {
            assert_eq!(v["result"]["isError"], false);
        }
        let bad_req = json!({
            "jsonrpc": "2.0",
            "id": 33,
            "method": "tools/call",
            "params": { "name": "smb_export_csv", "arguments": { "entity": "invalid" } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &bad_req) {
            assert_eq!(v["result"]["isError"], true);
        }
    }

    #[test]
    fn mcp_search_valid_and_empty_query() {
        let mut engine = SmbEngine::new_with_demo();
        let ok_req = json!({
            "jsonrpc": "2.0",
            "id": 34,
            "method": "tools/call",
            "params": { "name": "smb_search", "arguments": { "query": "wien" } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &ok_req) {
            assert_eq!(v["result"]["isError"], false);
        }
        let bad_req = json!({
            "jsonrpc": "2.0",
            "id": 35,
            "method": "tools/call",
            "params": { "name": "smb_search", "arguments": { "query": "  " } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &bad_req) {
            assert_eq!(v["result"]["isError"], true);
        }
    }

    #[test]
    fn mcp_delete_expense_and_referenced_client() {
        let mut engine = SmbEngine::new_with_demo();
        let del_exp = json!({
            "jsonrpc": "2.0",
            "id": 36,
            "method": "tools/call",
            "params": { "name": "smb_delete_expense", "arguments": { "id": "exp_001" } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &del_exp) {
            assert_eq!(v["result"]["isError"], false);
        }
        let del_cli = json!({
            "jsonrpc": "2.0",
            "id": 37,
            "method": "tools/call",
            "params": { "name": "smb_delete_client", "arguments": { "id": "cli_tuw" } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &del_cli) {
            assert_eq!(v["result"]["isError"], true);
        }
    }

    #[test]
    fn mcp_delete_unreferenced_client_succeeds() {
        let mut engine = SmbEngine::new_with_demo();
        let add = json!({
            "jsonrpc": "2.0",
            "id": 38,
            "method": "tools/call",
            "params": { "name": "smb_add_client", "arguments": { "name": "Temp" } }
        })
        .to_string();
        assert!(process_jsonrpc_line(&mut engine, &add).is_some());
        let cid = engine
            .ws
            .clients
            .last()
            .map(|c| c.id.clone())
            .unwrap_or_default();
        let del = json!({
            "jsonrpc": "2.0",
            "id": 39,
            "method": "tools/call",
            "params": { "name": "smb_delete_client", "arguments": { "id": cid } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &del) {
            assert_eq!(v["result"]["isError"], false);
        }
    }

    #[test]
    fn mcp_send_invoice_missing_returns_error() {
        let mut engine = SmbEngine::new_with_demo();
        let req = json!({
            "jsonrpc": "2.0",
            "id": 40,
            "method": "tools/call",
            "params": { "name": "smb_send_invoice", "arguments": { "id": "nope" } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &req) {
            assert_eq!(v["result"]["isError"], true);
        }
    }

    #[test]
    fn mcp_complete_contract_missing_returns_error() {
        let mut engine = SmbEngine::new_with_demo();
        let req = json!({
            "jsonrpc": "2.0",
            "id": 41,
            "method": "tools/call",
            "params": { "name": "smb_complete_contract", "arguments": { "id": "nope" } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &req) {
            assert_eq!(v["result"]["isError"], true);
        }
    }

    #[test]
    fn mcp_mark_invoice_paid_missing_returns_error() {
        let mut engine = SmbEngine::new_with_demo();
        let req = json!({
            "jsonrpc": "2.0",
            "id": 42,
            "method": "tools/call",
            "params": { "name": "smb_mark_invoice_paid", "arguments": { "id": "nope" } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &req) {
            assert_eq!(v["result"]["isError"], true);
        }
    }

    #[test]
    fn mcp_add_client_empty_name_returns_error() {
        let mut engine = SmbEngine::new_with_demo();
        let req = json!({
            "jsonrpc": "2.0",
            "id": 43,
            "method": "tools/call",
            "params": { "name": "smb_add_client", "arguments": { "name": "  " } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &req) {
            assert_eq!(v["result"]["isError"], true);
        }
    }

    #[test]
    fn mcp_add_invoice_bad_client_returns_error() {
        let mut engine = SmbEngine::new_with_demo();
        let req = json!({
            "jsonrpc": "2.0",
            "id": 44,
            "method": "tools/call",
            "params": { "name": "smb_add_invoice", "arguments": { "client_id": "nope", "title": "T", "amount_cents": 100 } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &req) {
            assert_eq!(v["result"]["isError"], true);
        }
    }

    #[test]
    fn mcp_folded_in_pillars_tools_succeed() {
        let mut engine = SmbEngine::new_with_demo();
        for (id, name, args) in [
            (
                50,
                "smb_add_account",
                json!({"name": "Reserve", "balance_cents": 50000}),
            ),
            (
                51,
                "smb_add_asset",
                json!({"name": "Printer", "value_cents": 30000}),
            ),
            (
                52,
                "smb_add_member",
                json!({"name": "Max", "hourly_rate_cents": 9500}),
            ),
            (
                53,
                "smb_add_wiki_page",
                json!({"title": "Onboarding", "body": "Welcome"}),
            ),
            (
                54,
                "smb_add_product",
                json!({"sku": "KIT-2", "name": "Sensor Kit", "unit_price_cents": 9900, "stock_qty": 10}),
            ),
        ] {
            let req = json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "tools/call",
                "params": { "name": name, "arguments": args }
            })
            .to_string();
            let resp = process_jsonrpc_line(&mut engine, &req);
            assert!(resp.is_some());
            if let Some(v) = resp {
                assert_eq!(v["result"]["isError"], false);
            }
        }
    }

    #[test]
    fn mcp_executive_cockpit_and_save_snapshot_succeed() {
        let mut engine = SmbEngine::new_with_demo();
        let c_req = json!({
            "jsonrpc": "2.0",
            "id": 60,
            "method": "tools/call",
            "params": { "name": "smb_executive_cockpit", "arguments": {} }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &c_req) {
            assert_eq!(v["result"]["isError"], false);
        }

        let s_req = json!({
            "jsonrpc": "2.0",
            "id": 61,
            "method": "tools/call",
            "params": { "name": "smb_save_snapshot", "arguments": { "note": "Board check" } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &s_req) {
            assert_eq!(v["result"]["isError"], false);
        }
        assert_eq!(engine.ws.snapshots.len(), 2);
    }

    #[test]
    fn mcp_save_snapshot_without_note_succeeds() {
        let mut engine = SmbEngine::new_with_demo();
        let s_req = json!({
            "jsonrpc": "2.0",
            "id": 62,
            "method": "tools/call",
            "params": { "name": "smb_save_snapshot", "arguments": {} }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &s_req) {
            assert_eq!(v["result"]["isError"], false);
        }
    }

    #[test]
    fn mcp_cockpit_briefing_contains_treasury() {
        let mut engine = SmbEngine::new_with_demo();
        let c_req = json!({
            "jsonrpc": "2.0",
            "id": 63,
            "method": "tools/call",
            "params": { "name": "smb_executive_cockpit", "arguments": {} }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &c_req) {
            let txt = v["result"]["content"][0]["text"].as_str().unwrap_or("");
            assert!(txt.contains("Treasury Cash"));
        }
    }

    #[test]
    fn mcp_all_list_tools_and_toggle_adjust_succeed() {
        let mut engine = SmbEngine::new_with_demo();
        for (id, name) in [
            (70, "smb_list_clients"),
            (71, "smb_list_invoices"),
            (72, "smb_list_expenses"),
            (73, "smb_list_contracts"),
            (74, "smb_list_tasks"),
            (75, "smb_list_accounts"),
            (76, "smb_list_assets"),
            (77, "smb_list_members"),
            (78, "smb_list_wiki_pages"),
            (79, "smb_list_products"),
            (80, "smb_list_snapshots"),
        ] {
            let req = json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "tools/call",
                "params": { "name": name, "arguments": {} }
            })
            .to_string();
            if let Some(v) = process_jsonrpc_line(&mut engine, &req) {
                assert_eq!(v["result"]["isError"], false);
            }
        }

        let tog = json!({
            "jsonrpc": "2.0",
            "id": 81,
            "method": "tools/call",
            "params": { "name": "smb_toggle_task", "arguments": { "id": "tsk_001" } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &tog) {
            assert_eq!(v["result"]["isError"], false);
        }

        let adj = json!({
            "jsonrpc": "2.0",
            "id": 82,
            "method": "tools/call",
            "params": { "name": "smb_adjust_stock", "arguments": { "id": "prd_kit", "delta_qty": -2 } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &adj) {
            assert_eq!(v["result"]["isError"], false);
        }
    }

    #[test]
    fn mcp_stockroom_role_blocks_ceo_cockpit_allows_stock() {
        let mut engine = SmbEngine::new_with_demo();
        engine.set_role(Role::Stockroom);
        let cockpit = json!({
            "jsonrpc": "2.0",
            "id": 90,
            "method": "tools/call",
            "params": { "name": "smb_executive_cockpit", "arguments": {} }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &cockpit) {
            assert_eq!(v["result"]["isError"], true);
        }

        let stock = json!({
            "jsonrpc": "2.0",
            "id": 91,
            "method": "tools/call",
            "params": { "name": "smb_adjust_stock", "arguments": { "id": "prd_kit", "delta_qty": 1 } }
        })
        .to_string();
        if let Some(v) = process_jsonrpc_line(&mut engine, &stock) {
            assert_eq!(v["result"]["isError"], false);
        }
    }
}
