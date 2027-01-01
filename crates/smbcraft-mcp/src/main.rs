#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::todo)]
#![deny(clippy::unimplemented)]

use clap::{Parser, Subcommand};
use serde_json::{json, Value};
use smbcraft_core::auth::{Permission, Role};
use smbcraft_core::model::TaskPriority;
use smbcraft_core::{dispatch, Command, SmbEngine};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

mod backup_cli;
mod mcp_app;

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

    /// Access role (ceo, finance, ops, stockroom, viewer, bookkeeper, hr, tax_adviser). Also reads SMBCRAFT_ROLE.
    #[arg(long, global = true)]
    role: Option<String>,

    /// Output compact JSON
    #[arg(long, global = true, default_value_t = false)]
    json: bool,

    #[command(subcommand)]
    command: CliCommand,
}

#[derive(Subcommand, Debug)]
enum TimeAction {
    /// Log time for a team member
    Log {
        #[arg(long)]
        member: String,
        /// Time as 1:30, 1.5, 90m or 2h
        #[arg(long)]
        time: String,
        /// YYYY-MM-DD (default today)
        #[arg(long)]
        date: Option<String>,
        #[arg(long)]
        contract: Option<String>,
        #[arg(long)]
        client: Option<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        note: Option<String>,
        /// Not billable even with a client
        #[arg(long, default_value_t = false)]
        not_billable: bool,
    },
    /// Time entries, newest first
    List {
        #[arg(long)]
        member: Option<String>,
        #[arg(long)]
        from: Option<String>,
        #[arg(long)]
        to: Option<String>,
        #[arg(long, default_value_t = false)]
        unbilled: bool,
    },
    /// Hours per member, contract budgets, unbilled time per client
    Summary {
        #[arg(long)]
        from: Option<String>,
        #[arg(long)]
        to: Option<String>,
    },
    /// Turn a client's unbilled time into a Draft invoice
    Bill {
        #[arg(long)]
        client: String,
        #[arg(long)]
        until: Option<String>,
    },
    /// Delete an unbilled time entry
    Delete { id: String },
}

#[derive(Subcommand, Debug)]
enum ShopAction {
    /// Waiting, applied and rejected events of BillCraft, StockCraft and TaskCraft
    Status {
        /// Bus folder (default CRAFT_BIZ_BUS, else %LOCALAPPDATA%\craft-biz\bus)
        #[arg(long)]
        root: Option<String>,
    },
    /// Record what the crafts applied or rejected and start listening workflows
    Watch {
        #[arg(long)]
        root: Option<String>,
        /// Report what would happen and move nothing
        #[arg(long, default_value_t = false)]
        dry_run: bool,
    },
}

#[derive(Subcommand, Debug)]
enum CapTableAction {
    /// List shareholders, ownership %, and vested shares
    List,
    /// Add a founder / shareholder equity grant
    Add {
        #[arg(long)]
        name: String,
        #[arg(long)]
        role: Option<String>,
        #[arg(long)]
        shares: u64,
        #[arg(long, default_value_t = 48)]
        vesting_months: u32,
        #[arg(long, default_value_t = 12)]
        cliff_months: u32,
        #[arg(long, default_value_t = 0)]
        paid_in_cents: i64,
        #[arg(long, default_value_t = false)]
        eighty_three_b: bool,
    },
    /// Remove a shareholder grant by id
    Remove { id: String },
}

#[derive(Subcommand, Debug)]
enum SetupAction {
    /// Print legal-form orientation guides & checklists for AT, UK, or US
    Guide {
        #[arg(long)]
        country: Option<String>,
        #[arg(long)]
        mode: Option<String>,
    },
    /// Bootstrap SMBCraft workspace for a new company (tasks, wiki playbook, account)
    Bootstrap {
        #[arg(long)]
        name: String,
        /// AT, UK, or US
        #[arg(long)]
        country: String,
        /// solo or mates
        #[arg(long)]
        mode: String,
        /// e.g. at_epu, at_flexco, at_gmbh, uk_sole, uk_ltd, us_llc, us_multi_llc, us_de_ccorp
        #[arg(long)]
        form: String,
        #[arg(long)]
        currency: Option<String>,
        #[arg(long, default_value_t = false)]
        reset_demo: bool,
    },
}

