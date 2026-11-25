//! SEP-1865 MCP App support for Antigravity (`ui://smbcraft/dashboard.html`).

use serde_json::{json, Value};
use smbcraft_core::{dispatch, Command, SmbEngine};

pub const APP_URI: &str = "ui://smbcraft/dashboard.html";
pub const APP_MIME: &str = "text/html;profile=mcp-app";
pub const TOOL_NAME: &str = "smb_dashboard";

const EMBEDDED_HTML: &str = include_str!("dashboard.html");

pub fn resources_list() -> Value {
    json!({
        "resources": [
            {
                "uri": APP_URI,
                "name": "SMBCraft Dashboard",
                "description": "Interactive SMBCraft backoffice dashboard (P&L, invoices, tasks, clients).",
                "mimeType": APP_MIME,
                "_meta": { "ui": { "prefersBorder": false } }
            }
        ]
    })
}

pub fn load_html() -> String {
    if let Ok(path) = std::env::var("SMBCRAFT_APP_HTML") {
        let trimmed = path.trim();
        if !trimmed.is_empty() {
            if let Ok(html) = std::fs::read_to_string(trimmed) {
                return html;
            }
        }
    }
    EMBEDDED_HTML.to_string()
}

pub fn resource_read(uri: &str) -> Result<Value, (i32, String)> {
    if uri == APP_URI {
        Ok(json!({
            "contents": [
                {
                    "uri": APP_URI,
                    "mimeType": APP_MIME,
                    "text": load_html(),
                    "_meta": { "ui": { "prefersBorder": false } }
                }
            ]
        }))
    } else {
        Err((-32002, format!("Resource not found: {uri}")))
    }
}

pub fn tool_spec() -> Value {
    json!({
        "name": TOOL_NAME,
        "title": "SMBCraft",
        "description": "Open the interactive SMBCraft backoffice dashboard (P&L KPIs, invoices, tasks, and clients).",
        "inputSchema": { "type": "object", "properties": {} },
        "_meta": {
            "ui": { "resourceUri": APP_URI },
            "com.google.antigravity/ui": {
                "entrypoints": [
                    { "type": "aux_pane", "title": "SMBCraft" },
                    { "type": "global", "title": "SMBCraft" }
                ]
            }
        }
    })
}

pub fn call_dashboard(engine: &mut SmbEngine) -> Value {
    let status = dispatch(engine, Command::Status)["data"].clone();
    let summary = dispatch(engine, Command::Summary)["data"].clone();
    let invoices = dispatch(engine, Command::ListInvoices)["data"]["invoices"].clone();
    let clients = dispatch(engine, Command::ListClients)["data"]["clients"].clone();
    let tasks = dispatch(engine, Command::ListTasks)["data"]["tasks"].clone();

    let paid = summary["paid_revenue_cents"].as_i64().unwrap_or(0) as f64 / 100.0;
    let outstanding = summary["outstanding_cents"].as_i64().unwrap_or(0) as f64 / 100.0;
    let open_tasks = summary["open_task_count"].as_u64().unwrap_or(0);
    let text = format!(
        "SMBCraft dashboard ready: EUR {paid:.2} paid, EUR {outstanding:.2} outstanding, {open_tasks} open tasks."
    );

    json!({
        "isError": false,
        "content": [{ "type": "text", "text": text }],
        "structuredContent": {
            "status": status,
            "summary": summary,
            "invoices": invoices,
            "clients": clients,
            "tasks": tasks
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smbcraft_mcp_app_metadata_valid() {
        let spec = tool_spec();
        assert_eq!(spec["name"], TOOL_NAME);
        assert_eq!(spec["_meta"]["ui"]["resourceUri"], APP_URI);
        let read = resource_read(APP_URI);
        assert!(read.is_ok());
    }
}
