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

/// A craft's database, read-only; `None` when it is not there.
pub(crate) fn open_craft_ro(
    db_dir: Option<&Path>,
    craft_id: &str,
    filename: &str,
) -> Option<Connection> {
    open_ro(&resolve_craft_db(db_dir, craft_id, filename))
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

/// Where the embedded crafts keep their databases, resolved as the app does:
/// next to SMBCraft's own database, except when SMBCraft uses its default
/// folder (`%LOCALAPPDATA%\smbcraft`); then each craft uses its own default
/// folder (`None`, see [`craft_db_path`]).
pub fn craft_db_dir_for(smb_db: &Path) -> Option<PathBuf> {
    let parent = smb_db.parent()?;
    let default_dir = std::env::var("LOCALAPPDATA")
        .ok()
        .map(|l| PathBuf::from(l).join("smbcraft"));
    if default_dir.as_deref() == Some(parent) {
        None
    } else {
        Some(parent.to_path_buf())
    }
}

/// A craft's database file: inside `db_dir`, else its per-user default.
pub fn craft_db_path(db_dir: Option<&Path>, craft_id: &str, filename: &str) -> PathBuf {
    resolve_craft_db(db_dir, craft_id, filename)
}

/// One BillCraft invoice, read-only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BillInvoiceRow {
    pub id: String,
    pub customer_id: String,
    pub customer_name: String,
    pub customer_email: String,
    /// draft, issued, paid, overdue or canceled
    pub status: String,
    /// YYYY-MM-DD
    pub due_date: String,
    pub gross_cents: i64,
    pub notes: String,
}

const BILL_COLUMNS: &str = "id, customer_id, customer_name, customer_email, status, due_date, gross_cents, COALESCE(notes, '')";

fn bill_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<BillInvoiceRow> {
    Ok(BillInvoiceRow {
        id: r.get(0)?,
        customer_id: r.get(1)?,
        customer_name: r.get(2)?,
        customer_email: r.get(3)?,
        status: r.get(4)?,
        due_date: r.get(5)?,
        gross_cents: r.get(6)?,
        notes: r.get(7)?,
    })
}

/// BillCraft invoices with one of `statuses`, oldest due first. `None` when
/// BillCraft has no database yet or it cannot be read.
pub fn bill_invoices(db_dir: Option<&Path>, statuses: &[&str]) -> Option<Vec<BillInvoiceRow>> {
    let conn = open_ro(&resolve_craft_db(db_dir, "billcraft", "billcraft.db"))?;
    let marks = vec!["?"; statuses.len()].join(", ");
    let sql = format!(
        "SELECT {BILL_COLUMNS} FROM invoices WHERE status IN ({marks}) ORDER BY due_date, id"
    );
    let mut stmt = conn.prepare(&sql).ok()?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(statuses.iter()), bill_row)
        .ok()?;
    Some(rows.filter_map(Result::ok).collect())
}

/// One BillCraft invoice by id.
pub fn bill_invoice(db_dir: Option<&Path>, id: &str) -> Option<BillInvoiceRow> {
    let conn = open_ro(&resolve_craft_db(db_dir, "billcraft", "billcraft.db"))?;
    conn.query_row(
        &format!("SELECT {BILL_COLUMNS} FROM invoices WHERE id = ?1"),
        [id],
        bill_row,
    )
    .ok()
}

/// One StockCraft item, read-only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StockRow {
    pub sku: String,
    pub name: String,
    pub qty_on_hand: i64,
    pub min_stock: i64,
    pub unit_cost_cents: i64,
}

/// StockCraft items at or below `at_most` units, or at or below their own
/// minimum stock, lowest first.
pub fn stock_low(db_dir: Option<&Path>, at_most: i64) -> Option<Vec<StockRow>> {
    let conn = open_ro(&resolve_craft_db(db_dir, "stockcraft", "stockcraft.db"))?;
    let mut stmt = conn
        .prepare(
            "SELECT sku, name, qty_on_hand, min_stock, unit_cost_cents FROM items
             WHERE qty_on_hand <= ?1 OR qty_on_hand <= min_stock ORDER BY qty_on_hand, sku",
        )
        .ok()?;
    let rows = stmt
        .query_map([at_most], |r| {
            Ok(StockRow {
                sku: r.get(0)?,
                name: r.get(1)?,
                qty_on_hand: r.get(2)?,
                min_stock: r.get(3)?,
                unit_cost_cents: r.get(4)?,
            })
        })
        .ok()?;
    Some(rows.filter_map(Result::ok).collect())
}

/// Every StockCraft item, by SKU.
pub fn stock_items(db_dir: Option<&Path>) -> Option<Vec<StockRow>> {
    let conn = open_ro(&resolve_craft_db(db_dir, "stockcraft", "stockcraft.db"))?;
    let mut stmt = conn
        .prepare(
            "SELECT sku, name, qty_on_hand, min_stock, unit_cost_cents FROM items ORDER BY sku",
        )
        .ok()?;
    let rows = stmt
        .query_map([], |r| {
            Ok(StockRow {
                sku: r.get(0)?,
                name: r.get(1)?,
                qty_on_hand: r.get(2)?,
                min_stock: r.get(3)?,
                unit_cost_cents: r.get(4)?,
            })
        })
        .ok()?;
    Some(rows.filter_map(Result::ok).collect())
}

