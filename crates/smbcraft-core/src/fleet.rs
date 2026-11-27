//! Read-only omnibus fleet introspection and cross-DB search shared by
//! `smbcraft-mcp` (CLI & MCP tools) and `smbcraft-core`.
//!
//! Queries sibling craft SQLite databases in read-only mode without pulling any
//! GUI or subapp crate dependencies into `smbcraft-core`.

use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Serialize)]
pub struct OmnibusCraftMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub domain: &'static str,
    pub db_filename: &'static str,
    pub summary: &'static str,
}

/// Complete roster of all 15 back-office crafts embedded in SMBCraft Omnibus.
pub const OMNIBUS_CRAFTS: &[OmnibusCraftMeta] = &[
    OmnibusCraftMeta {
        id: "helmcraft",
        name: "HelmCraft",
        domain: "Executive",
        db_filename: "helmcraft.db",
        summary: "CEO executive cockpit, treasury runway, risk radar, snapshots",
    },
    OmnibusCraftMeta {
        id: "billcraft",
        name: "BillCraft",
        domain: "Finance & Billing",
        db_filename: "billcraft.db",
        summary: "Invoicing, ebInterface/XRechnung XML, Peppol, SEPA direct debit",
    },
    OmnibusCraftMeta {
        id: "buchcraft",
        name: "BuchCraft",
        domain: "Finance & Billing",
        db_filename: "buchcraft.db",
        summary: "Double-entry Austrian EKR bookkeeping, bank inbox, U30 VAT",
    },
    OmnibusCraftMeta {
        id: "spendcraft",
        name: "SpendCraft",
        domain: "Finance & Billing",
        db_filename: "spendcraft.db",
        summary: "Expense claims, Fahrtenbuch, section 26 EStG per diem, SEPA pain.001",
    },
    OmnibusCraftMeta {
        id: "moneycraft",
        name: "MoneyCraft",
        domain: "Finance & Billing",
        db_filename: "moneycraft.db",
        summary: "Treasury wealth simulator, inflation erosion, FIFO portfolio ledger",
    },
    OmnibusCraftMeta {
        id: "gaincraft",
        name: "GainCraft",
        domain: "Sales & Operations",
        db_filename: "gaincraft.db",
        summary: "CRM, customer health scoring, ARR at-risk, renewal deadlines",
    },
    OmnibusCraftMeta {
        id: "contractcraft",
        name: "ContractCraft",
        domain: "Sales & Operations",
        db_filename: "contractcraft.db",
        summary: "Contract pipeline, risk clauses, legal sealing, termination deadlines",
    },
    OmnibusCraftMeta {
        id: "assetcraft",
        name: "AssetCraft",
        domain: "Sales & Operations",
        db_filename: "assetcraft.db",
        summary: "Hardware/software inventory, AfA depreciation, licenses, QR labels",
    },
    OmnibusCraftMeta {
        id: "stockcraft",
        name: "StockCraft",
        domain: "Sales & Operations",
        db_filename: "stockcraft.db",
        summary: "Inventory SKUs, moving-average valuation, low-stock alerts, Inventur",
    },
    OmnibusCraftMeta {
        id: "taskcraft",
        name: "TaskCraft",
        domain: "Sales & Operations",
        db_filename: "taskcraft.db",
        summary: "Kanban board, milestones, Git sync, issue audit log",
    },
    OmnibusCraftMeta {
        id: "deskcraft",
        name: "DeskCraft",
        domain: "Sales & Operations",
        db_filename: "deskcraft.db",
        summary: "Support helpdesk, SLA tracking, macros, mail ingest",
    },
    OmnibusCraftMeta {
        id: "teamcraft",
        name: "TeamCraft",
        domain: "People & Knowledge",
        db_filename: "teamcraft.db",
        summary: "Time clock, leave requests, AZG/KV compliance, employee cards",
    },
    OmnibusCraftMeta {
        id: "hirecraft",
        name: "HireCraft",
        domain: "People & Knowledge",
        db_filename: "hirecraft.db",
        summary: "Job requisitions, candidate scorecards, hire cascade",
    },
    OmnibusCraftMeta {
        id: "wikicraft",
        name: "WikiCraft",
        domain: "People & Knowledge",
        db_filename: "wikicraft.db",
        summary: "Company handbook, SOPs, ADR matrix, FTS5 search, wiki graph",
    },
    OmnibusCraftMeta {
        id: "formcraft",
        name: "FormCraft",
        domain: "People & Knowledge",
        db_filename: "formcraft.db",
        summary: "NPS surveys, intake forms, response analytics",
    },
];

