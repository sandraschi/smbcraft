//! SMBCraft linked to the embedded crafts: reads come from BillCraft,
//! StockCraft, TaskCraft, BuchCraft and ContractCraft; invoices, tasks, stock,
//! expenses and contracts are written through those crafts' own stores, billed
//! time goes out as bus events, and SMBCraft's own records stay untouched.

use crate::model::TaskPriority;
use crate::shopbus::pending;
use crate::workflows::{RunStatus, Source, WorkflowRun};
use crate::{dispatch, Command, CraftLinks, SmbEngine};
use chrono::NaiveDate;
use rusqlite::Connection;
use serde_json::Value;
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
    {
        use taskcraft_store::{NewIssue, Priority, Status, Tracker};
        let e = |err: taskcraft_store::TaskError| err.to_string();
        let mut t = Tracker::open(&dir.join("taskcraft.db")).map_err(e)?;
        t.create_project("OPS", "Ops", None).map_err(e)?;
        for (title, priority, due) in [
            (
                "Call the bank",
                Priority::High,
                NaiveDate::from_ymd_opt(2026, 12, 3),
            ),
            ("Old", Priority::Low, None),
        ] {
            let issue = NewIssue {
                project: "OPS".into(),
                title: title.into(),
                status: Some(Status::Todo),
                priority: Some(priority),
                due_date: due,
                ..Default::default()
            };
            t.create_issue(&issue, "test").map_err(e)?;
        }
        t.move_issue("OPS-2", Status::Done, true, "test")
            .map_err(e)?;
    }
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
fn low_stock_workflow_files_tasks_in_taskcraft() -> Result<(), String> {
    let mut l = linked()?;
    let bus = l.dir.join("bus");
    let dir = l.dir.clone();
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
    // Filed directly, not through TaskCraft's inbox.
    assert!(pending(&bus, "taskcraft")
        .map_err(|err| err.to_string())?
        .is_empty());
    let t =
        taskcraft_store::Tracker::open(&dir.join("taskcraft.db")).map_err(|err| err.to_string())?;
    let filed = t.issue("OPS-3").map_err(|err| err.to_string())?;
    assert_eq!(filed.title, "Reorder MUG-01 Mug (2 left)");
    assert_eq!(filed.priority.as_str(), "high");
    assert!(filed.labels.iter().any(|l| l == "smbcraft"));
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
            tax: None,
            net: None,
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
    // BillCraft refuses to issue without the § 11 UStG data: SMBCraft
    // clients have no postal address, so it is entered in BillCraft.
    let refused = dispatch(e, Command::SendInvoice { id: id.clone() });
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(refused["error"]
        .as_str()
        .is_some_and(|m| m.contains("customer's address")));
    {
        use billcraft_core::{BillStore, CompanyProfile, XrParty};
        let store = BillStore::open(l.dir.join("billcraft.db")).map_err(|e| e.to_string())?;
        store
            .save_xrechnung_party(
                "seller",
                &XrParty {
                    name: "Joe Mocky Consulting e.U.".into(),
                    street: "Mockgasse 1".into(),
                    city: "Wien".into(),
                    postcode: "1090".into(),
                    country: "AT".into(),
                    email: "office@mocky.invalid".into(),
                    vat_id: Some("ATU12345678".into()),
                    ..Default::default()
                },
            )
            .map_err(|e| e.to_string())?;
        store
            .set_company_profile(&CompanyProfile {
                legal_form: "Einzelunternehmen".into(),
                ..Default::default()
            })
            .map_err(|e| e.to_string())?;
        store
            .set_customer_address(&id, "Karlsplatz 13", "1040", "Wien", "AT")
            .map_err(|e| e.to_string())?;
    }
    let e = &mut l.engine;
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
    // The two issued invoices; BillCraft's draft INV-DRAFT is not owed yet.
    assert_eq!(s.outstanding_cents, 50_000 + 1_200);
    assert_eq!(
        Some(s.outstanding_cents),
        e.workflow_metrics(e.today())["outstanding_cents"].as_i64()
    );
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
            tax: None,
            net: None,
        },
    );
    assert_eq!(unknown["ok"], false);
    Ok(())
}

