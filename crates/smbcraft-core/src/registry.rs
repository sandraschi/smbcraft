//! The command registry: one [`CommandSpec`] per engine command.
//!
//! Every id is the serde `command` tag on [`Command`], so a caller sends
//! `{"command": id, ...params}` and the engine deserializes it. There is no second
//! mapping table: the CLI publishes this list, `execute` runs by id, and the MCP server
//! exposes both, so a front end cannot fall behind the enum.

use crate::Command;
use serde::Serialize;
use serde_json::{Map, Value};

/// One command: its id, a label for lists, its parameter names and whether it destroys data.
#[derive(Debug, Clone, Serialize)]
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub params: &'static [&'static str],
    pub destructive: bool,
}

/// Every command, in enum order.
pub static COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: "status",
        label: "Status",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "summary",
        label: "Summary",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "list_clients",
        label: "List clients",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "add_client",
        label: "Add client",
        params: &["id", "name", "company", "email", "notes"],
        destructive: false,
    },
    CommandSpec {
        id: "delete_client",
        label: "Delete client",
        params: &["id"],
        destructive: true,
    },
    CommandSpec {
        id: "set_client_address",
        label: "Set client address",
        params: &["id", "street", "postcode", "city", "country", "uid"],
        destructive: false,
    },
    CommandSpec {
        id: "company_details",
        label: "Company details",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "set_company_details",
        label: "Set company details",
        params: &[
            "name",
            "street",
            "postcode",
            "city",
            "country",
            "uid",
            "email",
            "iban",
            "legal_form",
            "seat",
            "register_number",
            "register_court",
            "small_business",
        ],
        destructive: false,
    },
    CommandSpec {
        id: "list_invoices",
        label: "List invoices",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "add_invoice",
        label: "Add invoice",
        params: &[
            "id",
            "client_id",
            "title",
            "amount_cents",
            "due_date",
            "tax",
            "net",
        ],
        destructive: false,
    },
    CommandSpec {
        id: "send_invoice",
        label: "Send invoice",
        params: &["id"],
        destructive: false,
    },
    CommandSpec {
        id: "mark_invoice_paid",
        label: "Mark invoice paid",
        params: &["id"],
        destructive: false,
    },
    CommandSpec {
        id: "list_expenses",
        label: "List expenses",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "add_expense",
        label: "Add expense",
        params: &[
            "id",
            "vendor",
            "category",
            "amount_cents",
            "date",
            "deductible",
            "notes",
            "tax",
            "vendor_country",
        ],
        destructive: false,
    },
    CommandSpec {
        id: "delete_expense",
        label: "Delete expense",
        params: &["id"],
        destructive: true,
    },
    CommandSpec {
        id: "list_contracts",
        label: "List contracts",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "add_contract",
        label: "Add contract",
        params: &["id", "client_id", "title", "value_cents", "renewal_date"],
        destructive: false,
    },
    CommandSpec {
        id: "complete_contract",
        label: "Complete contract",
        params: &["id"],
        destructive: false,
    },
    CommandSpec {
        id: "list_tasks",
        label: "List tasks",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "add_task",
        label: "Add task",
        params: &["id", "title", "project", "priority"],
        destructive: false,
    },
    CommandSpec {
        id: "toggle_task",
        label: "Toggle task",
        params: &["id"],
        destructive: false,
    },
    CommandSpec {
        id: "list_accounts",
        label: "List accounts",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "add_account",
        label: "Add account",
        params: &["id", "name", "institution", "balance_cents"],
        destructive: false,
    },
    CommandSpec {
        id: "adjust_account_balance",
        label: "Adjust account balance",
        params: &["id", "delta_cents"],
        destructive: false,
    },
    CommandSpec {
        id: "list_assets",
        label: "List assets",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "add_asset",
        label: "Add asset",
        params: &[
            "id",
            "name",
            "category",
            "serial",
            "value_cents",
            "assigned_to",
        ],
        destructive: false,
    },
    CommandSpec {
        id: "delete_asset",
        label: "Delete asset",
        params: &["id"],
        destructive: true,
    },
    CommandSpec {
        id: "assign_asset",
        label: "Assign asset",
        params: &["id", "assigned_to"],
        destructive: false,
    },
    CommandSpec {
        id: "list_members",
        label: "List members",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "add_member",
        label: "Add member",
        params: &["id", "name", "role", "hourly_rate_cents"],
        destructive: false,
    },
    CommandSpec {
        id: "onboard_employee",
        label: "Onboard employee",
        params: &[
            "name",
            "role_title",
            "department",
            "email",
            "hourly_rate_cents",
            "rbac_role",
            "assign_asset_id",
        ],
        destructive: false,
    },
    CommandSpec {
        id: "update_member",
        label: "Update member",
        params: &[
            "id",
            "role",
            "department",
            "email",
            "hourly_rate_cents",
            "cost_rate_cents",
            "rbac_role",
            "notes",
        ],
        destructive: false,
    },
    CommandSpec {
        id: "toggle_onboarding_step",
        label: "Toggle onboarding step",
        params: &["member_id", "step_index"],
        destructive: false,
    },
    CommandSpec {
        id: "toggle_member_active",
        label: "Toggle member active",
        params: &["id"],
        destructive: false,
    },
    CommandSpec {
        id: "list_wiki_pages",
        label: "List wiki pages",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "add_wiki_page",
        label: "Add wiki page",
        params: &["id", "title", "category", "body"],
        destructive: false,
    },
    CommandSpec {
        id: "delete_wiki_page",
        label: "Delete wiki page",
        params: &["id"],
        destructive: true,
    },
    CommandSpec {
        id: "list_products",
        label: "List products",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "add_product",
        label: "Add product",
        params: &["id", "sku", "name", "unit_price_cents", "stock_qty"],
        destructive: false,
    },
    CommandSpec {
        id: "adjust_stock",
        label: "Adjust stock",
        params: &["id", "delta_qty"],
        destructive: false,
    },
    CommandSpec {
        id: "executive_cockpit",
        label: "Executive cockpit",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "save_snapshot",
        label: "Save snapshot",
        params: &["note"],
        destructive: false,
    },
    CommandSpec {
        id: "list_snapshots",
        label: "List snapshots",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "search_all",
        label: "Search all",
        params: &["query"],
        destructive: false,
    },
    CommandSpec {
        id: "export_csv",
        label: "Export CSV",
        params: &["entity"],
        destructive: false,
    },
    CommandSpec {
        id: "insights",
        label: "Insights",
        params: &["months"],
        destructive: false,
    },
    CommandSpec {
        id: "assistant_context",
        label: "Assistant context",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "attention",
        label: "Needs attention",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "backup_status",
        label: "Backup status",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "record_reminder",
        label: "Record reminder",
        params: &["id"],
        destructive: false,
    },
    CommandSpec {
        id: "list_workflows",
        label: "List workflows",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "get_workflow",
        label: "Get workflow",
        params: &["id"],
        destructive: false,
    },
    CommandSpec {
        id: "save_workflow",
        label: "Save workflow",
        params: &["workflow"],
        destructive: false,
    },
    CommandSpec {
        id: "delete_workflow",
        label: "Delete workflow",
        params: &["id"],
        destructive: true,
    },
    CommandSpec {
        id: "set_workflow_enabled",
        label: "Set workflow enabled",
        params: &["id", "enabled"],
        destructive: false,
    },
    CommandSpec {
        id: "workflow_templates",
        label: "Workflow templates",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "add_workflow_from_template",
        label: "Add workflow from template",
        params: &["template"],
        destructive: false,
    },
    CommandSpec {
        id: "run_workflow",
        label: "Run workflow",
        params: &["id", "dry_run"],
        destructive: false,
    },
    CommandSpec {
        id: "approve_run",
        label: "Approve run",
        params: &["id"],
        destructive: false,
    },
    CommandSpec {
        id: "reject_run",
        label: "Reject run",
        params: &["id"],
        destructive: true,
    },
    CommandSpec {
        id: "answer_run",
        label: "Answer run",
        params: &["id", "answers"],
        destructive: false,
    },
    CommandSpec {
        id: "list_runs",
        label: "List runs",
        params: &["workflow_id"],
        destructive: false,
    },
    CommandSpec {
        id: "get_run",
        label: "Get run",
        params: &["id"],
        destructive: false,
    },
    CommandSpec {
        id: "run_due_workflows",
        label: "Run due workflows",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "workflow_event",
        label: "Workflow event",
        params: &["event", "payload"],
        destructive: false,
    },
    CommandSpec {
        id: "log_time",
        label: "Log time",
        params: &[
            "id",
            "member_id",
            "date",
            "minutes",
            "contract_id",
            "client_id",
            "project",
            "note",
            "billable",
        ],
        destructive: false,
    },
    CommandSpec {
        id: "delete_time_entry",
        label: "Delete time entry",
        params: &["id"],
        destructive: true,
    },
    CommandSpec {
        id: "list_time_entries",
        label: "List time entries",
        params: &["member_id", "from", "to", "unbilled_only"],
        destructive: false,
    },
    CommandSpec {
        id: "time_summary",
        label: "Time summary",
        params: &["from", "to"],
        destructive: false,
    },
    CommandSpec {
        id: "bill_time",
        label: "Bill time",
        params: &["client_id", "until"],
        destructive: false,
    },
    CommandSpec {
        id: "bus_status",
        label: "Bus status",
        params: &["root"],
        destructive: false,
    },
    CommandSpec {
        id: "watch_bus",
        label: "Watch bus",
        params: &["root", "dry_run"],
        destructive: false,
    },
    CommandSpec {
        id: "request_task",
        label: "Request task",
        params: &[
            "title",
            "description",
            "project",
            "priority",
            "due_date",
            "assignee",
        ],
        destructive: false,
    },
    CommandSpec {
        id: "fleet_status",
        label: "Fleet status",
        params: &["db_dir"],
        destructive: false,
    },
    CommandSpec {
        id: "fleet_search",
        label: "Fleet search",
        params: &["query", "limit", "db_dir"],
        destructive: false,
    },
    CommandSpec {
        id: "founding_guide",
        label: "Founding guide",
        params: &["country", "mode"],
        destructive: false,
    },
    CommandSpec {
        id: "set_jurisdiction",
        label: "Set jurisdiction",
        params: &["country", "currency"],
        destructive: false,
    },
    CommandSpec {
        id: "bootstrap_company",
        label: "Bootstrap company",
        params: &[
            "company_name",
            "country",
            "mode",
            "form_id",
            "currency",
            "reset_demo",
        ],
        destructive: false,
    },
    CommandSpec {
        id: "list_shareholders",
        label: "List shareholders",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "add_shareholder",
        label: "Add shareholder",
        params: &[
            "id",
            "name",
            "role",
            "shares",
            "vesting_months",
            "cliff_months",
            "start_date",
            "paid_in_cents",
            "eighty_three_b_filed",
        ],
        destructive: false,
    },
    CommandSpec {
        id: "remove_shareholder",
        label: "Remove shareholder",
        params: &["id"],
        destructive: true,
    },
    CommandSpec {
        id: "toggle_shareholder83b",
        label: "Toggle shareholder83b",
        params: &["id"],
        destructive: false,
    },
    CommandSpec {
        id: "reset_demo_seed",
        label: "Reset demo seed",
        params: &[],
        destructive: true,
    },
    CommandSpec {
        id: "undo",
        label: "Undo",
        params: &[],
        destructive: false,
    },
    CommandSpec {
        id: "redo",
        label: "Redo",
        params: &[],
        destructive: false,
    },
];

