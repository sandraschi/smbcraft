//! Expenses when SMBCraft is linked to the embedded BuchCraft.
//!
//! SMBCraft's expenses are bills the company paid a vendor. When linked they
//! go to BuchCraft, the ledger, as **draft bookings** that the bookkeeper
//! approves there (BuchCraft > Drafts); nothing is booked behind their back.
//! SpendCraft is not used: it holds employee claims that end in SEPA
//! reimbursements, and a vendor bill must not be paid out to staff.
//!
//! - A draft goes to the purchase-invoice book (ER), against BuchCraft's bank
//!   account, with the expense account chosen from the category
//!   ([`CATEGORY_ACCOUNTS`], EKR numbers; unknown categories go to
//!   [`FALLBACK_ACCOUNT`] and say so). Hardware is a low-value asset (680)
//!   up to [`GWG_LIMIT_CENTS`] net, an IT asset (620) above.
//! - A deductible expense on an account with an input-tax key gets its input
//!   VAT split off; a non-deductible one is booked gross, without input VAT.
//! - An empty ledger gets BuchCraft's EKR chart first (existing accounts are
//!   never changed).
//! - Read back: booked expense lines and SMBCraft's open drafts, at **net**
//!   amounts (input VAT is a receivable, not a cost). Booked ones have ids
//!   `BK-<entry>-<account>`, drafts `BD-<draft>`.
//! - Deleting discards an open draft, or reverses (Storno) a booked entry; a
//!   ledger never loses an entry. Changes are not undoable from SMBCraft.
//!
//! Unlinked (headless demo, tests) and outside Austria (see [`crate::linked`])
//! SMBCraft keeps using its own expenses.

use crate::model::Expense;
use crate::{fleet, CraftLinks, SmbEngine, SmbError};
use buchcraft_store::{BuchError, EntryInput, Kreis, Ledger};
use chrono::NaiveDate;
use craft_biz::Money;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Draft source and kind SMBCraft writes.
pub const SOURCE: &str = "smbcraft";
const KIND: &str = "expense";
/// Category keywords (lower case, matched as substrings, first hit wins) and
/// the EKR expense account they book to. `0` means hardware: see
/// [`GWG_LIMIT_CENTS`].
pub const CATEGORY_ACCOUNTS: &[(&[&str], u32)] = &[
    (
        &["hardware", "equipment", "robotics", "device", "computer"],
        0,
    ),
    (&["rent", "miete", "office space", "coworking"], 7400),
    (&["phone", "internet", "telecom", "mobile"], 7380),
    (
        &[
            "software",
            "saas",
            "licen",
            "subscription",
            "cloud",
            "hosting",
            "infrastructure",
            "compute",
            "crm",
        ],
        7650,
    ),
    (
        &[
            "tax",
            "legal",
            "compliance",
            "advis",
            "accounting",
            "steuer",
            "beratung",
            "notar",
            "founding",
        ],
        7750,
    ),
    (&["insurance", "versicherung"], 7700),
    (&["interest", "zins"], 8300),
    (&["bank", "fee", "finance", "geldverkehr"], 7790),
    (&["repair", "maintenance", "instand"], 7200),
    (
        &["contractor", "freelanc", "fremdleistung", "subcontract"],
        5800,
    ),
    (
        &[
            "goods",
            "merchandise",
            "material",
            "fabrication",
            "wareneinsatz",
        ],
        5000,
    ),
    (&["office", "supplies", "buero", "stationery"], 7600),
];
/// Account for categories no keyword matches (Bueromaterial).
pub const FALLBACK_ACCOUNT: u32 = 7600;
/// Austrian low-value asset limit (net): hardware up to this is a GWG (680),
/// above it an IT asset (620).
pub const GWG_LIMIT_CENTS: i64 = 100_000;

fn buch_err(e: BuchError) -> SmbError {
    match e {
        BuchError::NotFound(what) => SmbError::NotFound(format!("expense:{what}")),
        other => SmbError::Validation(format!("BuchCraft: {other}")),
    }
}

