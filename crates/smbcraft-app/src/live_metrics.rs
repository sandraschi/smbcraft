//! Read-only cross-DB metrics collector and unified demo seeder for the
//! embedded back-office craft fleet.
//!
//! Queries sibling SQLite DBs in read-only mode so SMBCraft's Executive
//! Dashboard and sidebar badges reflect real live activity across BillCraft,
//! SpendCraft, GainCraft, TaskCraft, DeskCraft, StockCraft, AssetCraft,
//! TeamCraft, and HireCraft without blocking UI frames.

use crate::context::Page;
use craft_biz_ui::app::SuiteApp;
use rusqlite::{Connection, OpenFlags};
use serde_json::json;
use smbcraft_core::model::format_eur;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct FleetSearchHit {
    pub craft: &'static str,
    pub title: String,
    pub detail: String,
    pub page: Page,
    pub sub: usize,
}

#[derive(Debug, Clone, Default)]
pub struct LiveFleetMetrics {
    pub sources_online: usize,
    pub bill_open_invoices: usize,
    pub bill_overdue_invoices: usize,
    pub bill_receivables_cents: i64,
    pub bill_overdue_cents: i64,
    pub spend_pending_claims: usize,
    pub spend_total_cents: i64,
    pub gain_active_accounts: usize,
    pub gain_arr_cents: i64,
    pub gain_at_risk: usize,
    pub task_open_issues: usize,
    pub desk_open_tickets: usize,
    pub stock_low_items: usize,
    pub asset_total: usize,
    pub team_employees: usize,
    pub team_pending_leave: usize,
    pub team_azg_violations: usize,
    pub hire_open_reqs: usize,
}

fn default_smb_dir() -> PathBuf {
    std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("smbcraft")
}

fn resolve_sibling(smb_db: &Path, filename: &str, default_fn: fn() -> PathBuf) -> PathBuf {
    if smb_db.parent() == Some(default_smb_dir().as_path()) {
        default_fn()
    } else {
        smb_db
            .parent()
            .map(|p| p.join(filename))
            .unwrap_or_else(default_fn)
    }
}

