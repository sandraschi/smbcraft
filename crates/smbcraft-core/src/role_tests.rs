//! What a role may see and change, beyond the check on a single command:
//! undo, starting the company over, and figures read from other crafts.

use crate::auth::Role;
use crate::{db, dispatch, Command, SmbEngine, SmbError};
use rusqlite::Connection;
use serde_json::Value;
use std::path::{Path, PathBuf};

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn temp_dir(tag: &str) -> Result<Dir, SmbError> {
    let dir = std::env::temp_dir().join(format!("smb_{tag}_{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).map_err(|e| SmbError::Io(e.to_string()))?;
    Ok(Dir(dir))
}

fn denied(res: &Value) -> bool {
    res["ok"] == false
        && res["error"]
            .as_str()
            .is_some_and(|e| e.contains("Access denied"))
}

fn as_role(engine: &mut SmbEngine, role: Role, cmd: Command) -> Value {
    engine.set_role(role);
    dispatch(engine, cmd)
}

fn stock(delta_qty: i64) -> Command {
    Command::AdjustStock {
        id: "prd_kit".into(),
        delta_qty,
    }
}

#[test]
fn a_viewer_cannot_undo() {
    let mut e = SmbEngine::new_with_demo();
    let before = e.ws.clone();
    assert_eq!(as_role(&mut e, Role::Ceo, stock(3))["ok"], true);
    let changed = e.ws.clone();

    let res = as_role(&mut e, Role::Viewer, Command::Undo);
    assert!(denied(&res), "{res}");
    assert!(!e.can_undo(), "the window offers no undo either");
    assert_eq!(e.ws, changed, "nothing was taken back");

    assert_eq!(as_role(&mut e, Role::Ceo, Command::Undo)["ok"], true);
    assert_eq!(e.ws, before, "the refused undo is still there for the CEO");

    let res = as_role(&mut e, Role::Viewer, Command::Redo);
    assert!(denied(&res), "{res}");
    assert!(!e.can_redo());
    assert_eq!(as_role(&mut e, Role::Ceo, Command::Redo)["ok"], true);
    assert_eq!(e.ws, changed);
}

#[test]
fn undo_stops_at_a_change_the_role_could_not_have_made() {
    let mut e = SmbEngine::new_with_demo();
    let add = Command::AddAccount {
        id: None,
        name: "Reserve".into(),
        institution: None,
        balance_cents: 100,
    };
    assert_eq!(as_role(&mut e, Role::Finance, add)["ok"], true);
    let with_account = e.ws.clone();
    assert_eq!(as_role(&mut e, Role::Stockroom, stock(1))["ok"], true);

    // Their own change, then the colleague's.
    assert_eq!(dispatch(&mut e, Command::Undo)["data"]["undone"], true);
    assert_eq!(e.ws, with_account);
    let res = dispatch(&mut e, Command::Undo);
    assert!(denied(&res), "{res}");
    assert_eq!(e.ws, with_account);
}

#[test]
fn ops_cannot_start_the_company_over() {
    let mut e = SmbEngine::new_with_demo();
    let before = e.ws.clone();
    let commands = [
        Command::BootstrapCompany {
            company_name: "Other".into(),
            country: "AT".into(),
            mode: "solo".into(),
            form_id: "at_eu".into(),
            currency: None,
            reset_demo: true,
        },
        Command::ImportSetupcraft { root: None },
        Command::SetJurisdiction {
            country: "UK".into(),
            currency: None,
        },
        Command::AddShareholder {
            id: None,
            name: "Somebody".into(),
            role: None,
            shares: 1000,
            vesting_months: None,
            cliff_months: None,
            start_date: None,
            paid_in_cents: None,
            eighty_three_b_filed: None,
        },
        Command::RemoveShareholder { id: "x".into() },
        Command::ToggleShareholder83b { id: "x".into() },
        Command::ListShareholders,
    ];
    for cmd in commands {
        let what = format!("{cmd:?}");
        let res = as_role(&mut e, Role::Ops, cmd);
        assert!(denied(&res), "{what}: {res}");
    }
    assert_eq!(e.ws, before);
}

#[test]
fn watching_the_bus_needs_the_right_to_edit_workflows() -> Result<(), SmbError> {
    let dir = temp_dir("watch")?;
    let mut e = SmbEngine::new_with_demo();
    let watch = Command::WatchBus {
        root: Some(dir.0.display().to_string()),
        dry_run: false,
    };
    let res = as_role(&mut e, Role::Viewer, watch);
    assert!(denied(&res), "{res}");
    Ok(())
}

fn craft_db(dir: &Path, file: &str, sql: &str) -> Result<(), SmbError> {
    Connection::open(dir.join(file))?.execute_batch(sql)?;
    Ok(())
}

#[test]
fn a_viewer_gets_no_receivables_from_fleet_status_or_search() -> Result<(), SmbError> {
    let dir = temp_dir("fleet")?;
    craft_db(
        &dir.0,
        "billcraft.db",
        "CREATE TABLE invoices (id TEXT PRIMARY KEY, customer_name TEXT, status TEXT, due_date TEXT, gross_cents INTEGER);
         INSERT INTO invoices VALUES ('INV-1', 'Northwind', 'issued', '2099-01-01', 120000);",
    )?;
    craft_db(
        &dir.0,
        "taskcraft.db",
        "CREATE TABLE issues (id TEXT PRIMARY KEY, title TEXT, status TEXT);
         INSERT INTO issues VALUES ('t1', 'Call Northwind', 'todo');",
    )?;
    let db_dir = Some(dir.0.display().to_string());
    let status = Command::FleetStatus {
        db_dir: db_dir.clone(),
    };
    let search = Command::FleetSearch {
        query: "Northwind".into(),
        limit: Some(1),
        db_dir,
    };
    let mut e = SmbEngine::new_with_demo();

    let all = as_role(&mut e, Role::Ceo, status.clone());
    assert_eq!(all["data"]["kpis"]["bill_receivables_cents"], 120_000);

    let res = as_role(&mut e, Role::Viewer, status);
    assert_eq!(res["ok"], true, "{res}");
    let data = &res["data"];
    let kpis = &data["kpis"];
    // Left out, not zero: zero would read as "nobody owes us anything".
    assert!(kpis.get("bill_receivables_cents").is_none(), "{kpis}");
    assert!(kpis.get("team_employees").is_none(), "{kpis}");
    assert_eq!(kpis["task_open_issues"], 1);
    let crafts = data["crafts"].as_array().cloned().unwrap_or_default();
    assert!(crafts.iter().any(|c| c["id"] == "taskcraft"));
    assert!(!crafts.iter().any(|c| c["id"] == "billcraft"));
    assert_eq!(data["crafts_total"], crafts.len());

    // With room for one hit, the hidden invoice does not use it up.
    let res = as_role(&mut e, Role::Viewer, search);
    assert_eq!(res["data"]["count"], 1, "{res}");
    assert_eq!(res["data"]["hits"][0]["craft"], "TaskCraft");
    Ok(())
}

#[test]
fn bus_history_shows_only_crafts_the_role_may_see() {
    let mut e = SmbEngine::new_with_demo();
    for inbox in ["billcraft", "taskcraft"] {
        e.ws.shop_imports.push(crate::shopbus::ImportRecord {
            id: format!("ev_{inbox}"),
            inbox: inbox.into(),
            kind: "order.paid".into(),
            source: "webshopcraft".into(),
            at: String::new(),
            outcome: "applied".into(),
            note: String::new(),
        });
    }
    let inboxes = |e: &SmbEngine| -> Vec<String> {
        e.bus_status(Path::new("no-such-bus"))["recent"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|r| r["inbox"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    };
    assert_eq!(inboxes(&e).len(), 2);
    e.set_role(Role::Viewer);
    assert_eq!(inboxes(&e), ["taskcraft"]);
}

#[test]
fn the_assistant_gets_the_cap_table_only_with_the_right_to_see_the_team() {
    let mut e = SmbEngine::new_with_demo();
    let add = Command::AddShareholder {
        id: None,
        name: "Quiet Investor".into(),
        role: None,
        shares: 1000,
        vesting_months: None,
        cliff_months: None,
        start_date: None,
        paid_in_cents: None,
        eighty_three_b_filed: None,
    };
    assert_eq!(dispatch(&mut e, add)["ok"], true);
    let text = |e: &SmbEngine| crate::assistant::context(e);
    assert!(text(&e).contains("Quiet Investor"));
    e.set_role(Role::Finance);
    assert!(!text(&e).contains("Quiet Investor"));
}

#[test]
fn a_member_keeps_their_role_through_a_save() -> Result<(), SmbError> {
    let dir = temp_dir("member_role")?;
    let path = dir.0.join("smbcraft.db");
    let mut e = SmbEngine::open_or_seed(&path)?;
    for role in Role::all() {
        e.ws.members[0].rbac_role = *role;
        e.save_db(&path)?;
        let back = db::load_from_db(&path)?.map(|ws| ws.members[0].rbac_role);
        assert_eq!(back, Some(*role));
    }
    Ok(())
}

fn workflow(run_as: Role) -> Result<crate::workflows::Workflow, SmbError> {
    serde_json::from_value(serde_json::json!({
        "name": "Ask once", "run_as": run_as, "trigger": { "kind": "manual" },
        "steps": [{ "kind": "ai", "prompt": "Say hi to {{company}}", "into": "hi" }]
    }))
    .map_err(|e| SmbError::Serialization(e.to_string()))
}

/// Save a workflow as the CEO and return its id.
fn saved_workflow(e: &mut SmbEngine, run_as: Role) -> Result<String, SmbError> {
    let workflow = workflow(run_as)?;
    let res = as_role(e, Role::Ceo, Command::SaveWorkflow { workflow });
    assert_eq!(res["ok"], true, "{res}");
    Ok(res["data"]["workflow"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string())
}

#[test]
fn undo_does_not_bring_back_a_workflow_the_role_does_not_cover() -> Result<(), SmbError> {
    let mut e = SmbEngine::new_with_demo();
    let id = saved_workflow(&mut e, Role::Ceo)?;
    let delete = Command::DeleteWorkflow { id };
    assert_eq!(as_role(&mut e, Role::Ceo, delete)["ok"], true);
    let res = as_role(&mut e, Role::Ops, Command::Undo);
    assert!(denied(&res), "{res}");
    assert_eq!(as_role(&mut e, Role::Ceo, Command::Undo)["ok"], true);
    Ok(())
}

#[test]
fn undo_does_not_take_back_a_later_run_of_somebody_else() -> Result<(), SmbError> {
    let mut e = SmbEngine::new_with_demo();
    let id = saved_workflow(&mut e, Role::Ceo)?;
    assert_eq!(as_role(&mut e, Role::Stockroom, stock(1))["ok"], true);
    let run = Command::RunWorkflow { id, dry_run: false };
    assert_eq!(as_role(&mut e, Role::Ceo, run)["ok"], true);
    let runs = e.ws.workflow_runs.clone();

    let res = as_role(&mut e, Role::Stockroom, Command::Undo);
    assert_eq!(res["data"]["undone"], true, "{res}");
    assert_eq!(e.ws.workflow_runs, runs);
    Ok(())
}

#[test]
fn undo_does_not_take_back_a_later_import() {
    let mut e = SmbEngine::new_with_demo();
    e.ws.demo = false;
    assert_eq!(as_role(&mut e, Role::Stockroom, stock(1))["ok"], true);
    let before = e.ws.clone();
    let payload = serde_json::json!({ "company": { "name": "Imported" } });
    assert!(e.import_setupcraft_payload(&payload).is_ok());

    let res = as_role(&mut e, Role::Stockroom, Command::Undo);
    assert!(denied(&res), "{res}");
    assert_eq!(e.ws.title, "Imported");
    // The import is a change of its own.
    assert_eq!(as_role(&mut e, Role::Ceo, Command::Undo)["ok"], true);
    assert_eq!(e.ws, before);
}

/// Hours sent to BillCraft are on an invoice there. Going back to before
/// would unlock them, and they could be billed again.
#[test]
fn hours_handed_to_billcraft_cannot_be_unlocked_by_undo() -> Result<(), SmbError> {
    let dir = temp_dir("bill_undo")?;
    let mut e = SmbEngine::new_with_demo();
    e.set_craft_links(Some(crate::CraftLinks {
        db_dir: Some(dir.0.clone()),
        bus_root: dir.0.join("bus"),
    }));
    let log = Command::AddClient {
        id: None,
        name: "Later".into(),
        company: None,
        email: None,
        notes: None,
    };
    assert_eq!(as_role(&mut e, Role::Ceo, log)["ok"], true);
    let bill = Command::BillTime {
        client_id: "cli_storytold".into(),
        until: None,
    };
    let res = dispatch(&mut e, bill);
    assert_eq!(
        res["data"]["invoice"]["status"], "sent to BillCraft",
        "{res}"
    );
    let entries = e.ws.time_entries.clone();
    let _ = dispatch(&mut e, Command::Undo);
    assert_eq!(e.ws.time_entries, entries);
    assert!(!e.can_undo());
    Ok(())
}

#[test]
fn a_refused_change_leaves_the_undo_history_alone() -> Result<(), SmbError> {
    let mut e = SmbEngine::new_with_demo();
    let id = saved_workflow(&mut e, Role::Ceo)?;
    assert_eq!(as_role(&mut e, Role::Ceo, stock(1))["ok"], true);
    assert_eq!(dispatch(&mut e, Command::Undo)["ok"], true);
    let mut takeover = workflow(Role::Ops)?;
    takeover.id = id;
    let refused = [
        (Role::Ops, Command::SaveWorkflow { workflow: takeover }),
        (Role::Ceo, Command::RemoveShareholder { id: "none".into() }),
        (
            Role::Ceo,
            Command::ToggleShareholder83b { id: "none".into() },
        ),
        (
            Role::Ceo,
            Command::ToggleOnboardingStep {
                member_id: "mem_steve".into(),
                step_index: 99,
            },
        ),
    ];
    for (role, cmd) in refused {
        let what = format!("{cmd:?}");
        assert_eq!(as_role(&mut e, role, cmd)["ok"], false, "{what}");
        e.set_role(Role::Ceo);
        assert!(e.can_redo(), "{what}");
    }
    Ok(())
}

#[test]
fn hr_onboards_people_but_does_not_hand_out_assets() {
    let mut e = SmbEngine::new_with_demo();
    let asset = e.ws.assets[0].id.clone();
    let onboard = |assign_asset_id| Command::OnboardEmployee {
        name: "New Person".into(),
        role_title: "Clerk".into(),
        department: None,
        email: None,
        hourly_rate_cents: 0,
        rbac_role: Role::Viewer,
        assign_asset_id,
    };
    let assets = e.ws.assets.clone();
    let res = as_role(&mut e, Role::Hr, onboard(Some(asset.clone())));
    assert!(denied(&res), "{res}");
    assert_eq!(e.ws.assets, assets);
    assert_eq!(as_role(&mut e, Role::Hr, onboard(None))["ok"], true);
    assert_eq!(as_role(&mut e, Role::Ceo, onboard(Some(asset)))["ok"], true);

    // Taking that back, or doing it again, moves the asset too.
    let res = as_role(&mut e, Role::Hr, Command::Undo);
    assert!(denied(&res), "{res}");
    assert_eq!(as_role(&mut e, Role::Ceo, Command::Undo)["ok"], true);
    let res = as_role(&mut e, Role::Hr, Command::Redo);
    assert!(denied(&res), "{res}");
}

#[test]
fn bus_status_counts_only_what_the_role_may_see() -> Result<(), SmbError> {
    let dir = temp_dir("bus_counts")?;
    let mut e = SmbEngine::new_with_demo();
    assert_eq!(e.bus_status(&dir.0)["crafts"][0]["waiting"], 0);
    e.set_role(Role::Viewer);
    let status = e.bus_status(&dir.0);
    assert_eq!(status["crafts"][0]["craft"], "billcraft");
    assert!(status["crafts"][0].get("waiting").is_none(), "{status}");
    Ok(())
}

#[test]
fn a_workflow_step_cannot_clear_the_company() -> Result<(), SmbError> {
    let mut e = SmbEngine::new_with_demo();
    let mut workflow: crate::workflows::Workflow = serde_json::from_value(serde_json::json!({
        "name": "Start over", "run_as": Role::Ceo, "trigger": { "kind": "manual" },
        "steps": [
            { "kind": "approval", "message": "Go on?" },
            { "kind": "tool", "tool": "smb_founding_bootstrap", "args": {
                "company_name": "New", "country": "AT", "mode": "solo",
                "form_id": "at_epu", "reset_demo": true } },
        ]
    }))
    .map_err(|err| SmbError::Serialization(err.to_string()))?;
    let save = Command::SaveWorkflow {
        workflow: workflow.clone(),
    };
    assert_eq!(as_role(&mut e, Role::Ceo, save)["ok"], false);
    // Saved by a version that still took the argument.
    workflow.id = "wf_old".into();
    let id = workflow.id.clone();
    e.ws.workflows.push(workflow);
    let run = Command::RunWorkflow { id, dry_run: false };
    let res = as_role(&mut e, Role::Ceo, run);
    let run = res["data"]["run"]["id"].as_str().unwrap_or_default();
    let clients = e.ws.clients.clone();
    let res = as_role(&mut e, Role::Ceo, Command::ApproveRun { id: run.into() });
    assert_eq!(res["data"]["run"]["status"], "failed", "{res}");
    assert_eq!(e.ws.clients, clients);
    Ok(())
}

/// An approval counts once: undo must not put a finished run back to where a
/// person had just approved it.
#[test]
fn undo_does_not_bring_an_approval_back() -> Result<(), SmbError> {
    let mut e = SmbEngine::new_with_demo();
    let workflow = serde_json::from_value(serde_json::json!({
        "name": "Ask, then write", "run_as": Role::Ceo, "trigger": { "kind": "manual" },
        "steps": [
            { "kind": "approval", "message": "Go on?" },
            { "kind": "ai", "prompt": "A name", "into": "name" },
            { "kind": "tool", "tool": "smb_add_client", "args": { "name": "{{name}}" } },
        ]
    }))
    .map_err(|err| SmbError::Serialization(err.to_string()))?;
    let saved = as_role(&mut e, Role::Ceo, Command::SaveWorkflow { workflow });
    let id = saved["data"]["workflow"]["id"].as_str().unwrap_or_default();
    let run = Command::RunWorkflow {
        id: id.into(),
        dry_run: false,
    };
    let res = dispatch(&mut e, run);
    let id = res["data"]["run"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let approve = Command::ApproveRun { id: id.clone() };
    assert_eq!(dispatch(&mut e, approve)["ok"], true);
    assert_eq!(dispatch(&mut e, stock(1))["ok"], true);
    let answer = || Command::AnswerRun {
        id: id.clone(),
        answers: vec!["Once".into()],
    };
    let res = dispatch(&mut e, answer());
    assert_eq!(res["data"]["run"]["status"], "completed", "{res}");
    let runs = e.ws.workflow_runs.clone();

    while dispatch(&mut e, Command::Undo)["data"]["undone"] == true {
        assert_eq!(dispatch(&mut e, answer())["ok"], false);
        assert_eq!(e.ws.workflow_runs, runs);
    }
    while dispatch(&mut e, Command::Redo)["data"]["redone"] == true {
        assert_eq!(e.ws.workflow_runs, runs);
    }

    // Starting over empties the list; undoing that brings the runs back.
    assert_eq!(dispatch(&mut e, Command::ResetDemoSeed)["ok"], true);
    assert!(e.ws.workflow_runs.is_empty());
    assert_eq!(dispatch(&mut e, Command::Undo)["ok"], true);
    assert_eq!(e.ws.workflow_runs.len(), runs.len());
    // Doing it again empties the list again.
    assert_eq!(dispatch(&mut e, Command::Redo)["ok"], true);
    assert!(e.ws.workflow_runs.is_empty());
    Ok(())
}

/// The bus history says which events already started their workflows. Taken
/// back by undo, the next watch would start them a second time.
#[test]
fn undo_keeps_the_bus_history() -> Result<(), SmbError> {
    let dir = temp_dir("undo_bus")?;
    let io = |err: std::io::Error| SmbError::Io(err.to_string());
    let done = dir.0.join("billcraft").join("done");
    std::fs::create_dir_all(&done).map_err(io)?;
    let id = uuid::Uuid::new_v4().to_string();
    let event = serde_json::json!({
        "id": id, "source": "webshopcraft", "target": "billcraft", "kind": "order.paid",
        "created": chrono::Utc::now().to_rfc3339(), "payload": {},
    });
    std::fs::write(done.join(format!("{id}.json")), event.to_string()).map_err(io)?;
    let mut e = SmbEngine::new_with_demo();
    let watch = || Command::WatchBus {
        root: Some(dir.0.display().to_string()),
        dry_run: false,
    };
    assert_eq!(dispatch(&mut e, stock(1))["ok"], true);
    assert_eq!(dispatch(&mut e, watch())["ok"], true);
    assert_eq!(e.ws.shop_imports.len(), 1);
    assert_eq!(dispatch(&mut e, Command::Undo)["data"]["undone"], true);
    assert_eq!(e.ws.shop_imports.len(), 1);
    assert_eq!(dispatch(&mut e, watch())["ok"], true);
    assert_eq!(e.ws.shop_imports.len(), 1);
    Ok(())
}

fn paid_order(root: &Path, inbox: &str) -> Result<(), SmbError> {
    let io = |err: std::io::Error| SmbError::Io(err.to_string());
    let done = root.join(inbox).join("done");
    std::fs::create_dir_all(&done).map_err(io)?;
    let id = uuid::Uuid::new_v4().to_string();
    let event = serde_json::json!({
        "id": id, "source": "webshopcraft", "target": inbox, "kind": "order.paid",
        "created": chrono::Utc::now().to_rfc3339(), "payload": { "customer": "Secret Ltd" },
    });
    std::fs::write(done.join(format!("{id}.json")), event.to_string()).map_err(io)
}

fn on_paid_order(run_as: Role) -> Result<Command, SmbError> {
    let mut workflow = workflow(run_as)?;
    workflow.trigger = crate::workflows::Trigger::Event {
        event: "order.paid".into(),
    };
    Ok(Command::SaveWorkflow { workflow })
}

/// However the company is started over, an event starts its workflows once.
#[test]
fn starting_over_does_not_replay_bus_events() -> Result<(), SmbError> {
    let restart = || Command::BootstrapCompany {
        company_name: "New".into(),
        country: "AT".into(),
        mode: "solo".into(),
        form_id: "at_epu".into(),
        currency: None,
        reset_demo: true,
    };
    for demo in [true, false] {
        let dir = temp_dir("restart_bus")?;
        paid_order(&dir.0, "billcraft")?;
        let watch = || Command::WatchBus {
            root: Some(dir.0.display().to_string()),
            dry_run: false,
        };
        let mut e = SmbEngine::new_with_demo();
        e.ws.demo = demo;
        assert_eq!(dispatch(&mut e, on_paid_order(Role::Ceo)?)["ok"], true);
        let started = |res: &Value| res["data"]["workflow_runs"].as_array().map(Vec::len);

        assert_eq!(dispatch(&mut e, restart())["ok"], true);
        assert_eq!(dispatch(&mut e, Command::Undo)["data"]["undone"], true);
        assert_eq!(started(&dispatch(&mut e, watch())), Some(1));
        assert_eq!(dispatch(&mut e, Command::Redo)["data"]["redone"], true);
        assert_eq!(started(&dispatch(&mut e, watch())), Some(0), "demo {demo}");
        if !demo {
            assert_eq!(e.ws.workflow_runs.len(), 1, "the run is still on record");
        }
        assert_eq!(dispatch(&mut e, restart())["ok"], true);
        assert_eq!(started(&dispatch(&mut e, watch())), Some(0), "demo {demo}");
        assert_eq!(dispatch(&mut e, Command::ResetDemoSeed)["ok"], true);
        assert_eq!(e.ws.shop_imports.len(), 1, "demo {demo}");
    }
    Ok(())
}

/// Old finished runs are dropped from the list. Undo must not bring one back
/// as it was while it still waited for its approval.
#[test]
fn undo_does_not_reopen_a_run_that_was_dropped() -> Result<(), SmbError> {
    let mut e = SmbEngine::new_with_demo();
    let id = saved_workflow(&mut e, Role::Ceo)?;
    let run = Command::RunWorkflow { id, dry_run: false };
    assert_eq!(dispatch(&mut e, run)["ok"], true);
    assert!(e.ws.workflow_runs[0].status.is_open());
    assert_eq!(dispatch(&mut e, stock(1))["ok"], true);
    e.ws.workflow_runs.clear();
    assert_eq!(dispatch(&mut e, Command::Undo)["data"]["undone"], true);
    assert!(e.ws.workflow_runs.is_empty());
    Ok(())
}

/// Workflows read for their own role, not for the one who looks at the run.
#[test]
fn a_run_holds_only_what_its_role_may_see() -> Result<(), SmbError> {
    let mut e = SmbEngine::new_with_demo();
    for (run_as, total) in [(Role::Ceo, true), (Role::Finance, true), (Role::Ops, false)] {
        let mut workflow = workflow(run_as)?;
        workflow.steps.insert(
            0,
            crate::workflows::Step::Query {
                source: crate::workflows::Source::ContractBudget { at_least_pct: 0 },
                into: "budgets".into(),
            },
        );
        let saved = as_role(&mut e, Role::Ceo, Command::SaveWorkflow { workflow });
        let id = saved["data"]["workflow"]["id"].as_str().unwrap_or_default();
        let run = Command::RunWorkflow {
            id: id.into(),
            dry_run: false,
        };
        let res = as_role(&mut e, run_as, run);
        let item = &res["data"]["run"]["context"]["budgets"]["items"][0];
        assert!(item["used_pct"].is_number(), "{res}");
        assert_eq!(item.get("value_cents").is_some(), total, "{run_as:?}");
        let team = run_as.has(crate::auth::Permission::ViewTeam);
        assert_eq!(item.get("cost_cents").is_some(), team, "{run_as:?}");
        assert_eq!(item.get("profit_cents").is_some(), team, "{run_as:?}");
    }
    Ok(())
}

#[test]
fn a_run_gets_an_events_content_only_if_its_role_may_see_the_craft() -> Result<(), SmbError> {
    for (run_as, sees) in [(Role::Finance, true), (Role::Stockroom, false)] {
        let dir = temp_dir("event_payload")?;
        paid_order(&dir.0, "billcraft")?;
        let mut e = SmbEngine::new_with_demo();
        assert_eq!(dispatch(&mut e, on_paid_order(run_as)?)["ok"], true);
        let watch = Command::WatchBus {
            root: Some(dir.0.display().to_string()),
            dry_run: false,
        };
        assert_eq!(dispatch(&mut e, watch)["ok"], true);
        assert_eq!(e.ws.workflow_runs.len(), 1, "it starts either way");
        let run = serde_json::to_string(&e.ws.workflow_runs[0]).unwrap_or_default();
        assert_eq!(run.contains("Secret Ltd"), sees, "{run_as:?}");
    }
    Ok(())
}

#[test]
fn rejecting_a_run_does_not_show_it() -> Result<(), SmbError> {
    let mut e = SmbEngine::new_with_demo();
    let id = saved_workflow(&mut e, Role::Ceo)?;
    let run = Command::RunWorkflow { id, dry_run: false };
    let res = as_role(&mut e, Role::Ceo, run);
    let id = res["data"]["run"]["id"].as_str().unwrap_or_default();
    let reject = Command::RejectRun { id: id.into() };
    let res = as_role(&mut e, Role::Stockroom, reject);
    assert_eq!(res["data"]["run"]["status"], "rejected", "{res}");
    assert!(res["data"]["run"].get("context").is_none(), "{res}");
    Ok(())
}

/// The number of an invoice BillCraft makes from time holds the client's name.
#[test]
fn time_entries_do_not_name_clients_to_roles_that_may_not_see_them() -> Result<(), SmbError> {
    let mut e = SmbEngine::new_with_demo();
    for t in &mut e.ws.time_entries {
        t.invoice_id = "INV-TS-Secret Ltd-20261226".into();
    }
    let id = e.ws.time_entries[0].id.clone();
    let list = || Command::ListTimeEntries {
        member_id: None,
        from: None,
        to: None,
        unbilled_only: false,
    };
    let export = || Command::ExportCsv {
        entity: "time".into(),
    };
    for (role, sees) in [
        (Role::Finance, true),
        (Role::Stockroom, false),
        (Role::Hr, false),
    ] {
        for cmd in [list(), export()] {
            let res = as_role(&mut e, role, cmd);
            assert_eq!(res["ok"], true, "{res}");
            assert_eq!(res.to_string().contains("Secret Ltd"), sees, "{role:?}");
        }
        let entries = as_role(&mut e, role, list())["data"]["entries"].clone();
        let named = |field: &str| {
            let mut all = entries.as_array().into_iter().flatten();
            all.any(|t| t[field].as_str().is_some_and(|s| !s.is_empty()))
        };
        assert_eq!(named("client"), sees, "{role:?}");
        assert_eq!(named("contract"), sees, "{role:?}");
        assert!(named("invoice_id"), "billed time still shows as billed");
        let view = crate::role_view::for_role(&e, role);
        let text = serde_json::to_string(&view.time_entries).unwrap_or_default();
        assert_eq!(text.contains("Secret Ltd"), sees, "{role:?}");
    }
    let delete = Command::DeleteTimeEntry { id };
    let res = as_role(&mut e, Role::Stockroom, delete);
    assert_eq!(res["ok"], false);
    assert!(!res.to_string().contains("Secret Ltd"), "{res}");
    Ok(())
}

/// The question a run waits with is filled from its data.
#[test]
fn what_a_run_asks_shows_only_to_roles_that_may_see_the_run() -> Result<(), SmbError> {
    let mut e = SmbEngine::new_with_demo();
    let mut workflow = workflow(Role::Ceo)?;
    workflow.steps = vec![crate::workflows::Step::Approval {
        message: "Pay {{company}}?".into(),
    }];
    let saved = as_role(&mut e, Role::Ceo, Command::SaveWorkflow { workflow });
    let id = saved["data"]["workflow"]["id"].as_str().unwrap_or_default();
    let run = Command::RunWorkflow {
        id: id.into(),
        dry_run: false,
    };
    assert_eq!(as_role(&mut e, Role::Ceo, run)["ok"], true);
    for (role, sees) in [(Role::Ceo, true), (Role::Stockroom, false)] {
        for cmd in [
            Command::ListRuns { workflow_id: None },
            Command::ListWorkflows,
        ] {
            let res = as_role(&mut e, role, cmd);
            assert!(res.to_string().contains("awaiting_approval"), "{res}");
            assert_eq!(res.to_string().contains("Pay "), sees, "{role:?}");
        }
    }
    Ok(())
}
