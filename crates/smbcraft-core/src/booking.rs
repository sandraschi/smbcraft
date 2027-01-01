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
//! - A deductible expense gets its input VAT split off; a non-deductible one
//!   is booked gross, without input VAT. The tax key is the one the caller
//!   names ([`ExpenseTax`]) or, without one, chosen from the account and the
//!   vendor's country: the account's usual key in Austria (travel: 10 %),
//!   reverse charge for a service from abroad, intra-EU acquisition for goods
//!   from another EU country, none for goods from a third country (import
//!   VAT). The result says which key was taken and why.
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
use craft_biz::ekr::{AccountKind, TaxKey};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Draft source and kind SMBCraft writes.
pub const SOURCE: &str = "smbcraft";
const KIND: &str = "expense";
/// Category keywords (lower case, matched as substrings, first hit wins) and
/// the EKR expense account they book to. `0` means hardware: see
/// [`GWG_LIMIT_CENTS`].
pub const CATEGORY_ACCOUNTS: &[(&[&str], u32)] = &[
    // Before travel, so that "travel insurance" is insurance.
    (&["insurance", "versicherung"], 7700),
    // Before "tax", so that "taxi" is travel. A leading space means the start
    // of a word: "rail" must not find "trailer".
    (
        &[
            "travel",
            " rail",
            "bahn",
            "taxi",
            "hotel",
            "lodging",
            "flight",
            "flug",
            "reise",
            "train ticket",
            "fahrkarte",
        ],
        TRAVEL_ACCOUNT,
    ),
    (
        &["hardware", "equipment", "robotics", "device", "computer"],
        0,
    ),
    (
        &["rent", "miete", "office space", "coworking"],
        RENT_ACCOUNT,
    ),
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
/// Travel (Reise- und Fahrtaufwand). Not in BuchCraft's starter chart:
/// SMBCraft adds it to the ledger with the first travel expense.
pub const TRAVEL_ACCOUNT: u32 = 7340;
/// Software and services from abroad, where the tax passes to the buyer.
pub const FOREIGN_SERVICE_ACCOUNT: u32 = 7655;
/// Accounts that hold goods: from another EU country they are an intra-EU
/// acquisition, from a third country they come with import VAT.
const GOODS_ACCOUNTS: [u32; 4] = [5000, 620, 680, 7600];
/// Rent: taxed where the building stands, so abroad never in Austria.
const RENT_ACCOUNT: u32 = 7400;
/// EU member states other than Austria (ISO 3166 alpha-2, with `EL` as used
/// in VAT ids).
const EU_ABROAD: [&str; 27] = [
    "BE", "BG", "CY", "CZ", "DE", "DK", "EE", "EL", "ES", "FI", "FR", "GR", "HR", "HU", "IE", "IT",
    "LT", "LU", "LV", "MT", "NL", "PL", "PT", "RO", "SE", "SI", "SK",
];

/// Input tax of an expense, as the caller names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpenseTax {
    /// Austrian input VAT in percent: 20, 13 or 10.
    Rate(u32),
    /// No input tax: the bill is booked at the amount paid.
    None,
    /// Service from a business abroad; the tax passes to the buyer.
    ReverseCharge,
    /// Goods bought from another EU country.
    IntraEu,
}

impl ExpenseTax {
    pub const CHOICES: &'static [&'static str] =
        &["20", "13", "10", "0", "reverse_charge", "intra_eu"];

    /// `None` when `tax` is empty: SMBCraft chooses.
    pub fn parse(tax: Option<&str>) -> Result<Option<Self>, SmbError> {
        let Some(t) = tax.map(str::trim).filter(|t| !t.is_empty()) else {
            return Ok(None);
        };
        Ok(Some(
            match t.trim_end_matches('%').trim().to_ascii_lowercase().as_str() {
                "20" => Self::Rate(20),
                "13" => Self::Rate(13),
                "10" => Self::Rate(10),
                "0" | "none" => Self::None,
                "reverse_charge" => Self::ReverseCharge,
                "intra_eu" => Self::IntraEu,
                _ => {
                    return Err(SmbError::Validation(format!(
                        "Tax '{t}' is not one of: {}",
                        Self::CHOICES.join(", ")
                    )))
                }
            },
        ))
    }

    fn key(self) -> Option<TaxKey> {
        match self {
            Self::Rate(10) => Some(TaxKey::V10),
            Self::Rate(13) => Some(TaxKey::V13),
            Self::Rate(_) => Some(TaxKey::V20),
            Self::None => None,
            Self::ReverseCharge => Some(TaxKey::RC20),
            Self::IntraEu => Some(TaxKey::IGE20),
        }
    }
}