#[derive(Subcommand, Debug)]
enum FleetAction {
    /// Live KPIs and online status across all 15 embedded omnibus craft databases
    Status {
        /// Optional directory holding sibling craft *.db files
        #[arg(long)]
        db_dir: Option<String>,
    },
    /// Cross-DB search across embedded omnibus craft SQLite databases
    Search {
        query: String,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long)]
        db_dir: Option<String>,
    },
    /// List all 15 embedded omnibus crafts, domains, and DB status
    Crafts {
        #[arg(long)]
        db_dir: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
enum FlowAction {
    /// List workflows with trigger, role, due state and last run
    List,
    /// Show one workflow and its steps
    Show { id: String },
    /// List the ready-made templates
    Templates,
    /// Add a workflow from a template
    Add { template: String },
    /// Create or replace a workflow from a JSON file
    Save { file: PathBuf },
    /// Delete a workflow (its runs stay in the history)
    Delete { id: String },
    /// Turn a workflow's trigger on
    Enable { id: String },
    /// Turn a workflow's trigger off (manual runs still work)
    Disable { id: String },
    /// Run a workflow; AI steps are answered by the configured provider
    Run {
        id: String,
        /// Approvals pass through and writing tools are only listed
        #[arg(long, default_value_t = false)]
        dry_run: bool,
        /// Leave AI steps waiting instead of calling the provider
        #[arg(long, default_value_t = false)]
        no_ai: bool,
    },
    /// Approve a run waiting for approval (not possible over MCP)
    Approve {
        run: String,
        #[arg(long, default_value_t = false)]
        no_ai: bool,
    },
    /// Reject a waiting run
    Reject { run: String },
    /// Answer a run waiting at an AI step with the configured provider
    Answer { run: String },
    /// Recent runs, newest first
    Runs {
        #[arg(long)]
        workflow: Option<String>,
    },
    /// One run with its log, waiting approval, prompts and outputs
    ShowRun { run: String },
    /// Start every due workflow
    Due {
        #[arg(long, default_value_t = false)]
        no_ai: bool,
    },
}

#[derive(Subcommand, Debug)]
enum CliCommand {
    /// Encrypted backups of all crafts: status, run, test, list, restore
    Backup {
        #[command(subcommand)]
        action: backup_cli::BackupAction,
    },
    /// List every command id and its parameters (the registry)
    Commands {
        /// Print the generated Markdown instead of JSON
        #[arg(long, default_value_t = false)]
        markdown: bool,
    },
    /// Run any command by id with JSON params, for example --params '{"title":"One"}'
    Execute {
        /// Command id, as printed by `commands`
        id: String,
        #[arg(long)]
        params: Option<String>,
    },
    /// Timesheets: log, list, summary, bill, delete
    Time {
        #[command(subcommand)]
        action: TimeAction,
    },
    /// Craft-biz bus of the embedded crafts: status, or watch what they applied
    #[command(alias = "shop")]
    Bus {
        #[command(subcommand)]
        action: ShopAction,
    },
    /// Omnibus 15-craft fleet: live status, cross-DB search, craft roster
    Fleet {
        #[command(subcommand)]
        action: FleetAction,
    },
    /// Company founding wizard (AT/UK/US, Solo/Startup): legal guides & workspace bootstrap
    Setup {
        #[command(subcommand)]
        action: SetupAction,
    },
    /// Co-founder cap table & 4-year vesting: list, add, remove
    CapTable {
        #[command(subcommand)]
        action: CapTableAction,
    },
    /// Workflows: list, show, templates, add, save, delete, run, approve, reject, runs
    Flows {
        #[command(subcommand)]
        action: FlowAction,
    },
    /// Print the MCP tool reference (arguments, roles, examples)
    Tools {
        /// Emit a Markdown table instead of plain text
        #[arg(long, default_value_t = false)]
        markdown: bool,
    },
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
    /// List what needs attention today, most pressing first (limited to the role)
    Attention,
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
    /// Set a client's postal address and VAT id, as invoices print them
    ClientAddress {
        id: String,
        #[arg(long)]
        street: String,
        #[arg(long)]
        postcode: String,
        #[arg(long)]
        city: String,
        /// Two-letter country code, for example AT or DE
        #[arg(long)]
        country: String,
        /// The client's VAT id (needed for reverse charge and intra-EU invoices)
        #[arg(long)]
        uid: Option<String>,
    },
    /// Show your company as invoices print it and what is missing; with options, change those fields
    Company {
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        street: Option<String>,
        #[arg(long)]
        postcode: Option<String>,
        #[arg(long)]
        city: Option<String>,
        /// Two-letter country code
        #[arg(long)]
        country: Option<String>,
        /// Your VAT id (ATU...)
        #[arg(long)]
        uid: Option<String>,
        #[arg(long)]
        email: Option<String>,
        #[arg(long)]
        iban: Option<String>,
        /// For example GmbH, FlexCo, e.U., Einzelunternehmen
        #[arg(long)]
        legal_form: Option<String>,
        #[arg(long)]
        seat: Option<String>,
        #[arg(long)]
        register_number: Option<String>,
        #[arg(long)]
        register_court: Option<String>,
        /// true for an exempt small business (no VAT on invoices), false otherwise
        #[arg(long)]
        small_business: Option<bool>,
    },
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
        /// 20, 13, 10, reverse_charge, intra_eu or export (default: 20, or none for a small business)
        #[arg(long)]
        tax: Option<String>,
        /// The amount is net; without this it is the total the client pays
        #[arg(long, default_value_t = false)]
        net: bool,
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
        /// 20, 13, 10, 0, reverse_charge or intra_eu (default: chosen from category and vendor country)
        #[arg(long)]
        tax: Option<String>,
        /// Two-letter country code of the vendor (default: Austria)
        #[arg(long)]
        vendor_country: Option<String>,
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
/// Leave out the bulky grounding text when showing a run.
fn run_report(run: &Value) -> Value {
    let mut r = run.clone();
    if let Some(ctx) = r.get_mut("context").and_then(Value::as_object_mut) {
        ctx.remove("context");
    }
    r
}

/// Answer AI steps with the configured provider until the run moves past them.
fn drive_ai(engine: &mut SmbEngine, db_path: &Path, mut run: Value) -> Value {
    let settings = smbcraft_ai::load(&smbcraft_ai::settings_path(db_path));
    for _ in 0..20 {
        if run["status"] != "awaiting_ai" {
            break;
        }
        let prompts: Vec<String> = run["prompts"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| p.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        eprintln!(
            "Asking {} for {} prompt(s)...",
            settings.model,
            prompts.len()
        );
        match smbcraft_ai::complete_all_env(&settings, &prompts) {
            Ok(answers) => {
                let id = run["id"].as_str().unwrap_or_default().to_string();
                let res = dispatch(engine, Command::AnswerRun { id, answers });
                if res["ok"] != true {
                    eprintln!("{}", res["error"]);
                    break;
                }
                run = res["data"]["run"].clone();
            }
            Err(e) => {
                eprintln!("AI step left waiting: {e}");
                break;
            }
        }
    }
    run
}

fn run_flow_command(
    action: &FlowAction,
    engine: &mut SmbEngine,
    db_path: &Path,
    compact: bool,
) -> i32 {
    let cmd = match action {
        FlowAction::List => Command::ListWorkflows,
        FlowAction::Show { id } => Command::GetWorkflow { id: id.clone() },
        FlowAction::Templates => Command::WorkflowTemplates,
        FlowAction::Add { template } => Command::AddWorkflowFromTemplate {
            template: template.clone(),
        },
        FlowAction::Save { file } => {
            let parsed = std::fs::read_to_string(file)
                .map_err(|e| e.to_string())
                .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()));
            match parsed {
                Ok(workflow) => Command::SaveWorkflow { workflow },
                Err(e) => {
                    eprintln!("Cannot read workflow {}: {e}", file.display());
                    return 1;
                }
            }
        }
        FlowAction::Delete { id } => Command::DeleteWorkflow { id: id.clone() },
        FlowAction::Enable { id } => Command::SetWorkflowEnabled {
            id: id.clone(),
            enabled: true,
        },
        FlowAction::Disable { id } => Command::SetWorkflowEnabled {
            id: id.clone(),
            enabled: false,
        },
        FlowAction::Run { id, dry_run, .. } => Command::RunWorkflow {
            id: id.clone(),
            dry_run: *dry_run,
        },
        FlowAction::Approve { run, .. } => Command::ApproveRun { id: run.clone() },
        FlowAction::Reject { run } => Command::RejectRun { id: run.clone() },
        FlowAction::Answer { run } | FlowAction::ShowRun { run } => {
            Command::GetRun { id: run.clone() }
        }
        FlowAction::Runs { workflow } => Command::ListRuns {
            workflow_id: workflow.clone(),
        },
        FlowAction::Due { .. } => Command::RunDueWorkflows,
    };
    let mut res = dispatch(engine, cmd);
    let use_ai = match action {
        FlowAction::Run { no_ai, .. }
        | FlowAction::Approve { no_ai, .. }
        | FlowAction::Due { no_ai } => !no_ai,
        FlowAction::Answer { .. } => true,
        _ => false,
    };
    if res["ok"] == true && use_ai {
        if let Some(run) = res["data"].get("run").cloned() {
            res["data"]["run"] = drive_ai(engine, db_path, run);
        }
        if let Some(started) = res["data"]["started"].as_array().cloned() {
            let mut done = Vec::new();
            for s in started {
                let id = s["id"].as_str().unwrap_or_default().to_string();
                let full = dispatch(engine, Command::GetRun { id });
                done.push(drive_ai(engine, db_path, full["data"]["run"].clone())["status"].clone());
            }
            res["data"]["statuses_after_ai"] = Value::Array(done);
        }
    }
    if let Some(run) = res["data"].get("run").cloned() {
        res["data"]["run"] = run_report(&run);
    }
    if let Err(e) = engine.save_db(db_path) {
        eprintln!("Not saved to {}: {e}", db_path.display());
        print_value(&res, compact);
        return 1;
    }
    print_value(&res, compact);
    if res["ok"] == true {
        0
    } else {
        1
    }
}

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
    let mut list = smbcraft_core::tools::tools_list_json();
    if let Some(arr) = list.get_mut("tools").and_then(Value::as_array_mut) {
        arr.push(mcp_app::tool_spec());
        arr.push(json!({
            "name": "smb_commands",
            "description": "Every SMBCraft command id an agent may run, with its label, parameter names and whether it destroys data. Run one with smb_execute.",
            "inputSchema": { "type": "object", "properties": {} }
        }));
        arr.push(json!({
            "name": "smb_execute",
            "description": "Run a SMBCraft command by id, including the commands the typed tools do not cover. Approving a workflow run and clearing the company's records are refused: a person does that.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Command id, for example add_invoice" },
                    "params": { "type": "object", "description": "The command's parameters, as smb_commands lists them" }
                },
                "required": ["id"]
            }
        }));
    }
    list
}