/// The spec for `id`, if the id is a command.
pub fn find(id: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|command| command.id == id)
}

/// Command ids that no agent may run, whatever its role.
pub const PERSON_ONLY: [&str; 2] = ["approve_run", "reset_demo_seed"];

/// Why an agent (the MCP server) or a workflow step may not run `command`:
/// it is a decision for a person. `None` when it may.
pub fn person_only(command: &Command) -> Option<&'static str> {
    match command {
        Command::ApproveRun { .. } => Some(
            "Only a person can approve a run: in SMBCraft under FlowCraft > Runs, or with `smbcraft-mcp flows approve`.",
        ),
        Command::ResetDemoSeed
        | Command::BootstrapCompany {
            reset_demo: true, ..
        } => Some(
            "This would clear all records. Only a person can do that, in the SMBCraft window or on the command line.",
        ),
        _ => None,
    }
}

/// Build a [`Command`] from an id and its parameters.
///
/// `params` is the JSON object the CLI and MCP surface accept. An id that is not in the
/// registry is refused before deserialization, so the error names the id rather than a
/// serde tag.
pub fn parse(id: &str, params: &Value) -> Result<Command, String> {
    if find(id).is_none() {
        return Err(format!("unknown command '{id}'"));
    }
    let mut object: Map<String, Value> = match params {
        Value::Null => Map::new(),
        Value::Object(map) => map.clone(),
        _ => return Err("params must be a JSON object".to_string()),
    };
    object.insert("command".to_string(), Value::String(id.to_string()));
    serde_json::from_value(Value::Object(object))
        .map_err(|error| format!("bad params for '{id}': {error}"))
}