/// Where the vendor sits, for the tax choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    Austria,
    Eu,
    ThirdCountry,
}

fn origin_of(country: Option<&str>) -> Result<Origin, SmbError> {
    let Some(c) = country.map(str::trim).filter(|c| !c.is_empty()) else {
        return Ok(Origin::Austria);
    };
    let c = c.to_ascii_uppercase();
    if c.len() != 2 || !c.chars().all(|ch| ch.is_ascii_alphabetic()) {
        return Err(SmbError::Validation(format!(
            "Vendor country '{c}' is not a two-letter code such as DE or US"
        )));
    }
    Ok(if c == "AT" {
        Origin::Austria
    } else if EU_ABROAD.contains(&c.as_str()) {
        Origin::Eu
    } else {
        Origin::ThirdCountry
    })
}

/// The tax key for an expense nobody named a tax for, and one sentence on
/// why. `account_key` is the account's own default. Refused for a bill from
/// abroad in a category no keyword matched (`mapped` is false): goods and
/// services are taxed differently, and a guess would leave tax undeclared.
fn choose_tax(
    account: u32,
    account_key: Option<TaxKey>,
    origin: Origin,
    (mapped, flight): (bool, bool),
) -> Result<(Option<TaxKey>, &'static str), SmbError> {
    if origin != Origin::Austria && !mapped {
        return Err(SmbError::Validation(
            "SMBCraft does not know whether this category is goods or a service, and a bill from abroad is taxed differently for each. Name the tax: reverse_charge for a service, intra_eu for goods from the EU, 0 for no input tax (goods from outside the EU).".into(),
        ));
    }
    let goods = GOODS_ACCOUNTS.contains(&account);
    Ok(match (origin, goods) {
        (Origin::Austria, _) if flight => (
            None,
            "international flights carry no Austrian VAT: no input tax; name tax 13 for a domestic flight",
        ),
        (Origin::Eu | Origin::ThirdCountry, _)
            if account == TRAVEL_ACCOUNT || account == RENT_ACCOUNT =>
        (
            None,
            "travel and rent abroad carry the tax of that country: no Austrian input tax",
        ),
        (Origin::Eu | Origin::ThirdCountry, false) if account_key.is_none() => (
            None,
            "usually free of VAT (insurance, bank, interest): no input tax",
        ),
        (Origin::Austria, _) if account == TRAVEL_ACCOUNT => (
            Some(TaxKey::V10),
            "travel is booked with 10 % input tax (train, taxi, hotel); name tax 20 for fuel or parking",
        ),
        (Origin::Austria, _) => (account_key, "the account's usual Austrian input tax"),
        (Origin::Eu, true) => (
            Some(TaxKey::IGE20),
            "goods from another EU country: intra-EU acquisition, you owe and deduct the tax",
        ),
        (Origin::ThirdCountry, true) => (
            None,
            "goods from outside the EU: booked without input tax; the import VAT is on the customs notice and is booked in BuchCraft",
        ),
        (_, false) => (
            Some(TaxKey::RC20),
            "service from a business abroad: reverse charge, you owe and deduct the tax",
        ),
    })
}