fn open_ro(path: &Path) -> Option<Connection> {
    if !path.is_file() {
        return None;
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(path, flags).ok()?;
    let _ = conn.busy_timeout(std::time::Duration::from_millis(250));
    Some(conn)
}

fn query_i64(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_or(0)
}

fn query_usize(conn: &Connection, sql: &str) -> usize {
    query_i64(conn, sql).max(0) as usize
}

impl LiveFleetMetrics {
    /// Collect live metrics from all existing sibling craft SQLite DBs.
    /// Returns zeroed defaults immediately when `smb_db` is `None` (headless tests).
    pub fn collect(smb_db: Option<&Path>) -> Self {
        let Some(smb_db) = smb_db else {
            return Self::default();
        };
        let mut m = Self::default();

        if let Some(c) = open_ro(&resolve_sibling(
            smb_db,
            "billcraft.db",
            billcraft_app::default_db,
        )) {
            m.sources_online += 1;
            m.bill_open_invoices =
                query_usize(&c, "SELECT COUNT(*) FROM invoices WHERE status = 'issued'");
            m.bill_overdue_invoices = query_usize(
                &c,
                "SELECT COUNT(*) FROM invoices WHERE status = 'overdue' OR (status = 'issued' AND due_date < date('now'))",
            );
            m.bill_receivables_cents = query_i64(
                &c,
                "SELECT COALESCE(SUM(gross_cents), 0) FROM invoices WHERE status IN ('issued', 'overdue')",
            );
            m.bill_overdue_cents = query_i64(
                &c,
                "SELECT COALESCE(SUM(gross_cents), 0) FROM invoices WHERE status = 'overdue' OR (status = 'issued' AND due_date < date('now'))",
            );
        }

        if let Some(c) = open_ro(&resolve_sibling(
            smb_db,
            "spendcraft.db",
            spendcraft_app::default_db,
        )) {
            m.sources_online += 1;
            m.spend_pending_claims = query_usize(
                &c,
                "SELECT COUNT(*) FROM expense_claims WHERE status = 'submitted'",
            );
            m.spend_total_cents = query_i64(
                &c,
                "SELECT COALESCE(SUM(amount_cents), 0) FROM expense_claims",
            );
        }

        if let Some(c) = open_ro(&resolve_sibling(
            smb_db,
            "gaincraft.db",
            gaincraft_app::default_db,
        )) {
            m.sources_online += 1;
            m.gain_active_accounts =
                query_usize(&c, "SELECT COUNT(*) FROM accounts WHERE active = 1");
            m.gain_arr_cents = query_i64(
                &c,
                "SELECT COALESCE(SUM(arr_cents), 0) FROM accounts WHERE active = 1",
            );
            m.gain_at_risk = query_usize(
                &c,
                "SELECT COUNT(*) FROM accounts a
                 JOIN snapshots s ON s.account_id = a.id
                 WHERE a.active = 1
                   AND s.date = (SELECT MAX(s2.date) FROM snapshots s2 WHERE s2.account_id = a.id)
                   AND (s.band = 'red' OR s.score < 40)",
            );
        }

        if let Some(c) = open_ro(&resolve_sibling(
            smb_db,
            "taskcraft.db",
            taskcraft_app::default_db,
        )) {
            m.sources_online += 1;
            m.task_open_issues = query_usize(
                &c,
                "SELECT COUNT(*) FROM issues WHERE status NOT IN ('done', 'canceled')",
            );
        }

        if let Some(c) = open_ro(&resolve_sibling(
            smb_db,
            "deskcraft.db",
            deskcraft_app::default_db,
        )) {
            m.sources_online += 1;
            m.desk_open_tickets = query_usize(
                &c,
                "SELECT COUNT(*) FROM tickets WHERE status NOT IN ('solved', 'closed')",
            );
        }

        if let Some(c) = open_ro(&resolve_sibling(
            smb_db,
            "stockcraft.db",
            stockcraft_app::default_db,
        )) {
            m.sources_online += 1;
            m.stock_low_items = query_usize(
                &c,
                "SELECT COUNT(*) FROM items WHERE qty_on_hand <= min_stock",
            );
        }

        if let Some(c) = open_ro(&resolve_sibling(
            smb_db,
            "assetcraft.db",
            assetcraft_app::default_db,
        )) {
            m.sources_online += 1;
            m.asset_total =
                query_usize(&c, "SELECT COUNT(*) FROM assets WHERE disposed_on IS NULL");
        }

        if let Some(c) = open_ro(&resolve_sibling(
            smb_db,
            "teamcraft.db",
            teamcraft_app::default_db,
        )) {
            m.sources_online += 1;
            m.team_employees = query_usize(&c, "SELECT COUNT(*) FROM employees WHERE active = 1");
            m.team_pending_leave =
                query_usize(&c, "SELECT COUNT(*) FROM leaves WHERE status = 'requested'");
            m.team_azg_violations = query_usize(
                &c,
                "SELECT COUNT(*) FROM violations WHERE cleared_at IS NULL",
            );
        }

        if let Some(c) = open_ro(&resolve_sibling(
            smb_db,
            "hirecraft.db",
            hirecraft_app::default_db,
        )) {
            m.sources_online += 1;
            m.hire_open_reqs = query_usize(
                &c,
                "SELECT COUNT(*) FROM job_requisitions WHERE status = 'open'",
            );
        }

        m
    }

    /// Structured live summary appended to the AI Assistant's grounding context
    /// when sibling craft databases are online.
    pub fn summary_for_ai(&self) -> Option<String> {
        if self.sources_online == 0 {
            return None;
        }
        Some(format!(
            "Live embedded craft databases ({} online):\n\
             - BillCraft: {} open invoices, {} overdue, receivables {}, overdue {}\n\
             - GainCraft: {} active accounts, ARR {}, {} at-risk\n\
             - SpendCraft: {} pending expense claims, total logged {}\n\
             - TaskCraft: {} open issues\n\
             - DeskCraft: {} open support tickets\n\
             - StockCraft: {} low-stock SKU alerts\n\
             - AssetCraft: {} tracked assets\n\
             - TeamCraft: {} active employees, {} pending leave requests, {} open AZG findings\n\
             - HireCraft: {} open job requisitions",
            self.sources_online,
            self.bill_open_invoices,
            self.bill_overdue_invoices,
            format_eur(self.bill_receivables_cents),
            format_eur(self.bill_overdue_cents),
            self.gain_active_accounts,
            format_eur(self.gain_arr_cents),
            self.gain_at_risk,
            self.spend_pending_claims,
            format_eur(self.spend_total_cents),
            self.task_open_issues,
            self.desk_open_tickets,
            self.stock_low_items,
            self.asset_total,
            self.team_employees,
            self.team_pending_leave,
            self.team_azg_violations,
            self.hire_open_reqs,
        ))
    }
}

/// Fast read-only cross-DB search across embedded crafts for the Ctrl+K palette.
pub fn search_live_fleet(smb_db: Option<&Path>, query: &str, limit: usize) -> Vec<FleetSearchHit> {
    let q = query.trim();
    let Some(smb_db) = smb_db else {
        return Vec::new();
    };
    if q.len() < 2 || limit == 0 {
        return Vec::new();
    }
    let pat = format!("%{q}%");
    let mut hits = Vec::new();

    let mut run_query = |file: &str,
                         default_fn: fn() -> PathBuf,
                         craft: &'static str,
                         page: Page,
                         sub: usize,
                         sql: &str| {
        if hits.len() >= limit {
            return;
        }
        let Some(conn) = open_ro(&resolve_sibling(smb_db, file, default_fn)) else {
            return;
        };
        let Ok(mut stmt) = conn.prepare(sql) else {
            return;
        };
        let Ok(rows) = stmt.query_map([&pat], |r| {
            Ok((
                r.get::<_, String>(0).unwrap_or_default(),
                r.get::<_, String>(1).unwrap_or_default(),
            ))
        }) else {
            return;
        };
        for row in rows.flatten() {
            if hits.len() >= limit {
                break;
            }
            hits.push(FleetSearchHit {
                craft,
                title: row.0,
                detail: row.1,
                page,
                sub,
            });
        }
    };

    run_query(
        "wikicraft.db",
        wikicraft_app::default_db,
        "WikiCraft",
        Page::Wiki,
        0,
        "SELECT title, id FROM pages WHERE title LIKE ?1 OR id LIKE ?1 OR content LIKE ?1 LIMIT 4",
    );
    run_query(
        "gaincraft.db",
        gaincraft_app::default_db,
        "GainCraft",
        Page::Clients,
        0,
        "SELECT name, key FROM accounts WHERE name LIKE ?1 OR key LIKE ?1 LIMIT 4",
    );
    run_query(
        "billcraft.db",
        billcraft_app::default_db,
        "BillCraft",
        Page::Invoices,
        0,
        "SELECT number || ' - ' || customer_name, status FROM invoices WHERE number LIKE ?1 OR customer_name LIKE ?1 LIMIT 4",
    );
    run_query(
        "taskcraft.db",
        taskcraft_app::default_db,
        "TaskCraft",
        Page::Tasks,
        0,
        "SELECT title, status FROM issues WHERE title LIKE ?1 LIMIT 4",
    );
    run_query(
        "deskcraft.db",
        deskcraft_app::default_db,
        "DeskCraft",
        Page::Helpdesk,
        0,
        "SELECT subject, status FROM tickets WHERE subject LIKE ?1 LIMIT 4",
    );
    run_query(
        "stockcraft.db",
        stockcraft_app::default_db,
        "StockCraft",
        Page::Catalog,
        0,
        "SELECT name, sku FROM items WHERE name LIKE ?1 OR sku LIKE ?1 LIMIT 4",
    );

    hits
}

/// Seed demo datasets across the embedded `SuiteApp` craft databases in one pass.
/// Returns `(seeded_count, errors)`.
pub fn seed_all_suite_apps(smb_db: Option<&Path>) -> (usize, Vec<String>) {
    let Some(smb_db) = smb_db else {
        return (0, Vec::new());
    };
    let mut ok = 0usize;
    let mut errs = Vec::new();

    macro_rules! seed_suite {
        ($name:expr, $file:expr, $default_fn:path, $open_fn:path, $tool:expr) => {{
            let path = resolve_sibling(smb_db, $file, $default_fn);
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            match $open_fn(&path) {
                Ok(mut app) => match app.call($tool, &json!({})) {
                    Ok(_) => ok += 1,
                    Err(e) => errs.push(format!("{}: {e}", $name)),
                },
                Err(e) => errs.push(format!("{} open: {e}", $name)),
            }
        }};
    }

    seed_suite!(
        "GainCraft",
        "gaincraft.db",
        gaincraft_app::default_db,
        gaincraft_app::open,
        "gain_demo_seed"
    );
    seed_suite!(
        "ContractCraft",
        "contractcraft.db",
        contractcraft_app::default_db,
        contractcraft_app::open,
        "contract_demo_seed"
    );
    seed_suite!(
        "DeskCraft",
        "deskcraft.db",
        deskcraft_app::default_db,
        deskcraft_app::open,
        "desk_demo_seed"
    );
    seed_suite!(
        "StockCraft",
        "stockcraft.db",
        stockcraft_app::default_db,
        stockcraft_app::open,
        "stock_seed"
    );
    seed_suite!(
        "TeamCraft",
        "teamcraft.db",
        teamcraft_app::default_db,
        teamcraft_app::open,
        "team_demo_seed"
    );

    // Also seed custom-engine crafts (BillCraft + SpendCraft) so invoicing and
    // expenses look rich out of the box when seeding a demo company.
    let bill_path = resolve_sibling(smb_db, "billcraft.db", billcraft_app::default_db);
    match billcraft_app::seed_demo_at(&bill_path) {
        Ok(_) => ok += 1,
        Err(e) => errs.push(format!("BillCraft: {e}")),
    }

    let spend_path = resolve_sibling(smb_db, "spendcraft.db", spendcraft_app::default_db);
    match spendcraft_app::seed_demo_at(&spend_path) {
        Ok(_) => ok += 1,
        Err(e) => errs.push(format!("SpendCraft: {e}")),
    }

    let hire_path = resolve_sibling(smb_db, "hirecraft.db", hirecraft_app::default_db);
    match hirecraft_app::seed_demo_at(&hire_path) {
        Ok(_) => ok += 1,
        Err(e) => errs.push(format!("HireCraft: {e}")),
    }

    (ok, errs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_all_suite_apps_populates_live_fleet_metrics() {
        let dir = std::env::temp_dir().join(format!("smbcraft_live_test_{}", uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&dir);
        let smb_db = dir.join("smbcraft.db");

        let (seeded, errs) = seed_all_suite_apps(Some(&smb_db));
        assert!(errs.is_empty(), "seed errors: {errs:?}");
        assert_eq!(seeded, 8);

        let metrics = LiveFleetMetrics::collect(Some(&smb_db));
        assert!(
            metrics.sources_online >= 7,
            "sources_online={}",
            metrics.sources_online
        );
        assert!(metrics.gain_active_accounts > 0);
        assert!(metrics.team_employees > 0);
        assert!(metrics.spend_pending_claims > 0);
        assert!(metrics.hire_open_reqs > 0);
        assert!(metrics.bill_receivables_cents > 0 || metrics.bill_open_invoices > 0);

        let ai_ctx = metrics.summary_for_ai().unwrap_or_default();
        assert!(ai_ctx.contains("GainCraft:"));
        assert!(ai_ctx.contains("TeamCraft:"));

        // Every database the search reads must answer: a query naming a
        // column that does not exist returns nothing instead of an error.
        let wiki = dir.join("wikicraft.db");
        drop(wikicraft_app::WikiCraftApp::open(wiki));
        let found = |craft: &str| {
            ["a", "e", "i", "o", "u"].iter().any(|vowel| {
                ["n", "r", "s", "t", "l"].iter().any(|c| {
                    search_live_fleet(Some(&smb_db), &format!("{vowel}{c}"), 100)
                        .iter()
                        .any(|h| h.craft == craft)
                })
            })
        };
        for craft in [
            "WikiCraft",
            "GainCraft",
            "BillCraft",
            "DeskCraft",
            "StockCraft",
        ] {
            assert!(found(craft), "no search hit in {craft}");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