fn tool_result(result: Value) -> Value {
    let is_err = !result["ok"].as_bool().unwrap_or(false);
    let text = serde_json::to_string_pretty(&result).unwrap_or_else(|_| result.to_string());
    json!({
        "isError": is_err,
        "content": [{ "type": "text", "text": text }]
    })
}

/// Run a command for an agent, unless it is a person's decision.
fn run_for_agent(engine: &mut SmbEngine, command: Command) -> Value {
    match smbcraft_core::registry::person_only(&command) {
        Some(why) => tool_result(json!({ "ok": false, "error": why })),
        None => tool_result(dispatch(engine, command)),
    }
}

fn call_mcp_tool(engine: &mut SmbEngine, name: &str, args: &Value) -> Value {
    if name == mcp_app::TOOL_NAME {
        return mcp_app::call_dashboard(engine);
    }
    if name == "smb_commands" {
        let commands: Vec<_> = smbcraft_core::registry::COMMANDS
            .iter()
            .filter(|c| !smbcraft_core::registry::PERSON_ONLY.contains(&c.id))
            .collect();
        let text = serde_json::to_string_pretty(&json!({ "commands": commands }))
            .unwrap_or_else(|_| "{}".to_string());
        return json!({ "isError": false, "content": [{ "type": "text", "text": text }] });
    }
    if name == "smb_execute" {
        let id = args["id"].as_str().unwrap_or("");
        let params = args.get("params").cloned().unwrap_or(Value::Null);
        return match smbcraft_core::registry::parse(id, &params) {
            Ok(command) => run_for_agent(engine, command),
            Err(message) => {
                json!({ "isError": true, "content": [{ "type": "text", "text": message }] })
            }
        };
    }
    let cmd = match smbcraft_core::tools::command_for(name, args) {
        Ok(cmd) => cmd,
        Err(msg) => {
            return json!({
                "isError": true,
                "content": [{ "type": "text", "text": msg }]
            });
        }
    };

    run_for_agent(engine, cmd)
}

