//! SMBCraft linked to the embedded crafts: workflow sources and metrics read
//! BillCraft, StockCraft and TaskCraft databases, and writes go out as bus
//! events instead of into SMBCraft's own records.

use crate::shopbus::pending;
use crate::workflows::{RunStatus, Source, WorkflowRun};
use crate::{dispatch, Command, CraftLinks, SmbEngine};
use chrono::NaiveDate;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

struct Linked {
    dir: PathBuf,
    engine: SmbEngine,
}

impl Drop for Linked {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn sql(dir: &Path, file: &str, batch: &str) -> Result<(), String> {
    Connection::open(dir.join(file))
        .and_then(|c| c.execute_batch(batch))
        .map_err(|e| e.to_string())
}

/// An engine linked to temp craft databases (the real column layout) and a
/// temp bus, on 2026-12-01.
fn linked() -> Result<Linked, String> {
    let dir =
        std::env::temp_dir().join(format!("smbcraft-linked-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    sql(
        &dir,
        "billcraft.db",
        "CREATE TABLE invoices (id TEXT PRIMARY KEY, customer_id TEXT NOT NULL, customer_name TEXT NOT NULL,
            customer_email TEXT NOT NULL, customer_uid TEXT, customer_iban TEXT, customer_bic TEXT,
            status TEXT NOT NULL, issue_date TEXT NOT NULL, due_date TEXT NOT NULL, currency TEXT NOT NULL,
            net_cents INTEGER NOT NULL, tax_cents INTEGER NOT NULL, gross_cents INTEGER NOT NULL,
            notes TEXT, created_at TEXT NOT NULL);
         INSERT INTO invoices VALUES ('INV-SHOP-wholesalecraft-B-7', 'ACME', 'ACME', 'ap@acme.invalid', NULL, NULL, NULL,
            'issued', '2026-10-01', '2026-10-31', 'EUR', 50000, 0, 50000, 'b2b.invoice_due B-7', '2026-10-01');
         INSERT INTO invoices VALUES ('INV-NEW', 'ada', 'Ada', '', NULL, NULL, NULL,
            'issued', '2026-11-20', '2026-12-20', 'EUR', 1000, 200, 1200, NULL, '2026-11-20');
         INSERT INTO invoices VALUES ('INV-DRAFT', 'ada', 'Ada', '', NULL, NULL, NULL,
            'draft', '2026-11-30', '2026-12-30', 'EUR', 1000, 200, 1200, NULL, '2026-11-30');",
    )?;
    sql(
        &dir,
        "stockcraft.db",
        "CREATE TABLE items (sku TEXT PRIMARY KEY, name TEXT NOT NULL, ean TEXT NOT NULL DEFAULT '',
            unit TEXT NOT NULL DEFAULT 'pcs', location TEXT NOT NULL DEFAULT 'A-01-01',
            min_stock INTEGER NOT NULL DEFAULT 0, qty_on_hand INTEGER NOT NULL DEFAULT 0,
            unit_cost_cents INTEGER NOT NULL DEFAULT 0, ekr_account TEXT NOT NULL DEFAULT '1600');
         INSERT INTO items (sku, name, qty_on_hand, unit_cost_cents) VALUES ('MUG-01', 'Mug', 2, 400);
         INSERT INTO items (sku, name, qty_on_hand, unit_cost_cents) VALUES ('CAP-01', 'Cap', 40, 700);",
    )?;
    sql(
        &dir,
        "taskcraft.db",
        "CREATE TABLE projects (id INTEGER PRIMARY KEY, key TEXT NOT NULL UNIQUE, name TEXT NOT NULL);
         CREATE TABLE issues (id INTEGER PRIMARY KEY, project_id INTEGER NOT NULL, number INTEGER NOT NULL,
            title TEXT NOT NULL, status TEXT NOT NULL, priority TEXT NOT NULL, due_date TEXT);
         INSERT INTO projects VALUES (1, 'OPS', 'Ops');
         INSERT INTO issues VALUES (1, 1, 1, 'Call the bank', 'todo', 'high', '2026-12-03');
         INSERT INTO issues VALUES (2, 1, 2, 'Old', 'done', 'low', NULL);",
    )?;
    let mut engine = SmbEngine::new_with_demo();
    engine.set_today(NaiveDate::from_ymd_opt(2026, 12, 1));
    engine.set_craft_links(Some(CraftLinks {
        db_dir: Some(dir.clone()),
        bus_root: dir.join("bus"),
    }));
    Ok(Linked { dir, engine })
}

fn items(e: &SmbEngine, source: Source) -> Result<Vec<Value>, String> {
    let today = e.today();
    let v = e.workflow_source(&source, today)?;
    Ok(v["items"].as_array().cloned().unwrap_or_default())
}