/// EKR account for a category and gross amount, and whether a keyword
/// matched.
pub fn account_for(category: &str, gross_cents: i64) -> (u32, bool) {
    let c = category.to_lowercase();
    let hit = CATEGORY_ACCOUNTS
        .iter()
        .find(|(words, _)| words.iter().any(|w| c.contains(w)))
        .map(|(_, acct)| *acct);
    match hit {
        // Net of 20% input VAT decides the GWG limit.
        Some(0) if gross_cents * 100 / 120 <= GWG_LIMIT_CENTS => (680, true),
        Some(0) => (620, true),
        Some(acct) => (acct, true),
        None => (FALLBACK_ACCOUNT, false),
    }
}

impl SmbEngine {
    /// BuchCraft's ledger on the linked `buchcraft.db` (created when it is
    /// not there yet, as BuchCraft does); `None` when SMBCraft is not linked.
    fn ledger(&self) -> Option<Result<Ledger, SmbError>> {
        let links = self.book_links()?;
        let path = fleet::craft_db_path(links.db_dir.as_deref(), "buchcraft", "buchcraft.db");
        Some(Ledger::open(&path).map_err(buch_err))
    }

    /// The expenses everything reads: SMBCraft's own, or BuchCraft's booked
    /// expense lines and SMBCraft's open drafts (net) when linked.
    /// Empty when BuchCraft cannot be read; [`Self::unreadable_crafts`] says so.
    pub fn expenses_view(&self) -> Vec<Expense> {
        self.read_expenses().unwrap_or_default()
    }

    pub(crate) fn read_expenses(&self) -> Result<Vec<Expense>, SmbError> {
        match self.book_links() {
            Some(links) => Self::buchcraft_expenses(links),
            None => Ok(self.ws.expenses.clone()),
        }
    }

    pub(crate) fn buchcraft_expenses(links: &CraftLinks) -> Result<Vec<Expense>, SmbError> {
        fleet::read_craft(links.db_dir.as_deref(), "BuchCraft", Self::expense_rows)
            .map(Option::unwrap_or_default)
    }