/// Newest MCP revision this server speaks.
const PROTOCOL_VERSION: &str = "2026-07-28";
/// Revisions this server can answer in. On `initialize` the client's requested version is
/// echoed when listed, else [`PROTOCOL_VERSION`] (MCP version negotiation, as in devcraft).
/// Claude Code rejected a fixed 2026-07-28 reply ("protocol version is not supported"), BUG-098.
const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &[
    PROTOCOL_VERSION,
    "2025-11-25",
    "2025-06-18",
    "2025-03-26",
    "2024-11-05",
];

fn negotiate_protocol(params: Option<&serde_json::Value>) -> &'static str {
    let asked = params
        .and_then(|p| p.get("protocolVersion"))
        .and_then(serde_json::Value::as_str);
    SUPPORTED_PROTOCOL_VERSIONS
        .iter()
        .copied()
        .find(|v| Some(*v) == asked)
        .unwrap_or(PROTOCOL_VERSION)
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
                "protocolVersion": negotiate_protocol(req.get("params")),
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "listChanged": false }
                },
                "serverInfo": { "name": "smbcraft-mcp", "version": env!("CARGO_PKG_VERSION") }
            }
        }),
        "ping" => json!({ "jsonrpc": "2.0", "id": req_id, "result": {} }),
        "resources/list" => json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": mcp_app::resources_list()
        }),
        "resources/read" => {
            let uri = req["params"]["uri"].as_str().unwrap_or("");
            match mcp_app::resource_read(uri) {
                Ok(result) => json!({ "jsonrpc": "2.0", "id": req_id, "result": result }),
                Err((code, message)) => json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "error": { "code": code, "message": message }
                }),
            }
        }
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
        if let Some(resp) = handle_line(engine, db_path, &line) {
            let serialized = serde_json::to_string(&resp)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            writeln!(stdout, "{serialized}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

/// One request against the database: load what another program saved since
/// the last request, run the request, and save if it changed SMBCraft's
/// records. A request the database could not be read for, or whose change
/// could not be saved, is answered with an error and leaves the records as
/// they were. Read-only requests write nothing.
fn handle_line(engine: &mut SmbEngine, db_path: Option<&Path>, line: &str) -> Option<Value> {
    let Some(path) = db_path else {
        return process_jsonrpc_line(engine, line);
    };
    if let Err(err) = engine.refresh_if_changed(path) {
        return storage_error(
            line,
            &format!("The database could not be read, so nothing was done: {err}"),
        );
    }
    let before = engine.ws.clone();
    let resp = process_jsonrpc_line(engine, line);
    if engine.ws == before {
        return resp;
    }
    match engine.save_db(path) {
        Ok(()) => resp,
        Err(err) => {
            engine.ws = before;
            storage_error(
                line,
                &format!("SMBCraft's records were not saved, the change was dropped: {err}"),
            )
        }
    }
}

/// The reply to a request that failed at the database: a tool error for a
/// tool call, a JSON-RPC error otherwise, nothing for a notification.
fn storage_error(line: &str, message: &str) -> Option<Value> {
    let request = serde_json::from_str::<Value>(line).ok()?;
    let id = request.get("id")?.clone();
    if request["method"] == "tools/call" {
        return Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "isError": true, "content": [{ "type": "text", "text": message }] }
        }));
    }
    Some(json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": -32000, "message": message }
    }))
}

/// Open the database, linked to the embedded crafts' data (BillCraft,
/// StockCraft, TaskCraft) next to it, as the app does. A new database is an
/// empty company. There is no fallback to demo data: an engine that did not
/// load the file must never be saved over it.
fn open_engine(db_path: &Path) -> Result<SmbEngine, smbcraft_core::error::SmbError> {
    let mut engine = SmbEngine::open(db_path)?;
    engine.set_craft_links(Some(smbcraft_core::CraftLinks::for_smb_db(db_path)));
    Ok(engine)
}

/// Save after a command that succeeded, or end with exit code 1: a change
/// that is not on disk must not be reported as done.
fn save_or_exit(engine: &mut SmbEngine, db_path: &Path) {
    if let Err(err) = engine.save_db(db_path) {
        eprintln!("Not saved to {}: {err}", db_path.display());
        std::process::exit(1);
    }
}

/// Stack for the thread that does the work. The command set is large: a
/// debug build needs more than the 1 MiB of a Windows main thread just to
/// parse the command line, and then fails before printing anything.
const CLI_STACK_BYTES: usize = 16 * 1024 * 1024;

fn main() {
    let worker = std::thread::Builder::new()
        .name("smbcraft-cli".into())
        .stack_size(CLI_STACK_BYTES)
        .spawn(run);
    match worker.map(std::thread::JoinHandle::join) {
        Ok(Ok(())) => {}
        // It panicked; the panic message is already on stderr.
        Ok(Err(_)) => std::process::exit(101),
        Err(err) => {
            eprintln!("Could not start: {err}");
            std::process::exit(1);
        }
    }
}