#[test]
fn tasks_are_taskcraft_issues_and_every_read_sees_them() -> Result<(), String> {
    let mut l = linked()?;
    let e = &mut l.engine;
    let own = e.ws.tasks.clone();
    let before = e.compute_summary().open_task_count;
    let r = dispatch(
        e,
        Command::AddTask {
            id: None,
            title: "Renew domain".into(),
            project: Some("IT".into()),
            priority: Some(TaskPriority::High),
        },
    );
    assert_eq!(r["ok"], true, "{r}");
    let key = r["data"]["issue"].as_str().unwrap_or_default().to_string();
    assert!(key.starts_with("OPS-"), "{key}");
    assert_eq!(e.ws.tasks, own, "nothing in SMBCraft's own tasks");
    assert!(e.compute_summary().open_task_count > before);
    assert!(e.compute_cockpit()["risks"].as_array().is_some_and(|r| r
        .iter()
        .any(|x| x.as_str().is_some_and(|x| x.contains(&key)))));
    let listed = dispatch(e, Command::ListTasks);
    assert!(listed["data"]["tasks"].as_array().is_some_and(|a| a
        .iter()
        .any(|t| t["id"] == key.as_str() && t["done"] == false)));

    let open_before = e.compute_summary().open_task_count;
    let done = dispatch(e, Command::ToggleTask { id: key.clone() });
    assert_eq!(done["data"]["task"]["done"], true, "{done}");
    assert!(e.compute_summary().open_task_count < open_before);
    let again = dispatch(e, Command::ToggleTask { id: key.clone() });
    assert_eq!(again["data"]["task"]["done"], false, "{again}");
    let csv = dispatch(
        e,
        Command::ExportCsv {
            entity: "tasks".into(),
        },
    );
    assert!(csv["data"]["csv"]
        .as_str()
        .is_some_and(|c| c.contains(&key)));
    assert_eq!(
        dispatch(
            e,
            Command::ToggleTask {
                id: "OPS-99".into()
            }
        )["ok"],
        false
    );
    Ok(())
}

#[test]
fn attention_lists_the_embedded_crafts_records_by_name() -> Result<(), String> {
    let mut l = linked()?;
    l.engine.set_today(NaiveDate::from_ymd_opt(2026, 12, 21));
    let items = l.engine.attention();
    let late: Vec<(&str, &str)> = items
        .iter()
        .filter(|i| i.kind == crate::attention::AttentionKind::OverdueInvoice)
        .map(|i| (i.id.as_str(), i.subject.as_str()))
        .collect();
    assert_eq!(
        late,
        [("INV-SHOP-wholesalecraft-B-7", "ACME"), ("INV-NEW", "Ada")],
        "BillCraft's late invoices, the longest wait first"
    );
    Ok(())
}

#[test]
fn onboarding_tasks_reach_taskcraft() -> Result<(), String> {
    let l = linked()?;
    let mut e = l.engine.clone();
    let before = e.tasks_view().len();
    let v = dispatch(
        &mut e,
        Command::OnboardEmployee {
            name: "Joe Mocky (mock)".into(),
            role_title: "CTO".into(),
            department: None,
            email: None,
            hourly_rate_cents: 0,
            rbac_role: crate::Role::Ops,
            assign_asset_id: None,
        },
    );
    assert_eq!(v["data"]["tasks_filed"], 2, "{v}");
    let tasks = e.tasks_view();
    assert_eq!(tasks.len(), before + 2);
    assert!(tasks.iter().any(|t| t.title.contains("Joe Mocky (mock)")));
    Ok(())
}