    fn expense_rows(conn: &rusqlite::Connection) -> rusqlite::Result<Vec<Expense>> {
        let names: BTreeMap<i64, String> = conn
            .prepare("SELECT number, name FROM accounts")
            .and_then(|mut s| {
                s.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
                    .collect()
            })?;
        let mut out: Vec<Expense> = conn
            .prepare(
                "SELECT e.id, e.entry_date, e.description, l.account, SUM(l.amount_cents),
                        MAX(l.tax_key IS NOT NULL)
                 FROM lines l JOIN entries e ON e.id = l.entry_id
                 JOIN accounts a ON a.number = l.account
                 WHERE a.kind = 'expense' AND l.is_tax = 0
                   AND e.reverses_id IS NULL AND e.reversed_by_id IS NULL
                 GROUP BY e.id, l.account ORDER BY e.entry_date, e.id",
            )
            .and_then(|mut s| {
                s.query_map([], |r| {
                    let account: i64 = r.get(3)?;
                    Ok(Expense {
                        id: format!("BK-{}-{account}", r.get::<_, i64>(0)?),
                        date: r.get(1)?,
                        vendor: r.get(2)?,
                        category: format!(
                            "{account} {}",
                            names.get(&account).cloned().unwrap_or_default()
                        ),
                        amount_cents: r.get(4)?,
                        currency: "EUR".into(),
                        deductible: r.get(5)?,
                        notes: "booked in BuchCraft".into(),
                    })
                })?
                .collect()
            })?;
        let drafts: Vec<(i64, String)> = conn
            .prepare(
                "SELECT id, input_json FROM drafts WHERE status = 'open' AND source = ?1 AND kind = ?2 ORDER BY id",
            )
            .and_then(|mut s| {
                s.query_map([SOURCE, KIND], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect()
            })?;
        for (id, json) in drafts {
            let input: EntryInput = serde_json::from_str(&json).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    1,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?;
            let Some(line) = input.lines.first() else {
                continue;
            };
            let account = i64::from(line.account);
            out.push(Expense {
                id: format!("BD-{id}"),
                date: input.date.to_string(),
                vendor: input.description.clone(),
                category: format!(
                    "{account} {}",
                    names.get(&account).cloned().unwrap_or_default()
                ),
                amount_cents: line.amount.cents(),
                currency: "EUR".into(),
                deductible: line.tax_key.is_some(),
                notes: "draft, waiting for approval in BuchCraft".into(),
            });
        }
        Ok(out)
    }

    /// A BuchCraft draft booking for a paid vendor bill. `None` when SMBCraft
    /// is not linked.
    pub(crate) fn book_expense(
        &self,
        vendor: &str,
        category: &str,
        gross_cents: i64,
        date: Option<String>,
        deductible: bool,
        notes: Option<String>,
    ) -> Option<Result<Value, SmbError>> {
        let mut ledger = match self.ledger()? {
            Ok(l) => l,
            Err(e) => return Some(Err(e)),
        };
        Some((|| {
            let date = match date.filter(|d| !d.trim().is_empty()) {
                Some(d) => NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d")
                    .map_err(|_| SmbError::Validation(format!("Date '{d}' is not YYYY-MM-DD")))?,
                None => self.today(),
            };
            let (account_no, mapped) = account_for(category, gross_cents);
            if ledger.account(account_no).is_err() {
                ledger.seed_chart().map_err(buch_err)?;
            }
            let account = ledger.account(account_no).map_err(buch_err)?;
            let tax_key = if deductible {
                account.default_tax_key
            } else {
                None
            };
            let contra = ledger.bank_account().map_err(buch_err)?;
            let code = uuid::Uuid::new_v4().simple().to_string()[..8].to_uppercase();
            let mut description = if category.trim().is_empty() {
                vendor.to_string()
            } else {
                format!("{vendor}: {}", category.trim())
            };
            if let Some(n) = notes
                .map(|n| n.trim().to_string())
                .filter(|n| !n.is_empty())
            {
                description = format!("{description} ({n})");
            }
            let input = Ledger::gross_input(
                date,
                Kreis::ER,
                &description,
                account_no,
                contra,
                Money::from_cents(gross_cents),
                tax_key,
                Some(format!("SMB-{code}")),
            )
            .map_err(buch_err)?;
            let draft = ledger
                .add_draft(
                    SOURCE,
                    KIND,
                    Some(&format!("smbcraft-expense-{code}")),
                    &input,
                )
                .map_err(buch_err)?
                .ok_or_else(|| SmbError::Validation("BuchCraft already has this draft".into()))?;
            let net = input
                .lines
                .first()
                .map_or(gross_cents, |l| l.amount.cents());
            let expense = Expense {
                id: format!("BD-{draft}"),
                vendor: description,
                category: format!("{account_no} {}", account.name),
                amount_cents: net,
                currency: "EUR".into(),
                date: date.to_string(),
                deductible: tax_key.is_some(),
                notes: "draft, waiting for approval in BuchCraft".into(),
            };
            Ok(json!({
                "expense": expense, "draft": draft, "account": account_no,
                "account_name": account.name, "category_matched": mapped,
                "gross_cents": gross_cents, "in": "buchcraft",
            }))
        })())
    }

    /// Discard an open SMBCraft draft (`BD-<draft>`) or reverse a booked
    /// entry (`BK-<entry>-<account>`). `None` when SMBCraft is not linked.
    pub(crate) fn unbook_expense(&self, id: &str) -> Option<Result<Value, SmbError>> {
        let mut ledger = match self.ledger()? {
            Ok(l) => l,
            Err(e) => return Some(Err(e)),
        };
        Some((|| {
            if let Some(n) = id.strip_prefix("BD-").and_then(|n| n.parse::<i64>().ok()) {
                ledger.discard_draft(n).map_err(buch_err)?;
                return Ok(json!({ "deleted": id, "draft_discarded": n, "in": "buchcraft" }));
            }
            let entry = id
                .strip_prefix("BK-")
                .and_then(|r| r.split('-').next())
                .and_then(|n| n.parse::<i64>().ok())
                .ok_or_else(|| SmbError::NotFound(format!("expense:{id}")))?;
            let storno = ledger
                .reverse(entry, self.today(), "Deleted in SMBCraft")
                .map_err(buch_err)?;
            Ok(json!({ "deleted": id, "reversed_by": storno.id, "in": "buchcraft" }))
        })())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_find_their_accounts_and_unknown_ones_say_so() {
        assert_eq!(account_for("Compliance & Tax", 50_000), (7750, true));
        assert_eq!(account_for("Infrastructure", 4_900), (7650, true));
        assert_eq!(account_for("Hardware & Fabrication", 60_000), (680, true));
        assert_eq!(account_for("Hardware & Fabrication", 600_000), (620, true));
        assert_eq!(account_for("Snacks", 1_000), (FALLBACK_ACCOUNT, false));
    }
}