#[test]
fn sources_and_metrics_read_the_crafts_databases() -> Result<(), String> {
    let l = linked()?;
    let e = &l.engine;
    let overdue = items(
        e,
        Source::OverdueInvoices {
            min_days: 1,
            rest_days: 7,
        },
    )?;
    assert_eq!(overdue.len(), 1);
    assert_eq!(overdue[0]["id"], "INV-SHOP-wholesalecraft-B-7");
    assert_eq!(overdue[0]["days_overdue"], 31);
    assert_eq!(overdue[0]["client_email"], "ap@acme.invalid");
    assert_eq!(overdue[0]["tone"], "friendly");
    assert_eq!(items(e, Source::DraftInvoices)?[0]["id"], "INV-DRAFT");
    let low = items(e, Source::LowStock { at_most: 5 })?;
    assert_eq!(low.len(), 1);
    assert_eq!(
        (low[0]["sku"].as_str(), low[0]["stock_qty"].as_i64()),
        (Some("MUG-01"), Some(2))
    );
    let tasks = items(
        e,
        Source::OpenTasks {
            project: Some("ops".into()),
        },
    )?;
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0]["id"], "OPS-1");

    let m = e.workflow_metrics(e.today());
    assert_eq!(m["overdue_invoices"], 1);
    assert_eq!(m["outstanding_cents"], 51_200);
    assert_eq!(m["low_stock_items"], 1);

    // A craft without a database reads as empty, never as SMBCraft's own records.
    let _ = std::fs::remove_file(l.dir.join("stockcraft.db"));
    let v = e.workflow_source(&Source::LowStock { at_most: 5 }, e.today())?;
    assert_eq!(
        (v["count"].as_u64(), v["from"].as_str()),
        (Some(0), Some("stockcraft"))
    );
    assert!(v["note"]
        .as_str()
        .is_some_and(|n| n.contains("no database")));
    Ok(())
}

#[test]
fn reminders_for_billcraft_invoices_are_kept_and_rest_the_invoice() -> Result<(), String> {
    let mut l = linked()?;
    let e = &mut l.engine;
    let id = "INV-SHOP-wholesalecraft-B-7";
    let r = dispatch(e, Command::RecordReminder { id: id.into() });
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["data"]["reminder"]["count"], 1);
    assert!(items(
        e,
        Source::OverdueInvoices {
            min_days: 1,
            rest_days: 7
        }
    )?
    .is_empty());
    e.set_today(NaiveDate::from_ymd_opt(2026, 12, 9));
    let again = items(
        e,
        Source::OverdueInvoices {
            min_days: 1,
            rest_days: 7,
        },
    )?;
    assert_eq!(
        (again[0]["level"].as_u64(), again[0]["tone"].as_str()),
        (Some(2), Some("firm"))
    );
    let draft = dispatch(
        e,
        Command::RecordReminder {
            id: "INV-DRAFT".into(),
        },
    );
    assert_eq!(draft["ok"], false);
    assert_eq!(
        dispatch(
            e,
            Command::RecordReminder {
                id: "INV-NONE".into()
            }
        )["ok"],
        false
    );
    Ok(())
}

#[test]
fn low_stock_workflow_requests_tasks_from_taskcraft() -> Result<(), String> {
    let mut l = linked()?;
    let bus = l.dir.join("bus");
    let e = &mut l.engine;
    let tasks_before = e.ws.tasks.len();
    dispatch(
        e,
        Command::AddWorkflowFromTemplate {
            template: "low_stock_reorder".into(),
        },
    );
    let id =
        e.ws.workflows
            .last()
            .map(|w| w.id.clone())
            .ok_or("no workflow")?;
    let run: WorkflowRun = serde_json::from_value(
        dispatch(e, Command::RunWorkflow { id, dry_run: false })["data"]["run"].clone(),
    )
    .map_err(|err| err.to_string())?;
    assert_eq!(run.status, RunStatus::AwaitingApproval);
    let done = dispatch(e, Command::ApproveRun { id: run.id });
    assert_eq!(done["ok"], true, "{done}");
    let sent = pending(&bus, "taskcraft").map_err(|err| err.to_string())?;
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].kind, "task.requested");
    assert_eq!(sent[0].payload["title"], "Reorder MUG-01 Mug (2 left)");
    assert_eq!(sent[0].payload["priority"], "high");
    assert_eq!(sent[0].payload["labels"], json!(["smbcraft", "Stock"]));
    assert_eq!(
        e.ws.tasks.len(),
        tasks_before,
        "no task in SMBCraft's own list"
    );
    Ok(())
}