fn run() {
    let cli = Cli::parse();
    let db_path = cli
        .db
        .clone()
        .unwrap_or_else(smbcraft_core::db::default_db_path);
    if let CliCommand::Backup { action } = &cli.command {
        let role = cli
            .role
            .clone()
            .or_else(|| std::env::var("SMBCRAFT_ROLE").ok());
        let allowed = role.is_none_or(|raw| {
            Role::from_str_strict(&raw).is_some_and(|r| r.has(Permission::AdminReset))
        });
        if !allowed {
            eprintln!("This role cannot use the backup.");
            std::process::exit(1);
        }
        match backup_cli::run(&db_path, action) {
            Ok(result) if cli.json => println!("{result}"),
            Ok(result) => println!("{result:#}"),
            Err(err) => {
                eprintln!("{err}");
                std::process::exit(1);
            }
        }
        return;
    }
    let mut engine = match open_engine(&db_path) {
        Ok(engine) => engine,
        Err(err) => {
            eprintln!(
                "Cannot open {}: {err}\nNothing was changed. Close other programs that use the file, or pass --db <PATH>.",
                db_path.display()
            );
            std::process::exit(1);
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
                eprintln!("Invalid role '{raw}' (expected: ceo, finance, ops, stockroom, viewer, bookkeeper, hr, tax_adviser)");
                std::process::exit(2);
            }
        }
    }

    if let CliCommand::Commands { markdown } = &cli.command {
        if *markdown {
            print!("{}", smbcraft_core::registry::markdown());
        } else {
            let payload = json!({ "commands": smbcraft_core::registry::COMMANDS });
            match serde_json::to_string_pretty(&payload) {
                Ok(text) => println!("{text}"),
                Err(err) => eprintln!("could not print the registry: {err}"),
            }
        }
        return;
    }

    if let CliCommand::Execute { id, params } = &cli.command {
        let value = match params.as_deref() {
            None => Value::Null,
            Some(text) => match serde_json::from_str::<Value>(text) {
                Ok(value) => value,
                Err(err) => {
                    eprintln!("params is not JSON: {err}");
                    std::process::exit(2);
                }
            },
        };
        let command = match smbcraft_core::registry::parse(id, &value) {
            Ok(command) => command,
            Err(err) => {
                eprintln!("{err}");
                std::process::exit(2);
            }
        };
        let result = dispatch(&mut engine, command);
        if result["ok"].as_bool() == Some(true) {
            if let Err(err) = engine.save_db(&db_path) {
                eprintln!("Failed to persist db {}: {err}", db_path.display());
                std::process::exit(1);
            }
        }
        match serde_json::to_string_pretty(&result) {
            Ok(text) => println!("{text}"),
            Err(err) => eprintln!("could not print the result: {err}"),
        }
        return;
    }

    if matches!(
        cli.command,
        CliCommand::Ask { .. } | CliCommand::AiModels | CliCommand::AiSettings { .. }
    ) {
        std::process::exit(run_ai_command(&cli.command, &engine, &db_path, cli.json));
    }

    if let CliCommand::Time { action } = &cli.command {
        let cmd = match action {
            TimeAction::Log {
                member,
                time,
                date,
                contract,
                client,
                project,
                note,
                not_billable,
            } => match smbcraft_core::timesheet::parse_duration(time) {
                Some(minutes) => Command::LogTime {
                    id: None,
                    member_id: member.clone(),
                    date: date.clone(),
                    minutes,
                    contract_id: contract.clone(),
                    client_id: client.clone(),
                    project: project.clone(),
                    note: note.clone(),
                    billable: not_billable.then_some(false),
                },
                None => {
                    eprintln!("Cannot read '{time}' as a time; use 1:30, 1.5, 90m or 2h");
                    std::process::exit(2);
                }
            },
            TimeAction::List {
                member,
                from,
                to,
                unbilled,
            } => Command::ListTimeEntries {
                member_id: member.clone(),
                from: from.clone(),
                to: to.clone(),
                unbilled_only: *unbilled,
            },
            TimeAction::Summary { from, to } => Command::TimeSummary {
                from: from.clone(),
                to: to.clone(),
            },
            TimeAction::Bill { client, until } => Command::BillTime {
                client_id: client.clone(),
                until: until.clone(),
            },
            TimeAction::Delete { id } => Command::DeleteTimeEntry { id: id.clone() },
        };
        let res = dispatch(&mut engine, cmd);
        if res["ok"] == true {
            save_or_exit(&mut engine, &db_path);
        }
        print_value(&res, cli.json);
        std::process::exit(if res["ok"] == true { 0 } else { 1 });
    }

    if let CliCommand::Bus { action } = &cli.command {
        let cmd = match action {
            ShopAction::Status { root } => Command::BusStatus { root: root.clone() },
            ShopAction::Watch { root, dry_run } => Command::WatchBus {
                root: root.clone(),
                dry_run: *dry_run,
            },
        };
        let res = dispatch(&mut engine, cmd);
        if res["ok"] == true {
            save_or_exit(&mut engine, &db_path);
        }
        print_value(&res, cli.json);
        std::process::exit(if res["ok"] == true { 0 } else { 1 });
    }

    if let CliCommand::CapTable { action } = &cli.command {
        let (cmd, is_write_cap) = match action {
            CapTableAction::List => (Command::ListShareholders, false),
            CapTableAction::Add {
                name,
                role,
                shares,
                vesting_months,
                cliff_months,
                paid_in_cents,
                eighty_three_b,
            } => (
                Command::AddShareholder {
                    id: None,
                    name: name.clone(),
                    role: role.clone(),
                    shares: *shares,
                    vesting_months: Some(*vesting_months),
                    cliff_months: Some(*cliff_months),
                    start_date: None,
                    paid_in_cents: Some(*paid_in_cents),
                    eighty_three_b_filed: Some(*eighty_three_b),
                },
                true,
            ),
            CapTableAction::Remove { id } => (Command::RemoveShareholder { id: id.clone() }, true),
        };
        let res = dispatch(&mut engine, cmd);
        if is_write_cap && res["ok"] == true {
            save_or_exit(&mut engine, &db_path);
        }
        print_value(&res, cli.json);
        std::process::exit(if res["ok"] == true { 0 } else { 1 });
    }

    if let CliCommand::Setup { action } = &cli.command {
        match action {
            SetupAction::Guide { country, mode } => {
                let res = dispatch(
                    &mut engine,
                    Command::FoundingGuide {
                        country: country.clone(),
                        mode: mode.clone(),
                    },
                );
                print_value(&res, cli.json);
                std::process::exit(if res["ok"] == true { 0 } else { 1 });
            }
            SetupAction::Bootstrap {
                name,
                country,
                mode,
                form,
                currency,
                reset_demo,
            } => {
                let res = dispatch(
                    &mut engine,
                    Command::BootstrapCompany {
                        company_name: name.clone(),
                        country: country.clone(),
                        mode: mode.clone(),
                        form_id: form.clone(),
                        currency: currency.clone(),
                        reset_demo: *reset_demo,
                    },
                );
                if res["ok"] == true {
                    if let Err(e) = engine.save_db(&db_path) {
                        eprintln!("Failed to persist db {}: {e}", db_path.display());
                        std::process::exit(1);
                    }
                }
                print_value(&res, cli.json);
                std::process::exit(if res["ok"] == true { 0 } else { 1 });
            }
        }
    }

    if let CliCommand::Fleet { action } = &cli.command {
        match action {
            FleetAction::Status { db_dir } => {
                let res = dispatch(
                    &mut engine,
                    Command::FleetStatus {
                        db_dir: db_dir.clone(),
                    },
                );
                print_value(&res, cli.json);
                std::process::exit(if res["ok"] == true { 0 } else { 1 });
            }
            FleetAction::Search {
                query,
                limit,
                db_dir,
            } => {
                let res = dispatch(
                    &mut engine,
                    Command::FleetSearch {
                        query: query.clone(),
                        limit: Some(*limit),
                        db_dir: db_dir.clone(),
                    },
                );
                print_value(&res, cli.json);
                std::process::exit(if res["ok"] == true { 0 } else { 1 });
            }
            FleetAction::Crafts { db_dir } => {
                let st = smbcraft_core::fleet::collect_status(
                    db_dir.as_deref().map(Path::new),
                    engine.role(),
                );
                if cli.json {
                    print_value(&json!({ "ok": true, "crafts": st.crafts }), true);
                } else {
                    println!(
                        "SMBCraft Omnibus Fleet ({}/{} online)\n",
                        st.crafts_online, st.crafts_total
                    );
                    for c in &st.crafts {
                        let mark = if c.online { "[ONLINE ]" } else { "[offline]" };
                        println!("  {} {:14} {:20} {}", mark, c.name, c.domain, c.summary);
                    }
                }
                return;
            }
        }
    }

    if let CliCommand::Flows { action } = &cli.command {
        std::process::exit(run_flow_command(action, &mut engine, &db_path, cli.json));
    }

    if let CliCommand::Tools { markdown } = cli.command {
        if cli.json {
            println!("{}", smbcraft_core::tools::tools_list_json());
        } else if markdown {
            print!("{}", smbcraft_core::tools::markdown_reference());
        } else {
            print!("{}", smbcraft_core::tools::text_reference());
        }
        return;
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
            | CliCommand::ClientAddress { .. }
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
        CliCommand::Attention => Command::Attention,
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
        CliCommand::ClientAddress {
            id,
            street,
            postcode,
            city,
            country,
            uid,
        } => Command::SetClientAddress {
            id,
            street,
            postcode,
            city,
            country,
            uid,
        },
        CliCommand::Company {
            name,
            street,
            postcode,
            city,
            country,
            uid,
            email,
            iban,
            legal_form,
            seat,
            register_number,
            register_court,
            small_business,
        } => {
            let details = smbcraft_core::billing::CompanyDetails {
                name,
                street,
                postcode,
                city,
                country,
                uid,
                email,
                iban,
                legal_form,
                seat,
                register_number,
                register_court,
                small_business,
            };
            if details == smbcraft_core::billing::CompanyDetails::default() {
                Command::CompanyDetails
            } else {
                Command::SetCompanyDetails { details }
            }
        }
        CliCommand::AddInvoice {
            client_id,
            title,
            amount_cents,
            due_date,
            tax,
            net,
        } => Command::AddInvoice {
            id: None,
            client_id,
            title,
            amount_cents,
            due_date,
            tax,
            net: Some(net),
        },
        CliCommand::SendInvoice { id } => Command::SendInvoice { id },
        CliCommand::PayInvoice { id } => Command::MarkInvoicePaid { id },
        CliCommand::AddExpense {
            vendor,
            category,
            amount_cents,
            non_deductible,
            tax,
            vendor_country,
        } => Command::AddExpense {
            id: None,
            vendor,
            category,
            amount_cents,
            date: None,
            deductible: Some(!non_deductible),
            notes: None,
            tax,
            vendor_country,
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
        | CliCommand::AiSettings { .. }
        | CliCommand::Tools { .. }
        | CliCommand::Flows { .. }
        | CliCommand::Bus { .. }
        | CliCommand::Fleet { .. }
        | CliCommand::Setup { .. }
        | CliCommand::CapTable { .. }
        | CliCommand::Time { .. }
        | CliCommand::Backup { .. }
        | CliCommand::Commands { .. }
        | CliCommand::Execute { .. } => return,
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
    if res["ok"].as_bool() != Some(true) {
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smbcraft_core::error::SmbError;

    const ADD_INVOICE: &str = r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"smb_add_invoice","arguments":{"client_id":"cli_tuw","title":"MCP Invoice","amount_cents":50000}}}"#;

    fn temp_db(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        std::env::temp_dir().join(format!(
            "smbcraft_mcp_{tag}_{}_{nanos}.db",
            std::process::id()
        ))
    }

    #[test]
    fn read_only_requests_write_nothing() -> Result<(), SmbError> {
        let path = temp_db("readonly");
        let mut engine = SmbEngine::open_or_seed(&path)?;
        let before = smbcraft_core::db::db_revision(&path)?;
        for line in [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"smb_status","arguments":{}}}"#,
        ] {
            assert!(handle_line(&mut engine, Some(&path), line).is_some());
        }
        assert_eq!(smbcraft_core::db::db_revision(&path)?, before);
        let _ = std::fs::remove_file(&path);
        Ok(())
    }

    #[test]
    fn a_tool_call_keeps_what_the_app_saved_meanwhile() -> Result<(), SmbError> {
        let path = temp_db("both");
        let mut server = SmbEngine::open_or_seed(&path)?;
        let mut app = SmbEngine::open_or_seed(&path)?;
        app.ws.title = "Renamed in the app".into();
        app.save_db(&path)?;

        let reply = handle_line(&mut server, Some(&path), ADD_INVOICE);
        assert!(reply.is_some_and(|v| v["result"]["isError"] == false));

        let on_disk = smbcraft_core::db::load_from_db(&path)?;
        assert!(on_disk.is_some_and(|ws| {
            ws.title == "Renamed in the app" && ws.invoices.iter().any(|i| i.title == "MCP Invoice")
        }));
        let _ = std::fs::remove_file(&path);
        Ok(())
    }

    #[test]
    fn an_unreadable_database_gives_an_error_reply_and_is_not_touched() -> Result<(), SmbError> {
        let path = temp_db("garbage");
        let garbage = b"not a database, somebody's damaged file ".repeat(50);
        std::fs::write(&path, &garbage).map_err(|e| SmbError::Io(e.to_string()))?;

        assert!(open_engine(&path).is_err());

        let mut engine = SmbEngine::new_with_demo();
        let untouched = engine.ws.clone();
        let reply = handle_line(&mut engine, Some(&path), ADD_INVOICE);
        assert!(reply.is_some_and(|v| v["result"]["isError"] == true));
        assert!(engine.ws == untouched);
        let after = std::fs::read(&path).map_err(|e| SmbError::Io(e.to_string()))?;
        assert!(after == garbage, "the unreadable file was changed");
        let _ = std::fs::remove_file(&path);
        Ok(())
    }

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
            let tools = v["result"]["tools"].as_array().cloned().unwrap_or_default();
            assert_eq!(tools.len(), smbcraft_core::tools::TOOLS.len() + 3);
            for name in ["smb_commands", "smb_execute"] {
                assert!(
                    tools.iter().any(|tool| tool["name"] == name),
                    "{name} is missing from tools/list"
                );
            }
        }
    }

    fn call(engine: &mut SmbEngine, name: &str, args: Value) -> Value {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": name, "arguments": args } });
        process_jsonrpc_line(engine, &line.to_string()).unwrap_or_default()["result"].clone()
    }

    #[test]
    fn an_agent_cannot_approve_a_workflow_run() {
        let mut engine = SmbEngine::new_with_demo();
        let workflow = json!({
            "name": "Ask first", "run_as": "ceo", "trigger": { "kind": "manual" },
            "steps": [
                { "kind": "approval", "message": "Add the client?" },
                { "kind": "tool", "tool": "smb_add_client", "args": { "name": "Sneaky" } },
            ]
        });
        let saved = json!({ "id": "save_workflow", "params": { "workflow": workflow } });
        assert_eq!(call(&mut engine, "smb_execute", saved)["isError"], false);
        let id = engine.ws.workflows.last().map(|w| w.id.clone());
        let started = call(&mut engine, "smb_run_workflow", json!({ "id": id }));
        assert_eq!(started["isError"], false, "{started}");
        let before = engine.ws.clone();
        let run = before.workflow_runs.last().map(|r| r.id.clone());

        let approve = json!({ "id": "approve_run", "params": { "id": run } });
        let res = call(&mut engine, "smb_execute", approve);
        assert_eq!(res["isError"], true, "{res}");
        assert!(engine.ws == before);
        // A person still can.
        let id = run.unwrap_or_default();
        assert_eq!(
            dispatch(&mut engine, Command::ApproveRun { id })["ok"],
            true
        );
        assert!(engine.ws.clients.iter().any(|c| c.name == "Sneaky"));
    }

    #[test]
    fn an_agent_cannot_clear_the_company() {
        let mut engine = SmbEngine::new_with_demo();
        engine.ws.demo = false;
        engine.ws.title = "Real company".into();
        let before = engine.ws.clone();
        let found = json!({ "company_name": "New", "country": "AT", "mode": "solo",
            "form_id": "at_epu", "reset_demo": true });
        for (tool, args) in [
            ("smb_execute", json!({ "id": "reset_demo_seed" })),
            (
                "smb_execute",
                json!({ "id": "bootstrap_company", "params": found }),
            ),
            ("smb_founding_bootstrap", found.clone()),
        ] {
            let res = call(&mut engine, tool, args);
            assert_eq!(res["isError"], true, "{res}");
            assert!(engine.ws == before, "{tool}");
        }
        let mut keep = found;
        keep["reset_demo"] = json!(false);
        let res = call(&mut engine, "smb_founding_bootstrap", keep);
        assert_eq!(res["isError"], false, "{res}");
        assert_eq!(engine.ws.clients, before.clients);
    }

    #[test]
    fn the_command_list_offers_agents_only_what_they_may_run() {
        let mut engine = SmbEngine::new_with_demo();
        let list = call(&mut engine, "smb_commands", json!({}))["content"][0]["text"].to_string();
        assert!(list.contains("add_invoice"));
        for id in ["approve_run", "reset_demo_seed"] {
            assert!(!list.contains(id), "{id}");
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

    fn call_catalog_example(role: Role, tool: &smbcraft_core::tools::Tool) -> Value {
        let mut engine = SmbEngine::new_with_demo();
        engine.set_role(Role::Ceo);
        let mut args: Value = serde_json::from_str(tool.example).unwrap_or_default();
        if tool.name == "smb_delete_client" {
            let add = json!({
                "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": { "name": "smb_add_client", "arguments": { "name": "Unreferenced" } }
            })
            .to_string();
            let _ = process_jsonrpc_line(&mut engine, &add);
            args["id"] = json!(engine.ws.clients.last().map(|c| c.id.clone()));
        }
        if tool.name == "smb_remove_shareholder" {
            let add = json!({
                "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": { "name": "smb_add_shareholder", "arguments": { "name": "Temp Founder", "shares": 1000 } }
            })
            .to_string();
            let _ = process_jsonrpc_line(&mut engine, &add);
            args["id"] = json!(engine.ws.shareholders.last().map(|s| s.id.clone()));
        }
        // Run tools act on a run started for the purpose.
        if matches!(tool.name, "smb_reject_run" | "smb_get_run") {
            let _ = dispatch(
                &mut engine,
                Command::RunWorkflow {
                    id: "wf_sop".into(),
                    dry_run: false,
                },
            );
            args["id"] = json!(engine.ws.workflow_runs.last().map(|r| r.id.clone()));
        }
        if tool.name == "smb_answer_run" {
            let wf = serde_json::from_value::<smbcraft_core::workflows::Workflow>(json!({
                "name": "Ask once", "run_as": "viewer", "trigger": { "kind": "manual" },
                "steps": [{ "kind": "ai", "prompt": "Say hi to {{company}}", "into": "hi" }]
            }));
            assert!(wf.is_ok(), "test workflow parses");
            if let Ok(workflow) = wf {
                let _ = dispatch(&mut engine, Command::SaveWorkflow { workflow });
            }
            let wid = engine
                .ws
                .workflows
                .last()
                .map(|w| w.id.clone())
                .unwrap_or_default();
            let _ = dispatch(
                &mut engine,
                Command::RunWorkflow {
                    id: wid,
                    dry_run: false,
                },
            );
            args["id"] = json!(engine.ws.workflow_runs.last().map(|r| r.id.clone()));
        }
        // Your company as invoices print it is kept in BillCraft: these two
        // run linked to an empty folder, where BillCraft starts with nothing.
        let billcraft = matches!(tool.name, "smb_company_details" | "smb_set_company_details")
            .then(|| temp_db(&format!("{}_{role:?}", tool.name)));
        if let Some(dir) = &billcraft {
            assert!(std::fs::create_dir_all(dir).is_ok(), "temp folder");
            engine.set_craft_links(Some(smbcraft_core::CraftLinks {
                db_dir: Some(dir.clone()),
                bus_root: dir.join("bus"),
            }));
        }
        engine.set_role(role);
        let req = json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": { "name": tool.name, "arguments": args }
        })
        .to_string();
        let answer = process_jsonrpc_line(&mut engine, &req).unwrap_or_default();
        if let Some(dir) = &billcraft {
            let _ = std::fs::remove_dir_all(dir);
        }
        answer
    }

    #[test]
    fn every_documented_example_succeeds_for_the_ceo() {
        for tool in smbcraft_core::tools::TOOLS {
            let v = call_catalog_example(Role::Ceo, tool);
            assert_eq!(
                v["result"]["isError"], false,
                "{} example failed: {v}",
                tool.name
            );
        }
    }

    #[test]
    fn documented_roles_match_what_the_server_enforces() {
        for tool in smbcraft_core::tools::TOOLS
            .iter()
            .filter(|t| t.permission.is_some())
        {
            let allowed = tool.roles();
            for role in Role::all() {
                let v = call_catalog_example(*role, tool);
                let denied = v["result"]["isError"] == true;
                if tool.extra.is_some() && allowed.contains(role) {
                    // A further per-call check may still refuse; the base
                    // permission must not.
                    continue;
                }
                assert_eq!(
                    denied,
                    !allowed.contains(role),
                    "{} as {:?}: {v}",
                    tool.name,
                    role
                );
            }
        }
    }

    #[test]
    fn bundle_manifest_and_help_list_every_tool() {
        let manifest: Value =
            serde_json::from_str(include_str!("../../../mcpb/manifest.json")).unwrap_or_default();
        let listed: Vec<(&str, &str)> = manifest["tools"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|t| {
                        (
                            t["name"].as_str().unwrap_or(""),
                            t["description"].as_str().unwrap_or(""),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let catalog: Vec<(&str, &str)> = smbcraft_core::tools::TOOLS
            .iter()
            .map(|t| (t.name, t.description))
            .collect();
        assert_eq!(
            listed, catalog,
            "regenerate mcpb/manifest.json tools from the catalog"
        );
        let help = include_str!("../../../HELP.md");
        for t in smbcraft_core::tools::TOOLS {
            assert!(help.contains(t.name), "HELP.md lacks {}", t.name);
        }
        let block = help
            .split("<!-- mcp-tools:begin -->")
            .nth(1)
            .and_then(|rest| rest.split("<!-- mcp-tools:end -->").next())
            .unwrap_or("");
        assert_eq!(
            block.trim(),
            smbcraft_core::tools::markdown_reference().trim(),
            "HELP.md tool reference is stale: regenerate it from smbcraft-mcp tools --markdown"
        );
    }
}

#[cfg(test)]
mod bug098_negotiate_tests {
    use super::*;

    #[test]
    fn initialize_echoes_a_supported_client_version() {
        let p = |v: &str| serde_json::json!({ "protocolVersion": v });
        assert_eq!(negotiate_protocol(Some(&p("2024-11-05"))), "2024-11-05");
        assert_eq!(negotiate_protocol(Some(&p("2025-06-18"))), "2025-06-18");
        assert_eq!(negotiate_protocol(Some(&p("1999-01-01"))), PROTOCOL_VERSION);
        assert_eq!(negotiate_protocol(None), PROTOCOL_VERSION);
    }
}