#[test]
fn taskcraft_without_projects_gets_one_for_smbcraft() -> Result<(), String> {
    let mut l = linked()?;
    let _ = std::fs::remove_file(l.dir.join("taskcraft.db"));
    let r = dispatch(
        &mut l.engine,
        Command::RequestTask {
            title: "Call the tax office".into(),
            description: Some("About the U30.".into()),
            project: None,
            priority: None,
            due_date: Some("2026-12-10".into()),
            assignee: None,
        },
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(
        r["data"]["issue"],
        format!("{}-1", crate::tasking::PROJECT_KEY)
    );
    let bad = dispatch(
        &mut l.engine,
        Command::RequestTask {
            title: "x".into(),
            description: None,
            project: None,
            priority: None,
            due_date: Some("10.12.2026".into()),
            assignee: None,
        },
    );
    assert_eq!(bad["ok"], false);
    Ok(())
}

#[test]
fn products_are_stockcraft_items_and_every_read_sees_them() -> Result<(), String> {
    let mut l = linked()?;
    let e = &mut l.engine;
    let own = e.ws.products.clone();
    let before = e.compute_summary().product_count;
    let add = |e: &mut SmbEngine| {
        dispatch(
            e,
            Command::AddProduct {
                id: None,
                sku: "TEE-01".into(),
                name: "Tee".into(),
                unit_price_cents: 900,
                stock_qty: 10,
            },
        )
    };
    let r = add(e);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["data"]["product"]["id"], "TEE-01");
    assert_eq!(add(e)["ok"], false, "a SKU is added once");
    let stock = |e: &mut SmbEngine| {
        dispatch(e, Command::ListProducts)["data"]["products"]
            .as_array()
            .and_then(|a| a.iter().find(|p| p["sku"] == "TEE-01").cloned())
            .and_then(|p| p["stock_qty"].as_i64())
    };
    let start = stock(e).ok_or("TEE-01 not listed")?;
    let out = dispatch(
        e,
        Command::AdjustStock {
            id: "TEE-01".into(),
            delta_qty: -4,
        },
    );
    assert_eq!(out["ok"], true, "{out}");
    let after_out = stock(e).ok_or("TEE-01 gone")?;
    assert!(after_out < start);
    let short = dispatch(
        e,
        Command::AdjustStock {
            id: "TEE-01".into(),
            delta_qty: -(after_out + 1),
        },
    );
    assert_eq!(short["ok"], false, "StockCraft refuses negative stock");
    assert_eq!(stock(e), Some(after_out), "a refused issue moves nothing");
    let back = dispatch(
        e,
        Command::AdjustStock {
            id: "TEE-01".into(),
            delta_qty: 2,
        },
    );
    assert_eq!(
        back["data"]["product"]["unit_price_cents"], 900,
        "receipts keep the average cost"
    );
    assert!(stock(e).is_some_and(|q| q > after_out));
    assert_eq!(e.ws.products, own, "nothing in SMBCraft's own products");

    assert!(e.compute_summary().product_count > before);
    assert!(e.compute_cockpit()["risks"].as_array().is_some_and(|r| r
        .iter()
        .any(|x| x.as_str().is_some_and(|x| x.contains("MUG-01")))));
    let csv = dispatch(
        e,
        Command::ExportCsv {
            entity: "products".into(),
        },
    );
    assert!(csv["data"]["csv"]
        .as_str()
        .is_some_and(|c| c.contains("TEE-01")));
    assert_eq!(
        dispatch(
            e,
            Command::AdjustStock {
                id: "NOPE".into(),
                delta_qty: 1
            }
        )["ok"],
        false
    );
    Ok(())
}

