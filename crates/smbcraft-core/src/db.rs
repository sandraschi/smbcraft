use crate::activity::{self, NewEntry};
use crate::auth::Role;
use crate::error::SmbError;
use crate::model::{
    default_onboarding_steps, Account, Asset, Client, Contract, ContractStatus, CurrencyCode,
    ExecutiveSnapshot, Expense, Invoice, InvoiceStatus, Jurisdiction, OnboardingStep, ProductItem,
    ShareholderGrant, SmbWorkspace, TaskItem, TaskPriority, TeamMember, WikiPage,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};

/// Returns the default per-user SQLite database path for SMBCraft.
pub fn default_db_path() -> PathBuf {
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local_app_data)
            .join("smbcraft")
            .join("smbcraft.db");
    }
    if let Some(xdg_data) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(xdg_data).join("smbcraft").join("smbcraft.db");
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        return PathBuf::from(home).join(".smbcraft").join("smbcraft.db");
    }
    PathBuf::from("smbcraft.db")
}

fn ensure_schema(conn: &Connection) -> Result<(), SmbError> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS workspace_meta (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            title TEXT NOT NULL,
            jurisdiction TEXT NOT NULL DEFAULT 'AT',
            currency TEXT NOT NULL DEFAULT 'EUR',
            founding_checklist_done TEXT NOT NULL DEFAULT '[]'
        );
        CREATE TABLE IF NOT EXISTS shareholders (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            role TEXT NOT NULL,
            shares INTEGER NOT NULL,
            vesting_months INTEGER NOT NULL,
            cliff_months INTEGER NOT NULL,
            start_date TEXT NOT NULL,
            paid_in_cents INTEGER NOT NULL,
            eighty_three_b_filed INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS clients (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            company TEXT NOT NULL,
            email TEXT NOT NULL,
            notes TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS invoices (
            id TEXT PRIMARY KEY,
            client_id TEXT NOT NULL,
            title TEXT NOT NULL,
            amount_cents INTEGER NOT NULL,
            currency TEXT NOT NULL,
            status TEXT NOT NULL,
            due_date TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS expenses (
            id TEXT PRIMARY KEY,
            vendor TEXT NOT NULL,
            category TEXT NOT NULL,
            amount_cents INTEGER NOT NULL,
            currency TEXT NOT NULL,
            date TEXT NOT NULL,
            deductible INTEGER NOT NULL,
            notes TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS contracts (
            id TEXT PRIMARY KEY,
            client_id TEXT NOT NULL,
            title TEXT NOT NULL,
            value_cents INTEGER NOT NULL,
            currency TEXT NOT NULL,
            status TEXT NOT NULL,
            renewal_date TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS tasks (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            project TEXT NOT NULL,
            priority TEXT NOT NULL,
            done INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS accounts (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            institution TEXT NOT NULL,
            currency TEXT NOT NULL,
            balance_cents INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS assets (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            category TEXT NOT NULL,
            serial TEXT NOT NULL,
            value_cents INTEGER NOT NULL,
            assigned_to TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS members (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            role TEXT NOT NULL,
            hourly_rate_cents INTEGER NOT NULL,
            active INTEGER NOT NULL,
            email TEXT NOT NULL DEFAULT '',
            department TEXT NOT NULL DEFAULT '',
            start_date TEXT NOT NULL DEFAULT '',
            rbac_role TEXT NOT NULL DEFAULT 'Ops',
            onboarding_json TEXT NOT NULL DEFAULT '[]',
            notes TEXT NOT NULL DEFAULT ''
        );
        CREATE TABLE IF NOT EXISTS wiki_pages (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            category TEXT NOT NULL,
            body TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS products (
            id TEXT PRIMARY KEY,
            sku TEXT NOT NULL,
            name TEXT NOT NULL,
            unit_price_cents INTEGER NOT NULL,
            stock_qty INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS snapshots (
            id TEXT PRIMARY KEY,
            created_at TEXT NOT NULL,
            cash_cents INTEGER NOT NULL,
            burn_cents INTEGER NOT NULL,
            runway_label TEXT NOT NULL,
            open_risks INTEGER NOT NULL,
            briefing TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS time_entries (
            id TEXT PRIMARY KEY,
            member_id TEXT NOT NULL,
            date TEXT NOT NULL,
            minutes INTEGER NOT NULL,
            contract_id TEXT NOT NULL DEFAULT '',
            client_id TEXT NOT NULL DEFAULT '',
            project TEXT NOT NULL DEFAULT '',
            note TEXT NOT NULL DEFAULT '',
            billable INTEGER NOT NULL DEFAULT 0,
            invoice_id TEXT NOT NULL DEFAULT ''
        );
        CREATE TABLE IF NOT EXISTS shop_imports (
            id TEXT PRIMARY KEY,
            json TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS bill_reminders (
            id TEXT PRIMARY KEY,
            json TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS workflows (
            id TEXT PRIMARY KEY,
            json TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS workflow_runs (
            id TEXT PRIMARY KEY,
            workflow_id TEXT NOT NULL,
            started_at TEXT NOT NULL,
            status TEXT NOT NULL,
            json TEXT NOT NULL
        );
        ",
    )?;
    for (col, ddl) in [
        (
            "reminder_count",
            "ALTER TABLE invoices ADD COLUMN reminder_count INTEGER NOT NULL DEFAULT 0",
        ),
        (
            "last_reminder",
            "ALTER TABLE invoices ADD COLUMN last_reminder TEXT NOT NULL DEFAULT ''",
        ),
    ] {
        let mut stmt = conn.prepare("PRAGMA table_info(invoices)")?;
        let exists = stmt
            .query_map([], |r| r.get::<_, String>(1))?
            .filter_map(Result::ok)
            .any(|c| c == col);
        if !exists {
            conn.execute_batch(ddl)?;
        }
    }
    // Clients got a postal address after the first releases.
    {
        let mut stmt = conn.prepare("PRAGMA table_info(clients)")?;
        let exists = stmt
            .query_map([], |r| r.get::<_, String>(1))?
            .filter_map(Result::ok)
            .any(|c| c == "address_json");
        if !exists {
            conn.execute_batch(
                "ALTER TABLE clients ADD COLUMN address_json TEXT NOT NULL DEFAULT ''",
            )?;
        }
    }
    // Migrate existing members table if opened from an earlier v0.1 db
    for (col, ddl) in [
        (
            "email",
            "ALTER TABLE members ADD COLUMN email TEXT NOT NULL DEFAULT ''",
        ),
        (
            "department",
            "ALTER TABLE members ADD COLUMN department TEXT NOT NULL DEFAULT ''",
        ),
        (
            "start_date",
            "ALTER TABLE members ADD COLUMN start_date TEXT NOT NULL DEFAULT ''",
        ),
        (
            "rbac_role",
            "ALTER TABLE members ADD COLUMN rbac_role TEXT NOT NULL DEFAULT 'Ops'",
        ),
        (
            "onboarding_json",
            "ALTER TABLE members ADD COLUMN onboarding_json TEXT NOT NULL DEFAULT '[]'",
        ),
        (
            "notes",
            "ALTER TABLE members ADD COLUMN notes TEXT NOT NULL DEFAULT ''",
        ),
        (
            "cost_rate_cents",
            "ALTER TABLE members ADD COLUMN cost_rate_cents INTEGER NOT NULL DEFAULT 0",
        ),
    ] {
        let mut stmt = conn.prepare("PRAGMA table_info(members)")?;
        let exists = stmt
            .query_map([], |r| r.get::<_, String>(1))?
            .filter_map(Result::ok)
            .any(|c| c == col);
        if !exists {
            conn.execute_batch(ddl)?;
        }
    }
    Ok(())
}

const ADD_DEMO_COLUMN: &str =
    "ALTER TABLE workspace_meta ADD COLUMN demo INTEGER NOT NULL DEFAULT 0";

/// The save counter of the database a connection is open on: 0 until the
/// first counted save. Every save adds one, so a program can tell that
/// another one wrote since it loaded.
fn read_revision(conn: &Connection) -> Result<i64, SmbError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS store_revision (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            revision INTEGER NOT NULL
        );",
    )?;
    let revision: Option<i64> = conn
        .query_row(
            "SELECT revision FROM store_revision WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    Ok(revision.unwrap_or(0))
}

/// The save counter of the database at `path` (0 for a file that does not
/// exist yet).
pub fn db_revision(path: &Path) -> Result<i64, SmbError> {
    if !path.exists() {
        return Ok(0);
    }
    let conn = Connection::open(path)?;
    read_revision(&conn)
}

/// Put the save counter of the database at `path` above both its own value and
/// `other`, and return it. A restored database needs this: a program that is
/// still open on the replaced data then finds a counter it does not know and
/// is refused, instead of saving over the restored data.
pub fn raise_revision(path: &Path, other: i64) -> Result<i64, SmbError> {
    let mut conn = Connection::open(path)?;
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let raised = read_revision(&tx)?.max(other).saturating_add(1);
    tx.execute(
        "INSERT OR REPLACE INTO store_revision (id, revision) VALUES (1, ?1)",
        params![raised],
    )?;
    tx.commit()?;
    Ok(raised)
}

/// Write the workspace, whatever the database holds. For a new file or a
/// copy; a program that loaded the database saves with
/// [`save_to_db_checked`].
pub fn save_to_db(ws: &SmbWorkspace, path: &Path) -> Result<(), SmbError> {
    save_to_db_checked(ws, path, None).map(|_| ())
}

/// Write the workspace and return the new save counter. With `expected`,
/// the write happens only if the database is still at that counter;
/// otherwise another program saved in between and the result is
/// [`SmbError::Stale`], with the database unchanged.
pub fn save_to_db_checked(
    ws: &SmbWorkspace,
    path: &Path,
    expected: Option<i64>,
) -> Result<i64, SmbError> {
    save(ws, path, expected, None)
}

/// [`save_to_db_checked`], and record who made the change: both are written,
/// or neither.
pub fn save_as(
    ws: &SmbWorkspace,
    path: &Path,
    expected: Option<i64>,
    entry: &NewEntry,
) -> Result<i64, SmbError> {
    save(ws, path, expected, Some(entry))
}

fn save(
    ws: &SmbWorkspace,
    path: &Path,
    expected: Option<i64>,
    entry: Option<&NewEntry>,
) -> Result<i64, SmbError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| SmbError::Io(e.to_string()))?;
        }
    }
    let mut conn = Connection::open(path)?;
    // The write lock is taken before the counter is read, so two programs
    // cannot both see the old counter and both write.
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let revision = read_revision(&tx)?;
    if let Some(expected) = expected {
        if expected != revision {
            return Err(SmbError::Stale(format!(
                "{} was saved by another program (save {revision}, this program loaded save {expected})",
                path.display()
            )));
        }
    }
    ensure_schema(&tx)?;
    tx.execute_batch(activity::SCHEMA)?;

    let _ = tx.execute(
        "ALTER TABLE workspace_meta ADD COLUMN jurisdiction TEXT NOT NULL DEFAULT 'AT'",
        [],
    );
    let _ = tx.execute(
        "ALTER TABLE workspace_meta ADD COLUMN currency TEXT NOT NULL DEFAULT 'EUR'",
        [],
    );
    let _ = tx.execute(
        "ALTER TABLE workspace_meta ADD COLUMN founding_checklist_done TEXT NOT NULL DEFAULT '[]'",
        [],
    );

    let _ = tx.execute(ADD_DEMO_COLUMN, []);

    tx.execute("DELETE FROM workspace_meta", [])?;
    tx.execute("DELETE FROM clients", [])?;
    tx.execute("DELETE FROM invoices", [])?;
    tx.execute("DELETE FROM expenses", [])?;
    tx.execute("DELETE FROM contracts", [])?;
    tx.execute("DELETE FROM tasks", [])?;
    tx.execute("DELETE FROM accounts", [])?;
    tx.execute("DELETE FROM assets", [])?;
    tx.execute("DELETE FROM members", [])?;
    tx.execute("DELETE FROM wiki_pages", [])?;
    tx.execute("DELETE FROM products", [])?;
    tx.execute("DELETE FROM snapshots", [])?;
    tx.execute("DELETE FROM workflows", [])?;
    tx.execute("DELETE FROM shop_imports", [])?;
    tx.execute("DELETE FROM bill_reminders", [])?;
    tx.execute("DELETE FROM time_entries", [])?;
    tx.execute("DELETE FROM workflow_runs", [])?;
    tx.execute("DELETE FROM shareholders", [])?;

    let checklist_json =
        serde_json::to_string(&ws.founding_checklist_done).unwrap_or_else(|_| "[]".into());
    tx.execute(
        "INSERT INTO workspace_meta (id, title, jurisdiction, currency, founding_checklist_done, demo) VALUES (1, ?1, ?2, ?3, ?4, ?5)",
        params![
            ws.title,
            ws.jurisdiction.code(),
            ws.currency.code(),
            checklist_json,
            ws.demo
        ],
    )?;

    {
        let mut s = tx.prepare(
            "INSERT INTO clients (id, name, company, email, notes, address_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for c in &ws.clients {
            let address = if c.address == crate::model::ClientAddress::default() {
                String::new()
            } else {
                serde_json::to_string(&c.address)
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?
            };
            s.execute(params![c.id, c.name, c.company, c.email, c.notes, address])?;
        }
    }
    {
        let mut s = tx.prepare(
            "INSERT INTO invoices (id, client_id, title, amount_cents, currency, status, due_date, reminder_count, last_reminder) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        for i in &ws.invoices {
            s.execute(params![
                i.id,
                i.client_id,
                i.title,
                i.amount_cents,
                i.currency,
                i.status.label(),
                i.due_date,
                i.reminder_count,
                i.last_reminder,
            ])?;
        }
    }
    {
        let mut s = tx.prepare(
            "INSERT INTO expenses (id, vendor, category, amount_cents, currency, date, deductible, notes) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?;
        for e in &ws.expenses {
            s.execute(params![
                e.id,
                e.vendor,
                e.category,
                e.amount_cents,
                e.currency,
                e.date,
                i64::from(e.deductible),
                e.notes,
            ])?;
        }
    }
    {
        let mut s = tx.prepare(
            "INSERT INTO contracts (id, client_id, title, value_cents, currency, status, renewal_date) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        for c in &ws.contracts {
            s.execute(params![
                c.id,
                c.client_id,
                c.title,
                c.value_cents,
                c.currency,
                c.status.label(),
                c.renewal_date,
            ])?;
        }
    }
    {
        let mut s = tx.prepare(
            "INSERT INTO tasks (id, title, project, priority, done) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for t in &ws.tasks {
            s.execute(params![
                t.id,
                t.title,
                t.project,
                t.priority.label(),
                i64::from(t.done),
            ])?;
        }
    }
    {
        let mut s = tx.prepare(
            "INSERT INTO accounts (id, name, institution, currency, balance_cents) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for a in &ws.accounts {
            s.execute(params![
                a.id,
                a.name,
                a.institution,
                a.currency,
                a.balance_cents
            ])?;
        }
    }
    {
        let mut s = tx.prepare(
            "INSERT INTO assets (id, name, category, serial, value_cents, assigned_to) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for a in &ws.assets {
            s.execute(params![
                a.id,
                a.name,
                a.category,
                a.serial,
                a.value_cents,
                a.assigned_to
            ])?;
        }
    }
    {
        let mut s = tx.prepare(
            "INSERT INTO members (id, name, role, hourly_rate_cents, active, email, department, start_date, rbac_role, onboarding_json, notes, cost_rate_cents) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        )?;
        for m in &ws.members {
            let onboarding_json = serde_json::to_string(&m.onboarding_steps)
                .map_err(|e| SmbError::Serialization(e.to_string()))?;
            s.execute(params![
                m.id,
                m.name,
                m.role,
                m.hourly_rate_cents,
                i64::from(m.active),
                m.email,
                m.department,
                m.start_date,
                m.rbac_role.label(),
                onboarding_json,
                m.notes,
                m.cost_rate_cents,
            ])?;
        }
    }
    {
        let mut s = tx.prepare(
            "INSERT INTO wiki_pages (id, title, category, body) VALUES (?1, ?2, ?3, ?4)",
        )?;
        for w in &ws.wiki_pages {
            s.execute(params![w.id, w.title, w.category, w.body])?;
        }
    }
    {
        let mut s = tx.prepare(
            "INSERT INTO products (id, sku, name, unit_price_cents, stock_qty) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for p in &ws.products {
            s.execute(params![
                p.id,
                p.sku,
                p.name,
                p.unit_price_cents,
                p.stock_qty
            ])?;
        }
    }
    {
        let mut s = tx.prepare(
            "INSERT INTO snapshots (id, created_at, cash_cents, burn_cents, runway_label, open_risks, briefing) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        for snp in &ws.snapshots {
            s.execute(params![
                snp.id,
                snp.created_at,
                snp.cash_cents,
                snp.burn_cents,
                snp.runway_label,
                snp.open_risks as i64,
                snp.briefing,
            ])?;
        }
    }

    {
        let mut s = tx.prepare("INSERT INTO workflows (id, json) VALUES (?1, ?2)")?;
        for w in &ws.workflows {
            let j = serde_json::to_string(w).map_err(|e| SmbError::Io(e.to_string()))?;
            s.execute(params![w.id, j])?;
        }
    }
    {
        let mut s = tx.prepare(
            "INSERT INTO workflow_runs (id, workflow_id, started_at, status, json) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for r in &ws.workflow_runs {
            let j = serde_json::to_string(r).map_err(|e| SmbError::Io(e.to_string()))?;
            s.execute(params![
                r.id,
                r.workflow_id,
                r.started_at,
                r.status.label(),
                j
            ])?;
        }
    }

    {
        let mut s = tx.prepare(
            "INSERT INTO time_entries (id, member_id, date, minutes, contract_id, client_id, project, note, billable, invoice_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        )?;
        for t in &ws.time_entries {
            s.execute(params![
                t.id,
                t.member_id,
                t.date,
                t.minutes,
                t.contract_id,
                t.client_id,
                t.project,
                t.note,
                i64::from(t.billable),
                t.invoice_id,
            ])?;
        }
    }
    {
        let mut s = tx.prepare("INSERT INTO shop_imports (id, json) VALUES (?1, ?2)")?;
        for r in &ws.shop_imports {
            let j = serde_json::to_string(r).map_err(|e| SmbError::Io(e.to_string()))?;
            s.execute(params![r.id, j])?;
        }
    }
    {
        let mut s = tx.prepare("INSERT INTO bill_reminders (id, json) VALUES (?1, ?2)")?;
        for r in &ws.bill_reminders {
            let j = serde_json::to_string(r).map_err(|e| SmbError::Io(e.to_string()))?;
            s.execute(params![r.invoice_id, j])?;
        }
    }

    {
        let mut s = tx.prepare(
            "INSERT INTO shareholders (id, name, role, shares, vesting_months, cliff_months, start_date, paid_in_cents, eighty_three_b_filed) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        for sh in &ws.shareholders {
            s.execute(params![
                sh.id,
                sh.name,
                sh.role,
                sh.shares as i64,
                sh.vesting_months as i64,
                sh.cliff_months as i64,
                sh.start_date,
                sh.paid_in_cents,
                i32::from(sh.eighty_three_b_filed),
            ])?;
        }
    }

    let saved = revision + 1;
    tx.execute(
        "INSERT INTO store_revision (id, revision) VALUES (1, ?1)
         ON CONFLICT(id) DO UPDATE SET revision = excluded.revision",
        params![saved],
    )?;
    if let Some(entry) = entry {
        activity::append(&tx, entry)?;
    }
    tx.commit()?;
    Ok(saved)
}

pub fn load_from_db(path: &Path) -> Result<Option<SmbWorkspace>, SmbError> {
    if !path.exists() {
        return Ok(None);
    }
    let conn = Connection::open(path)?;
    ensure_schema(&conn)?;
    // Not needed to read the company: a file that cannot be written opens
    // without it.
    let _ = conn.execute_batch(activity::SCHEMA);

    let _ = conn.execute(
        "ALTER TABLE workspace_meta ADD COLUMN jurisdiction TEXT NOT NULL DEFAULT 'AT'",
        [],
    );
    let _ = conn.execute(
        "ALTER TABLE workspace_meta ADD COLUMN currency TEXT NOT NULL DEFAULT 'EUR'",
        [],
    );
    let _ = conn.execute(
        "ALTER TABLE workspace_meta ADD COLUMN founding_checklist_done TEXT NOT NULL DEFAULT '[]'",
        [],
    );

    // Adding the column succeeds only on a database written before the demo
    // flag existed; there the demo company is recognised by its title.
    let before_demo_flag = conn.execute(ADD_DEMO_COLUMN, []).is_ok();

    let meta_row: Option<(String, String, String, String, bool)> = conn
        .query_row(
            "SELECT title, jurisdiction, currency, founding_checklist_done, demo FROM workspace_meta WHERE id = 1",
            [],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .optional()?;
    let Some((title, raw_jur, raw_cur, raw_chk, demo_flag)) = meta_row else {
        return Ok(None);
    };
    let demo = demo_flag || (before_demo_flag && title == crate::model::DEMO_TITLE);
    if demo && !demo_flag {
        // Kept in the file, so the next load, which finds the column, agrees.
        conn.execute("UPDATE workspace_meta SET demo = 1 WHERE id = 1", [])?;
    }
    let jurisdiction = Jurisdiction::from_str_loose(&raw_jur).unwrap_or_default();
    let currency =
        CurrencyCode::from_str_loose(&raw_cur).unwrap_or_else(|| jurisdiction.default_currency());
    let founding_checklist_done: Vec<String> = serde_json::from_str(&raw_chk).unwrap_or_default();

    let mut clients = Vec::new();
    {
        let mut s = conn.prepare(
            "SELECT id, name, company, email, notes, address_json FROM clients ORDER BY rowid",
        )?;
        let rows = s.query_map([], |r| {
            let raw: String = r.get(5)?;
            // Empty: no address was ever set. Anything else must parse.
            let address = if raw.trim().is_empty() {
                crate::model::ClientAddress::default()
            } else {
                serde_json::from_str(&raw).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        5,
                        rusqlite::types::Type::Text,
                        Box::new(e),
                    )
                })?
            };
            Ok(Client {
                id: r.get(0)?,
                name: r.get(1)?,
                company: r.get(2)?,
                email: r.get(3)?,
                notes: r.get(4)?,
                address,
            })
        })?;
        for r in rows {
            clients.push(r?);
        }
    }

    let mut invoices = Vec::new();
    {
        let mut s = conn.prepare(
            "SELECT id, client_id, title, amount_cents, currency, status, due_date, reminder_count, last_reminder FROM invoices ORDER BY rowid",
        )?;
        let rows = s.query_map([], |r| {
            let status_str: String = r.get(5)?;
            Ok(Invoice {
                id: r.get(0)?,
                client_id: r.get(1)?,
                title: r.get(2)?,
                amount_cents: r.get(3)?,
                currency: r.get(4)?,
                status: InvoiceStatus::from_str_lossy(&status_str),
                due_date: r.get(6)?,
                reminder_count: r.get(7)?,
                last_reminder: r.get(8)?,
            })
        })?;
        for r in rows {
            invoices.push(r?);
        }
    }

    let mut expenses = Vec::new();
    {
        let mut s = conn.prepare(
            "SELECT id, vendor, category, amount_cents, currency, date, deductible, notes FROM expenses ORDER BY rowid",
        )?;
        let rows = s.query_map([], |r| {
            let ded: i64 = r.get(6)?;
            Ok(Expense {
                id: r.get(0)?,
                vendor: r.get(1)?,
                category: r.get(2)?,
                amount_cents: r.get(3)?,
                currency: r.get(4)?,
                date: r.get(5)?,
                deductible: ded != 0,
                notes: r.get(7)?,
            })
        })?;
        for r in rows {
            expenses.push(r?);
        }
    }

    let mut contracts = Vec::new();
    {
        let mut s = conn.prepare(
            "SELECT id, client_id, title, value_cents, currency, status, renewal_date FROM contracts ORDER BY rowid",
        )?;
        let rows = s.query_map([], |r| {
            let status_str: String = r.get(5)?;
            Ok(Contract {
                id: r.get(0)?,
                client_id: r.get(1)?,
                title: r.get(2)?,
                value_cents: r.get(3)?,
                currency: r.get(4)?,
                status: ContractStatus::from_str_lossy(&status_str),
                renewal_date: r.get(6)?,
            })
        })?;
        for r in rows {
            contracts.push(r?);
        }
    }

    let mut tasks = Vec::new();
    {
        let mut s =
            conn.prepare("SELECT id, title, project, priority, done FROM tasks ORDER BY rowid")?;
        let rows = s.query_map([], |r| {
            let prio_str: String = r.get(3)?;
            let done_i: i64 = r.get(4)?;
            Ok(TaskItem {
                id: r.get(0)?,
                title: r.get(1)?,
                project: r.get(2)?,
                priority: TaskPriority::from_str_lossy(&prio_str),
                done: done_i != 0,
            })
        })?;
        for r in rows {
            tasks.push(r?);
        }
    }

    let mut accounts = Vec::new();
    {
        let mut s = conn.prepare(
            "SELECT id, name, institution, currency, balance_cents FROM accounts ORDER BY rowid",
        )?;
        let rows = s.query_map([], |r| {
            Ok(Account {
                id: r.get(0)?,
                name: r.get(1)?,
                institution: r.get(2)?,
                currency: r.get(3)?,
                balance_cents: r.get(4)?,
            })
        })?;
        for r in rows {
            accounts.push(r?);
        }
    }

    let mut assets = Vec::new();
    {
        let mut s = conn.prepare(
            "SELECT id, name, category, serial, value_cents, assigned_to FROM assets ORDER BY rowid",
        )?;
        let rows = s.query_map([], |r| {
            Ok(Asset {
                id: r.get(0)?,
                name: r.get(1)?,
                category: r.get(2)?,
                serial: r.get(3)?,
                value_cents: r.get(4)?,
                assigned_to: r.get(5)?,
            })
        })?;
        for r in rows {
            assets.push(r?);
        }
    }

    let mut members = Vec::new();
    {
        let mut s = conn.prepare(
            "SELECT id, name, role, hourly_rate_cents, active, email, department, start_date, rbac_role, onboarding_json, notes, cost_rate_cents FROM members ORDER BY rowid",
        )?;
        let rows = s.query_map([], |r| {
            let active_i: i64 = r.get(4)?;
            let rbac_str: String = r.get(8)?;
            let onb_json: String = r.get(9)?;
            let steps: Vec<OnboardingStep> = serde_json::from_str(&onb_json).unwrap_or_default();
            Ok(TeamMember {
                id: r.get(0)?,
                name: r.get(1)?,
                role: r.get(2)?,
                hourly_rate_cents: r.get(3)?,
                cost_rate_cents: r.get(11)?,
                active: active_i != 0,
                email: r.get(5)?,
                department: r.get(6)?,
                start_date: r.get(7)?,
                rbac_role: Role::from_str_strict(&rbac_str).unwrap_or(Role::Ops),
                onboarding_steps: if steps.is_empty() {
                    default_onboarding_steps(false)
                } else {
                    steps
                },
                notes: r.get(10)?,
            })
        })?;
        for r in rows {
            members.push(r?);
        }
    }

    let mut wiki_pages = Vec::new();
    {
        let mut s =
            conn.prepare("SELECT id, title, category, body FROM wiki_pages ORDER BY rowid")?;
        let rows = s.query_map([], |r| {
            Ok(WikiPage {
                id: r.get(0)?,
                title: r.get(1)?,
                category: r.get(2)?,
                body: r.get(3)?,
            })
        })?;
        for r in rows {
            wiki_pages.push(r?);
        }
    }

    let mut products = Vec::new();
    {
        let mut s = conn.prepare(
            "SELECT id, sku, name, unit_price_cents, stock_qty FROM products ORDER BY rowid",
        )?;
        let rows = s.query_map([], |r| {
            Ok(ProductItem {
                id: r.get(0)?,
                sku: r.get(1)?,
                name: r.get(2)?,
                unit_price_cents: r.get(3)?,
                stock_qty: r.get(4)?,
            })
        })?;
        for r in rows {
            products.push(r?);
        }
    }

    let mut snapshots = Vec::new();
    {
        let mut s = conn.prepare(
            "SELECT id, created_at, cash_cents, burn_cents, runway_label, open_risks, briefing FROM snapshots ORDER BY rowid",
        )?;
        let rows = s.query_map([], |r| {
            let risks_i: i64 = r.get(5)?;
            Ok(ExecutiveSnapshot {
                id: r.get(0)?,
                created_at: r.get(1)?,
                cash_cents: r.get(2)?,
                burn_cents: r.get(3)?,
                runway_label: r.get(4)?,
                open_risks: risks_i.max(0) as usize,
                briefing: r.get(6)?,
            })
        })?;
        for r in rows {
            snapshots.push(r?);
        }
    }

    // Workflows and runs are stored as JSON; a row that no longer parses
    // (written by a newer version) is skipped rather than failing the load.
    let mut workflows = Vec::new();
    {
        let mut s = conn.prepare("SELECT json FROM workflows ORDER BY rowid")?;
        let rows = s.query_map([], |r| r.get::<_, String>(0))?;
        for r in rows {
            if let Ok(w) = serde_json::from_str(&r?) {
                workflows.push(w);
            }
        }
    }
    let mut workflow_runs = Vec::new();
    {
        let mut s = conn.prepare("SELECT json FROM workflow_runs ORDER BY rowid")?;
        let rows = s.query_map([], |r| r.get::<_, String>(0))?;
        for r in rows {
            if let Ok(w) = serde_json::from_str(&r?) {
                workflow_runs.push(w);
            }
        }
    }

    let mut time_entries = Vec::new();
    {
        let mut s = conn.prepare(
            "SELECT id, member_id, date, minutes, contract_id, client_id, project, note, billable, invoice_id FROM time_entries ORDER BY rowid",
        )?;
        let rows = s.query_map([], |r| {
            let billable: i64 = r.get(8)?;
            Ok(crate::model::TimeEntry {
                id: r.get(0)?,
                member_id: r.get(1)?,
                date: r.get(2)?,
                minutes: r.get(3)?,
                contract_id: r.get(4)?,
                client_id: r.get(5)?,
                project: r.get(6)?,
                note: r.get(7)?,
                billable: billable != 0,
                invoice_id: r.get(9)?,
            })
        })?;
        for r in rows {
            time_entries.push(r?);
        }
    }

    let mut shop_imports = Vec::new();
    {
        let mut s = conn.prepare("SELECT json FROM shop_imports ORDER BY rowid")?;
        let rows = s.query_map([], |r| r.get::<_, String>(0))?;
        for r in rows {
            if let Ok(w) = serde_json::from_str(&r?) {
                shop_imports.push(w);
            }
        }
    }

    let mut bill_reminders = Vec::new();
    {
        let mut s = conn.prepare("SELECT json FROM bill_reminders ORDER BY rowid")?;
        let rows = s.query_map([], |r| r.get::<_, String>(0))?;
        for r in rows {
            if let Ok(w) = serde_json::from_str(&r?) {
                bill_reminders.push(w);
            }
        }
    }

    let mut shareholders = Vec::new();
    {
        let mut s = conn.prepare(
            "SELECT id, name, role, shares, vesting_months, cliff_months, start_date, paid_in_cents, eighty_three_b_filed FROM shareholders ORDER BY rowid",
        )?;
        let rows = s.query_map([], |r| {
            Ok(ShareholderGrant {
                id: r.get(0)?,
                name: r.get(1)?,
                role: r.get(2)?,
                shares: r.get::<_, i64>(3)?.max(0) as u64,
                vesting_months: r.get::<_, i64>(4)?.max(0) as u32,
                cliff_months: r.get::<_, i64>(5)?.max(0) as u32,
                start_date: r.get(6)?,
                paid_in_cents: r.get(7)?,
                eighty_three_b_filed: r.get::<_, i32>(8)? != 0,
            })
        })?;
        for r in rows {
            shareholders.push(r?);
        }
    }

    Ok(Some(SmbWorkspace {
        title,
        clients,
        invoices,
        expenses,
        contracts,
        tasks,
        accounts,
        assets,
        members,
        wiki_pages,
        products,
        snapshots,
        workflows,
        workflow_runs,
        shop_imports,
        bill_reminders,
        time_entries,
        jurisdiction,
        currency,
        founding_checklist_done,
        shareholders,
        demo,
    }))
}
