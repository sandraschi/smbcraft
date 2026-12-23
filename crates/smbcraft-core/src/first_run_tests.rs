//! First run: a new database is an empty company, the demo is loaded only on
//! request, and demo records stay marked as such until the user starts their
//! own company.

use crate::error::SmbError;
use crate::{db, dispatch, Command, SmbEngine};
use std::path::PathBuf;

fn temp_db(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "smbcraft_first_run_{tag}_{}.db",
        uuid::Uuid::new_v4().simple()
    ))
}

fn on_disk(path: &std::path::Path) -> Result<crate::model::SmbWorkspace, SmbError> {
    db::load_from_db(path)?.ok_or_else(|| SmbError::NotFound("no workspace saved".into()))
}

#[test]
fn a_new_database_holds_no_money_and_no_demo_records() -> Result<(), SmbError> {
    let path = temp_db("empty");
    let engine = SmbEngine::open(&path)?;
    for ws in [&engine.ws, &on_disk(&path)?] {
        assert!(ws.accounts.is_empty() && ws.assets.is_empty());
        assert!(ws.clients.is_empty() && ws.invoices.is_empty() && ws.expenses.is_empty());
        assert!(ws.members.is_empty());
        assert!(ws.title.is_empty());
        assert!(!ws.demo);
    }
    // Opening it again does not turn it into the demo either.
    assert!(SmbEngine::open(&path)?.ws.accounts.is_empty());
    let _ = std::fs::remove_file(&path);
    Ok(())
}

#[test]
fn the_demo_stays_marked_after_saving_and_loading() -> Result<(), SmbError> {
    let path = temp_db("demo_mark");
    let mut engine = SmbEngine::open(&path)?;
    assert_eq!(dispatch(&mut engine, Command::ResetDemoSeed)["ok"], true);
    engine.save_db(&path)?;
    let loaded = on_disk(&path)?;
    assert!(loaded.demo);
    assert!(!loaded.accounts.is_empty());
    let _ = std::fs::remove_file(&path);
    Ok(())
}

#[test]
fn starting_a_company_over_the_demo_leaves_nothing_of_the_demo() -> Result<(), SmbError> {
    let mut engine = SmbEngine::new_with_demo();
    let demo = engine.ws.clone();
    let res = dispatch(
        &mut engine,
        Command::BootstrapCompany {
            company_name: "Probe Werkstatt".into(),
            country: "AT".into(),
            mode: "solo".into(),
            form_id: String::new(),
            currency: None,
            reset_demo: true,
        },
    );
    assert_eq!(res["ok"], true, "{res}");
    let ws = &engine.ws;
    assert!(!ws.demo);
    assert!(ws.title.contains("Probe Werkstatt"));
    assert!(ws.clients.is_empty() && ws.invoices.is_empty() && ws.members.is_empty());
    assert!(ws.time_entries.is_empty());
    // No bank balance or asset of the demo company is carried over.
    assert!(ws
        .accounts
        .iter()
        .all(|a| demo.accounts.iter().all(|d| d.id != a.id)));
    assert!(ws.assets.is_empty());
    Ok(())
}

#[test]
fn a_demo_database_from_before_the_mark_is_recognised_on_every_load() -> Result<(), SmbError> {
    let path = temp_db("old_demo");
    db::save_to_db(&SmbEngine::new_with_demo().ws, &path)?;
    {
        let conn = rusqlite::Connection::open(&path)?;
        conn.execute("ALTER TABLE workspace_meta DROP COLUMN demo", [])?;
    }
    assert!(on_disk(&path)?.demo);
    assert!(on_disk(&path)?.demo);
    let _ = std::fs::remove_file(&path);
    Ok(())
}

#[test]
fn a_named_company_from_before_the_mark_is_not_taken_for_the_demo() -> Result<(), SmbError> {
    let path = temp_db("old_own");
    let mut ws = SmbEngine::new_with_demo().ws;
    ws.title = "Probe Werkstatt (e.U.)".into();
    ws.demo = false;
    db::save_to_db(&ws, &path)?;
    {
        let conn = rusqlite::Connection::open(&path)?;
        conn.execute("ALTER TABLE workspace_meta DROP COLUMN demo", [])?;
    }
    assert!(!on_disk(&path)?.demo);
    let _ = std::fs::remove_file(&path);
    Ok(())
}