#[test]
fn billed_time_goes_to_billcraft_one_event_per_rate() -> Result<(), String> {
    let mut l = linked()?;
    let bus = l.dir.join("bus");
    let e = &mut l.engine;
    for (member, minutes) in [("mem_sandra", 90), ("mem_steve", 60), ("mem_sandra", 30)] {
        let r = dispatch(
            e,
            Command::LogTime {
                id: None,
                member_id: member.into(),
                date: Some("2026-11-30".into()),
                minutes,
                contract_id: None,
                client_id: Some("cli_happylab".into()),
                project: None,
                note: None,
                billable: Some(true),
            },
        );
        assert_eq!(r["ok"], true, "{r}");
    }
    let invoices_before = e.ws.invoices.len();
    let r = dispatch(
        e,
        Command::BillTime {
            client_id: "cli_happylab".into(),
            until: None,
        },
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["data"]["invoice"]["id"], "INV-TS-Happylab Wien-20261201");
    let mut sent: Vec<(f64, i64)> = pending(&bus, "billcraft")
        .map_err(|err| err.to_string())?
        .iter()
        .map(|ev| {
            (
                ev.payload["hours"].as_f64().unwrap_or_default(),
                ev.payload["rate_cents"].as_i64().unwrap_or_default(),
            )
        })
        .collect();
    sent.sort_by_key(|(_, rate)| *rate);
    assert_eq!(sent, vec![(1.0, 12_000), (2.0, 14_000)]);
    assert_eq!(
        e.ws.invoices.len(),
        invoices_before,
        "no invoice in SMBCraft"
    );
    assert!(e
        .ws
        .time_entries
        .iter()
        .filter(|t| t.client_id == "cli_happylab" && t.date == "2026-11-30")
        .all(|t| t.invoice_id == "INV-TS-Happylab Wien-20261201"));
    Ok(())
}

#[test]
fn unlinked_engines_keep_using_their_own_records() -> Result<(), String> {
    let mut e = SmbEngine::new_with_demo();
    let before = e.ws.tasks.len();
    let r = dispatch(
        &mut e,
        Command::RequestTask {
            title: "Renew domain".into(),
            description: None,
            project: Some("IT".into()),
            priority: None,
            due_date: None,
            assignee: None,
        },
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(e.ws.tasks.len(), before + 1);
    assert!(e
        .workflow_source(&Source::LowStock { at_most: 5 }, e.today())?
        .get("from")
        .is_none());
    Ok(())
}

#[test]
fn invoices_go_through_billcraft_and_every_read_sees_them() -> Result<(), String> {
    let mut l = linked()?;
    let bus = l.dir.join("bus");
    let e = &mut l.engine;
    let own = e.ws.invoices.clone();
    let r = dispatch(
        e,
        Command::AddInvoice {
            id: None,
            client_id: "cli_tuw".into(),
            title: "Robotics workshop".into(),
            amount_cents: 150_000,
            due_date: Some("2026-12-31".into()),
        },
    );
    assert_eq!(r["ok"], true, "{r}");
    let inv = &r["data"]["invoice"];
    let id = inv["id"].as_str().unwrap_or_default().to_string();
    assert!(id.starts_with("INV-SMB-20261201-"), "{id}");
    assert_eq!(
        (
            inv["amount_cents"].as_i64(),
            inv["net_cents"].as_i64(),
            inv["status"].as_str()
        ),
        (Some(150_000), Some(125_000), Some("Draft"))
    );
    assert_eq!(inv["client_name"], "TU Wien Robotics Lab");
    assert_eq!(e.ws.invoices, own, "nothing in SMBCraft's own invoices");

    let listed = dispatch(e, Command::ListInvoices);
    assert!(listed["data"]["invoices"]
        .as_array()
        .is_some_and(|a| a.iter().any(|i| i["id"] == id.as_str())));
    let sent = dispatch(e, Command::SendInvoice { id: id.clone() });
    assert_eq!(sent["data"]["invoice"]["status"], "Sent", "{sent}");
    let paid = dispatch(e, Command::MarkInvoicePaid { id: id.clone() });
    assert_eq!(paid["data"]["invoice"]["status"], "Paid", "{paid}");
    // BillCraft's own notices went out on the bus.
    let notices: Vec<String> = pending(&bus, "gaincraft")
        .map_err(|err| err.to_string())?
        .into_iter()
        .map(|ev| ev.kind)
        .collect();
    assert_eq!(notices, vec!["invoice.issued", "invoice.paid"]);

    let s = e.compute_summary();
    assert_eq!(s.paid_revenue_cents, 150_000);
    assert_eq!(s.outstanding_cents, 50_000 + 1_200 + 1_200);
    assert_eq!(s.invoice_count, 4);
    let csv = dispatch(
        e,
        Command::ExportCsv {
            entity: "invoices".into(),
        },
    );
    assert!(csv["data"]["csv"].as_str().is_some_and(|c| c.contains(&id)));
    assert!(crate::assistant::context(e).contains(&id));

    assert_eq!(
        dispatch(
            e,
            Command::MarkInvoicePaid {
                id: "INV-NONE".into()
            }
        )["ok"],
        false
    );
    let unknown = dispatch(
        e,
        Command::AddInvoice {
            id: None,
            client_id: "cli_nobody".into(),
            title: "x".into(),
            amount_cents: 100,
            due_date: None,
        },
    );
    assert_eq!(unknown["ok"], false);
    Ok(())
}