#[test]
fn expenses_are_buchcraft_drafts_a_bookkeeper_approves() -> Result<(), String> {
    let mut l = linked()?;
    let dir = l.dir.clone();
    let e = &mut l.engine;
    let own = e.ws.expenses.clone();
    let before = e.compute_summary();
    let add = |e: &mut SmbEngine, vendor: &str, category: &str, cents: i64, deductible: bool| {
        dispatch(
            e,
            Command::AddExpense {
                id: None,
                vendor: vendor.into(),
                category: category.into(),
                amount_cents: cents,
                date: Some("2026-11-28".into()),
                deductible: Some(deductible),
                notes: None,
                tax: None,
                vendor_country: None,
            },
        )
    };
    let hosting = add(e, "Hetzner", "Infrastructure", 4_900, true);
    assert_eq!(hosting["ok"], true, "{hosting}");
    assert_eq!(hosting["data"]["category_matched"], true);
    let draft_id = hosting["data"]["expense"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(draft_id.starts_with("BD-"), "{draft_id}");
    let net = hosting["data"]["expense"]["amount_cents"]
        .as_i64()
        .unwrap_or_default();
    assert!(net < 4_900 && net > 0, "input VAT is split off: {net}");
    let private = add(e, "Bakery", "Office supplies", 1_200, false);
    assert_eq!(
        private["data"]["expense"]["amount_cents"], 1_200,
        "no input VAT when not deductible"
    );
    let odd = add(e, "Kiosk", "Snacks", 500, true);
    assert_eq!(
        odd["data"]["category_matched"], false,
        "unknown categories are flagged"
    );
    assert_eq!(e.ws.expenses, own, "nothing in SMBCraft's own expenses");
    let after = e.compute_summary();
    assert!(after.total_expenses_cents > before.total_expenses_cents);
    assert!(after.expense_count > before.expense_count);

    // The bookkeeper approves the hosting draft in BuchCraft.
    let draft_no: i64 = draft_id
        .trim_start_matches("BD-")
        .parse()
        .map_err(|_| "draft id")?;
    {
        let mut ledger = buchcraft_store::Ledger::open(&dir.join("buchcraft.db"))
            .map_err(|err| err.to_string())?;
        ledger
            .approve_draft(draft_no)
            .map_err(|err| err.to_string())?;
    }
    let ids = |e: &mut SmbEngine| -> Vec<String> {
        dispatch(e, Command::ListExpenses)["data"]["expenses"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x["id"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    let listed = ids(e);
    let booked = listed
        .iter()
        .find(|id| id.starts_with("BK-"))
        .cloned()
        .ok_or("approved draft not listed as booked")?;
    assert!(
        !listed.contains(&draft_id),
        "an approved draft is no longer a draft"
    );
    let csv = dispatch(
        e,
        Command::ExportCsv {
            entity: "expenses".into(),
        },
    );
    assert!(csv["data"]["csv"]
        .as_str()
        .is_some_and(|c| c.contains("Hetzner")));

    // Deleting reverses the booked entry and discards an open draft.
    let gone = dispatch(e, Command::DeleteExpense { id: booked.clone() });
    assert!(gone["data"]["reversed_by"].is_i64(), "{gone}");
    let other_draft = private["data"]["expense"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let dropped = dispatch(
        e,
        Command::DeleteExpense {
            id: other_draft.clone(),
        },
    );
    assert_eq!(dropped["ok"], true, "{dropped}");
    let left = ids(e);
    assert!(
        !left.contains(&booked) && !left.contains(&other_draft),
        "{left:?}"
    );
    assert_eq!(
        dispatch(
            e,
            Command::DeleteExpense {
                id: "BK-999-7650".into()
            }
        )["ok"],
        false
    );
    Ok(())
}

#[test]
fn contracts_are_contractcraft_drafts_executed_there() -> Result<(), String> {
    use contractcraft_store::{Contracts, Status};
    let mut l = linked()?;
    let dir = l.dir.clone();
    let e = &mut l.engine;
    let own = e.ws.contracts.clone();
    let before = e.compute_summary();
    let add = |e: &mut SmbEngine, id: Option<&str>, title: &str| {
        dispatch(
            e,
            Command::AddContract {
                id: id.map(str::to_string),
                client_id: "cli_happylab".into(),
                title: title.into(),
                value_cents: 1_200_000,
                renewal_date: Some("2027-12-31".into()),
            },
        )
    };
    let made = add(e, None, "Robot lab support");
    assert_eq!(made["ok"], true, "{made}");
    assert_eq!(made["data"]["in"], "contractcraft");
    let number = made["data"]["contract"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(number.starts_with("C-2026-"), "{number}");
    assert_eq!(made["data"]["contract"]["status"], "draft");
    assert_eq!(made["data"]["contract"]["client_id"], "cli_happylab");
    assert!(
        made["data"]["contract"]["renewal_date"]
            .as_str()
            .is_some_and(|d| d >= "2027-12-31"),
        "the term covers the renewal date: {made}"
    );
    assert_eq!(
        add(e, Some("ctr_mine"), "Own id")["ok"],
        false,
        "ContractCraft numbers contracts itself"
    );
    assert_eq!(e.ws.contracts, own, "nothing in SMBCraft's own contracts");
    assert_eq!(
        e.compute_summary().active_contract_value_cents,
        0,
        "a draft is not active value"
    );
    assert!(e.compute_summary().contract_count > before.contract_count);
    assert_eq!(
        dispatch(e, Command::CompleteContract { id: number.clone() })["ok"],
        false,
        "a draft cannot be completed from SMBCraft"
    );

    // Reviewed, sealed and executed in ContractCraft.
    {
        let store = Contracts::open(&dir.join("contractcraft.db")).map_err(|x| x.to_string())?;
        let x = |err: contractcraft_store::ContractError| err.to_string();
        store
            .transition(&number, Status::UnderReview, "legal", "")
            .map_err(x)?;
        let c = store
            .transition(&number, Status::PendingSignature, "legal", "")
            .map_err(x)?;
        store
            .add_seal(
                &c,
                c.current_version,
                "00",
                "2026-12-01T10:00:00Z",
                "sig",
                "key",
            )
            .map_err(x)?;
        store
            .transition(&number, Status::Executed, "legal", "")
            .map_err(x)?;
    }
    let active = e.compute_summary();
    assert!(active.active_contract_value_cents > before.active_contract_value_cents);
    let renewing = items(e, Source::RenewingContracts { within_days: 400 })?;
    assert!(
        renewing.iter().any(|r| r["id"] == number.as_str()),
        "{renewing:?}"
    );
    let logged = dispatch(
        e,
        Command::LogTime {
            id: None,
            member_id: "mem_sandra".into(),
            date: Some("2026-11-30".into()),
            minutes: 60,
            contract_id: Some(number.clone()),
            client_id: None,
            project: None,
            note: None,
            billable: Some(true),
        },
    );
    assert_eq!(
        logged["ok"], true,
        "time logs against a ContractCraft contract: {logged}"
    );
    let found = dispatch(
        e,
        Command::SearchAll {
            query: "robot lab".into(),
        },
    );
    assert!(found["data"]["contracts"]
        .as_array()
        .is_some_and(|a| a.iter().any(|c| c["id"] == number.as_str())));

    // Completing from SMBCraft expires it in ContractCraft.
    let done = dispatch(e, Command::CompleteContract { id: number.clone() });
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(done["data"]["contract"]["status"], "completed");
    assert_eq!(done["data"]["contractcraft_status"], "expired");
    assert!(e.compute_summary().active_contract_value_cents < active.active_contract_value_cents);

    // A contract cancelled in ContractCraft drops out of SMBCraft.
    let other = add(e, None, "Never signed");
    let other_no = other["data"]["contract"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    {
        let store = Contracts::open(&dir.join("contractcraft.db")).map_err(|x| x.to_string())?;
        store
            .transition(&other_no, Status::Cancelled, "legal", "client declined")
            .map_err(|x| x.to_string())?;
    }
    let listed = dispatch(e, Command::ListContracts);
    assert!(listed["data"]["contracts"]
        .as_array()
        .is_some_and(|a| a.iter().all(|c| c["id"] != other_no.as_str())));
    Ok(())
}