/// One open TaskCraft issue, read-only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IssueRow {
    /// e.g. OPS-12
    pub key: String,
    pub title: String,
    pub project_key: String,
    pub project_name: String,
    pub status: String,
    pub priority: String,
    pub due_date: String,
}

/// TaskCraft issues not done or canceled, by project and number.
pub fn open_issues(db_dir: Option<&Path>) -> Option<Vec<IssueRow>> {
    issues_where(db_dir, "i.status NOT IN ('done', 'canceled')")
}

/// TaskCraft issues that are not canceled, done ones included.
pub fn live_issues(db_dir: Option<&Path>) -> Option<Vec<IssueRow>> {
    issues_where(db_dir, "i.status <> 'canceled'")
}

fn issues_where(db_dir: Option<&Path>, filter: &str) -> Option<Vec<IssueRow>> {
    let conn = open_ro(&resolve_craft_db(db_dir, "taskcraft", "taskcraft.db"))?;
    let mut stmt = conn
        .prepare(&format!(
            "SELECT p.key || '-' || i.number, i.title, p.key, p.name, i.status, i.priority,
                    COALESCE(i.due_date, '')
             FROM issues i JOIN projects p ON p.id = i.project_id
             WHERE {filter} ORDER BY p.key, i.number"
        ))
        .ok()?;
    let rows = stmt
        .query_map([], |r| {
            Ok(IssueRow {
                key: r.get(0)?,
                title: r.get(1)?,
                project_key: r.get(2)?,
                project_name: r.get(3)?,
                status: r.get(4)?,
                priority: r.get(5)?,
                due_date: r.get(6)?,
            })
        })
        .ok()?;
    Some(rows.filter_map(Result::ok).collect())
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
            "SELECT COUNT(*) FROM issues WHERE status NOT IN ('done', 'canceled')",
        );
    }

    if let Some(c) = open_ro(&resolve_craft_db(db_dir, "deskcraft", "deskcraft.db")) {
        kpi_sources += 1;
        k.desk_open_tickets = query_usize(
            &c,
            "SELECT COUNT(*) FROM tickets WHERE status NOT IN ('solved', 'closed')",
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
        k.asset_total = query_usize(&c, "SELECT COUNT(*) FROM assets WHERE disposed_on IS NULL");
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
        "SELECT title, id FROM pages WHERE title LIKE ?1 OR id LIKE ?1 OR content LIKE ?1 LIMIT 5",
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

    #[test]
    fn row_readers_read_bill_stock_and_task_dbs_and_miss_cleanly() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("smbcraft_rows_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        assert!(bill_invoices(Some(&dir), &["issued"]).is_none());
        let c = Connection::open(dir.join("billcraft.db")).map_err(|e| e.to_string())?;
        c.execute_batch(
            "CREATE TABLE invoices (id TEXT PRIMARY KEY, customer_id TEXT, customer_name TEXT, customer_email TEXT,
                status TEXT, due_date TEXT, gross_cents INTEGER, notes TEXT);
             INSERT INTO invoices VALUES ('INV-1', 'acme', 'Acme', 'a@x.invalid', 'issued', '2026-11-01', 1000, NULL);
             INSERT INTO invoices VALUES ('INV-2', 'acme', 'Acme', '', 'paid', '2026-10-01', 500, 'x');",
        )
        .map_err(|e| e.to_string())?;
        let c = Connection::open(dir.join("stockcraft.db")).map_err(|e| e.to_string())?;
        c.execute_batch(
            "CREATE TABLE items (sku TEXT PRIMARY KEY, name TEXT, qty_on_hand INTEGER, min_stock INTEGER, unit_cost_cents INTEGER);
             INSERT INTO items VALUES ('MUG', 'Mug', 3, 0, 400);
             INSERT INTO items VALUES ('TEE', 'Tee', 9, 10, 900);
             INSERT INTO items VALUES ('CAP', 'Cap', 50, 5, 700);",
        )
        .map_err(|e| e.to_string())?;
        let c = Connection::open(dir.join("taskcraft.db")).map_err(|e| e.to_string())?;
        c.execute_batch(
            "CREATE TABLE projects (id INTEGER PRIMARY KEY, key TEXT, name TEXT);
             CREATE TABLE issues (id INTEGER PRIMARY KEY, project_id INTEGER, number INTEGER, title TEXT,
                status TEXT, priority TEXT, due_date TEXT);
             INSERT INTO projects VALUES (1, 'OPS', 'Ops');
             INSERT INTO issues VALUES (1, 1, 1, 'Open one', 'todo', 'high', NULL);
             INSERT INTO issues VALUES (2, 1, 2, 'Closed', 'done', 'low', NULL);",
        )
        .map_err(|e| e.to_string())?;
        let open = bill_invoices(Some(&dir), &["issued", "overdue"]).ok_or("no bill db")?;
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].customer_email, "a@x.invalid");
        assert_eq!(
            bill_invoice(Some(&dir), "INV-2").map(|i| i.notes),
            Some("x".into())
        );
        let low: Vec<String> = stock_low(Some(&dir), 5)
            .ok_or("no stock db")?
            .into_iter()
            .map(|r| r.sku)
            .collect();
        assert_eq!(low, vec!["MUG", "TEE"]);
        let issues = open_issues(Some(&dir)).ok_or("no task db")?;
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].key, "OPS-1");
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