#[derive(Debug, Clone, Serialize)]
pub struct FleetCraftStatus {
    pub id: &'static str,
    pub name: &'static str,
    pub domain: &'static str,
    pub summary: &'static str,
    pub db_path: String,
    pub online: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct FleetKpis {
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

#[derive(Debug, Clone, Serialize)]
pub struct FleetStatus {
    pub crafts_total: usize,
    pub crafts_online: usize,
    pub kpi_sources_online: usize,
    pub kpis: FleetKpis,
    pub crafts: Vec<FleetCraftStatus>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FleetSearchHit {
    pub craft: &'static str,
    pub title: String,
    pub detail: String,
}

fn resolve_craft_db(db_dir: Option<&Path>, craft_id: &str, filename: &str) -> PathBuf {
    if let Some(dir) = db_dir {
        let direct = dir.join(filename);
        if direct.is_file() {
            return direct;
        }
        return direct;
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join(craft_id).join(filename);
    }
    PathBuf::from(filename)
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

/// Collect live omnibus status and KPIs across all 15 embedded craft databases.
/// When `db_dir` is `Some(dir)`, sibling DBs are resolved directly inside `dir`;
/// otherwise standard per-user `%LOCALAPPDATA%\<craft>\<craft>.db` paths are checked.
pub fn collect_status(db_dir: Option<&Path>) -> FleetStatus {
    let mut crafts = Vec::with_capacity(OMNIBUS_CRAFTS.len());
    let mut crafts_online = 0usize;
    for meta in OMNIBUS_CRAFTS {
        let path = resolve_craft_db(db_dir, meta.id, meta.db_filename);
        let online = path.is_file();
        if online {
            crafts_online += 1;
        }
        crafts.push(FleetCraftStatus {
            id: meta.id,
            name: meta.name,
            domain: meta.domain,
            summary: meta.summary,
            db_path: path.display().to_string(),
            online,
        });
    }

    let mut k = FleetKpis::default();
    let mut kpi_sources = 0usize;

    if let Some(c) = open_ro(&resolve_craft_db(db_dir, "billcraft", "billcraft.db")) {
        kpi_sources += 1;
        k.bill_open_invoices =
            query_usize(&c, "SELECT COUNT(*) FROM invoices WHERE status = 'issued'");
        k.bill_overdue_invoices = query_usize(
            &c,
            "SELECT COUNT(*) FROM invoices WHERE status = 'overdue' OR (status = 'issued' AND due_date < date('now'))",
        );
        k.bill_receivables_cents = query_i64(
            &c,
            "SELECT COALESCE(SUM(gross_cents), 0) FROM invoices WHERE status IN ('issued', 'overdue')",
        );
        k.bill_overdue_cents = query_i64(
            &c,
            "SELECT COALESCE(SUM(gross_cents), 0) FROM invoices WHERE status = 'overdue' OR (status = 'issued' AND due_date < date('now'))",
        );
    }

    if let Some(c) = open_ro(&resolve_craft_db(db_dir, "spendcraft", "spendcraft.db")) {
        kpi_sources += 1;
        k.spend_pending_claims = query_usize(
            &c,
            "SELECT COUNT(*) FROM expense_claims WHERE status = 'submitted'",
        );
        k.spend_total_cents = query_i64(
            &c,
            "SELECT COALESCE(SUM(amount_cents), 0) FROM expense_claims",
        );
    }

    if let Some(c) = open_ro(&resolve_craft_db(db_dir, "gaincraft", "gaincraft.db")) {
        kpi_sources += 1;
        k.gain_active_accounts = query_usize(&c, "SELECT COUNT(*) FROM accounts WHERE active = 1");
        k.gain_arr_cents = query_i64(
            &c,
            "SELECT COALESCE(SUM(arr_cents), 0) FROM accounts WHERE active = 1",
        );
        k.gain_at_risk = query_usize(
            &c,
            "SELECT COUNT(*) FROM accounts a
             JOIN snapshots s ON s.account_id = a.id
             WHERE a.active = 1
               AND s.date = (SELECT MAX(s2.date) FROM snapshots s2 WHERE s2.account_id = a.id)
               AND (s.band = 'red' OR s.score < 40)",
        );
    }

    if let Some(c) = open_ro(&resolve_craft_db(db_dir, "taskcraft", "taskcraft.db")) {
        kpi_sources += 1;
        k.task_open_issues = query_usize(
            &c,
            "SELECT COUNT(*) FROM issues WHERE status IN ('todo', 'in_progress', 'in_review')",
        );
    }

    if let Some(c) = open_ro(&resolve_craft_db(db_dir, "deskcraft", "deskcraft.db")) {
        kpi_sources += 1;
        k.desk_open_tickets = query_usize(
            &c,
            "SELECT COUNT(*) FROM tickets WHERE status IN ('open', 'pending', 'in_progress')",
        );
    }

    if let Some(c) = open_ro(&resolve_craft_db(db_dir, "stockcraft", "stockcraft.db")) {
        kpi_sources += 1;
        k.stock_low_items = query_usize(
            &c,
            "SELECT COUNT(*) FROM items WHERE qty_on_hand <= min_stock",
        );
    }

    if let Some(c) = open_ro(&resolve_craft_db(db_dir, "assetcraft", "assetcraft.db")) {
        kpi_sources += 1;
        k.asset_total = query_usize(&c, "SELECT COUNT(*) FROM assets");
    }

    if let Some(c) = open_ro(&resolve_craft_db(db_dir, "teamcraft", "teamcraft.db")) {
        kpi_sources += 1;
        k.team_employees = query_usize(&c, "SELECT COUNT(*) FROM employees WHERE active = 1");
        k.team_pending_leave =
            query_usize(&c, "SELECT COUNT(*) FROM leaves WHERE status = 'requested'");
        k.team_azg_violations = query_usize(
            &c,
            "SELECT COUNT(*) FROM violations WHERE cleared_at IS NULL",
        );
    }

    if let Some(c) = open_ro(&resolve_craft_db(db_dir, "hirecraft", "hirecraft.db")) {
        kpi_sources += 1;
        k.hire_open_reqs = query_usize(
            &c,
            "SELECT COUNT(*) FROM job_requisitions WHERE status = 'open'",
        );
    }

    FleetStatus {
        crafts_total: OMNIBUS_CRAFTS.len(),
        crafts_online,
        kpi_sources_online: kpi_sources,
        kpis: k,
        crafts,
    }
}

/// Fast read-only cross-DB search across embedded craft SQLite databases.
pub fn search_fleet(db_dir: Option<&Path>, query: &str, limit: usize) -> Vec<FleetSearchHit> {
    let q = query.trim();
    if q.len() < 2 || limit == 0 {
        return Vec::new();
    }
    let pat = format!("%{q}%");
    let mut hits = Vec::new();

    let mut run_query = |craft_id: &str, file: &str, craft: &'static str, sql: &str| {
        if hits.len() >= limit {
            return;
        }
        let Some(conn) = open_ro(&resolve_craft_db(db_dir, craft_id, file)) else {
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
            });
        }
    };

    run_query(
        "wikicraft",
        "wikicraft.db",
        "WikiCraft",
        "SELECT title, slug FROM pages WHERE title LIKE ?1 OR slug LIKE ?1 LIMIT 5",
    );
    run_query(
        "gaincraft",
        "gaincraft.db",
        "GainCraft",
        "SELECT name, key FROM accounts WHERE name LIKE ?1 OR key LIKE ?1 LIMIT 5",
    );
    run_query(
        "billcraft",
        "billcraft.db",
        "BillCraft",
        "SELECT id || ' - ' || customer_name, status FROM invoices WHERE id LIKE ?1 OR customer_name LIKE ?1 LIMIT 5",
    );
    run_query(
        "spendcraft",
        "spendcraft.db",
        "SpendCraft",
        "SELECT id || ' - ' || employee_name, category || ' (' || status || ')' FROM expense_claims WHERE id LIKE ?1 OR employee_name LIKE ?1 OR category LIKE ?1 LIMIT 5",
    );
    run_query(
        "taskcraft",
        "taskcraft.db",
        "TaskCraft",
        "SELECT title, status FROM issues WHERE title LIKE ?1 LIMIT 5",
    );
    run_query(
        "deskcraft",
        "deskcraft.db",
        "DeskCraft",
        "SELECT subject, status FROM tickets WHERE subject LIKE ?1 LIMIT 5",
    );
    run_query(
        "stockcraft",
        "stockcraft.db",
        "StockCraft",
        "SELECT name, sku FROM items WHERE name LIKE ?1 OR sku LIKE ?1 LIMIT 5",
    );
    run_query(
        "hirecraft",
        "hirecraft.db",
        "HireCraft",
        "SELECT name, stage FROM candidates WHERE name LIKE ?1 OR id LIKE ?1 LIMIT 5",
    );

    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omnibus_roster_has_all_15_crafts() {
        assert_eq!(OMNIBUS_CRAFTS.len(), 15);
    }

    #[test]
    fn collect_status_handles_empty_dir_cleanly() {
        let dir =
            std::env::temp_dir().join(format!("smbcraft_fleet_empty_{}", uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&dir);
        let st = collect_status(Some(&dir));
        assert_eq!(st.crafts_total, 15);
        assert_eq!(st.crafts_online, 0);
        assert_eq!(st.kpi_sources_online, 0);
        assert!(search_fleet(Some(&dir), "demo", 10).is_empty());
        assert!(search_fleet(Some(&dir), "a", 10).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn collect_status_and_search_read_populated_craft_dbs() {
        let dir = std::env::temp_dir().join(format!("smbcraft_fleet_pop_{}", uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&dir);

        let bill_conn = Connection::open(dir.join("billcraft.db")).ok();
        assert!(bill_conn.is_some());
        if let Some(c) = bill_conn {
            let ok = c.execute_batch(
                "CREATE TABLE invoices (id TEXT PRIMARY KEY, customer_name TEXT, status TEXT, due_date TEXT, gross_cents INTEGER);
                 INSERT INTO invoices VALUES ('INV-1', 'Northwind Alpha', 'issued', '2099-01-01', 120000);
                 INSERT INTO invoices VALUES ('INV-2', 'Northwind Overdue', 'overdue', '2020-01-01', 35000);",
            );
            assert!(ok.is_ok());
        }

        let spend_conn = Connection::open(dir.join("spendcraft.db")).ok();
        assert!(spend_conn.is_some());
        if let Some(c) = spend_conn {
            let ok = c.execute_batch(
                "CREATE TABLE expense_claims (id TEXT PRIMARY KEY, employee_name TEXT, category TEXT, status TEXT, amount_cents INTEGER);
                 INSERT INTO expense_claims VALUES ('EXP-1', 'Sandra Schipal', 'Travel', 'submitted', 14800);",
            );
            assert!(ok.is_ok());
        }

        let st = collect_status(Some(&dir));
        assert_eq!(st.crafts_online, 2);
        assert_eq!(st.kpi_sources_online, 2);
        assert_eq!(st.kpis.bill_open_invoices, 1);
        assert_eq!(st.kpis.bill_overdue_invoices, 1);
        assert_eq!(st.kpis.bill_receivables_cents, 155000);
        assert_eq!(st.kpis.bill_overdue_cents, 35000);
        assert_eq!(st.kpis.spend_pending_claims, 1);
        assert_eq!(st.kpis.spend_total_cents, 14800);

        let hits = search_fleet(Some(&dir), "Northwind", 10);
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().all(|h| h.craft == "BillCraft"));

        let spend_hits = search_fleet(Some(&dir), "Sandra", 10);
        assert_eq!(spend_hits.len(), 1);
        assert_eq!(spend_hits[0].craft, "SpendCraft");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