/// `docs/commands.md`, generated from the registry. A test keeps the file in step.
pub fn markdown() -> String {
    let mut out = String::from(
        "# Commands\n\nGenerated from the command registry in `crates/smbcraft-core/src/registry.rs`.\n\
         Do not edit by hand: run `cargo run -p smbcraft-mcp -- commands --markdown > docs/commands.md`.\n\n\
         Every id is the serde `command` tag, so `execute` takes the same JSON the CLI prints.\n\n",
    );
    for command in COMMANDS {
        out.push_str(&format!("## `{}`\n\n", command.id));
        out.push_str(command.label);
        if command.destructive {
            out.push_str(" (changes data)");
        }
        out.push_str("\n\n");
        if command.params.is_empty() {
            out.push_str("No parameters.\n\n");
            continue;
        }
        out.push_str("Parameters: ");
        for (index, param) in command.params.iter().enumerate() {
            if index > 0 {
                out.push_str(", ");
            }
            out.push('`');
            out.push_str(param);
            out.push('`');
        }
        out.push_str("\n\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_parses_with_no_params_when_it_has_none() {
        let mut checked = 0;
        for spec in COMMANDS {
            if !spec.params.is_empty() {
                continue;
            }
            assert!(
                parse(spec.id, &Value::Null).is_ok(),
                "{} did not parse",
                spec.id
            );
            checked += 1;
        }
        assert!(checked > 0, "no parameterless commands were checked");
    }

    #[test]
    fn unknown_ids_and_wrong_shapes_are_refused() {
        assert!(parse("no_such_command", &Value::Null).is_err());
        assert!(parse("status", &Value::String("x".into())).is_err());
    }

    #[test]
    fn commands_doc_matches_the_registry() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/commands.md");
        let want = markdown();
        let have = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        assert_eq!(
            have, want,
            "docs/commands.md is out of date: run `cargo run -p smbcraft-mcp -- commands --markdown > docs/commands.md`"
        );
    }
}