/// The tax key and the reason for an expense without input tax: one that is
/// not deductible, or any bill of an exempt small business. The keys for
/// bills from abroad always deduct what they declare, so they are refused.
fn no_input_tax(
    small_business: bool,
    named: Option<ExpenseTax>,
    origin: Origin,
) -> Result<(Option<TaxKey>, &'static str), SmbError> {
    match named {
        Some(ExpenseTax::ReverseCharge | ExpenseTax::IntraEu) => {
            return Err(SmbError::Validation(
                "Reverse charge and intra-EU acquisition would deduct the tax again, which is not allowed for this expense. Book it in BuchCraft with the tax you owe, or leave tax out here.".into(),
            ))
        }
        Some(ExpenseTax::Rate(pct)) if small_business => {
            return Err(SmbError::Validation(format!(
                "Your company is set as an exempt small business, so {pct} % input tax cannot be deducted. Leave tax out, or change small_business with set_company_details."
            )))
        }
        _ => {}
    }
    Ok((
        None,
        match (origin, small_business) {
            (Origin::Austria, true) => {
                "exempt small business: booked at the amount paid, without input tax"
            }
            (Origin::Austria, false) => "not deductible: booked at the amount paid",
            _ => "no input tax: booked at the amount paid. Austrian tax on a bill from abroad may still be owed; if so, book it in BuchCraft",
        },
    ))
}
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
    let c = format!(" {}", category.to_lowercase());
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

    /// A BuchCraft draft booking for a paid vendor bill. The last argument
    /// is `(deductible, named tax, vendor country)`: without a named tax SMBCraft chooses
    /// from the account and the country and says why. `None` when SMBCraft is
    /// not linked.
    pub(crate) fn book_expense(
        &self,
        vendor: &str,
        category: &str,
        gross_cents: i64,
        date: Option<String>,
        notes: Option<String>,
        (deductible, named, country): (bool, Option<ExpenseTax>, Option<&str>),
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
            let origin = origin_of(country)?;
            let small_business = self.is_small_business()?;
            // A bill from abroad carries no Austrian VAT: what was paid is
            // the net amount, so the low-value limit is checked against it.
            let for_limit = if origin == Origin::Austria {
                gross_cents
            } else {
                gross_cents.saturating_mul(120) / 100
            };
            let (mut account_no, mapped) = account_for(category, for_limit);
            if account_no == 7650 && origin != Origin::Austria {
                account_no = FOREIGN_SERVICE_ACCOUNT;
            }
            if ledger.account(account_no).is_err() {
                ledger.seed_chart().map_err(buch_err)?;
            }
            if account_no == TRAVEL_ACCOUNT && ledger.account(account_no).is_err() {
                ledger
                    .add_account(
                        TRAVEL_ACCOUNT,
                        "Reise- und Fahrtaufwand",
                        AccountKind::Expense,
                        Some(TaxKey::V10),
                    )
                    .map_err(buch_err)?;
            }
            let account = ledger.account(account_no).map_err(buch_err)?;
            let lower = category.to_lowercase();
            let flight = account_no == TRAVEL_ACCOUNT
                && (lower.contains("flight") || lower.contains("flug"));
            let (tax_key, tax_why) = if small_business || !deductible {
                no_input_tax(small_business, named, origin)?
            } else if let Some(t) = named {
                (t.key(), "as named")
            } else {
                choose_tax(
                    account_no,
                    account.default_tax_key,
                    origin,
                    (mapped, flight),
                )?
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
                buchcraft_store::Money::from_cents(gross_cents),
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
                "tax_key": tax_key.map(TaxKey::as_str),
                "tax": tax_key.map_or("no input tax", TaxKey::label),
                "tax_why": tax_why,
                "amount_note": "The amount entered is what was paid; lists and totals show the cost without deductible input tax.",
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
        assert_eq!(account_for("Travel insurance", 9_000), (7700, true));
        assert_eq!(account_for("Trailer rent", 9_000), (7400, true));
        assert_eq!(account_for("Rail", 9_000), (TRAVEL_ACCOUNT, true));
    }
}
