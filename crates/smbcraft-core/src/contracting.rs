//! Contracts when SMBCraft is linked to the embedded ContractCraft.
//!
//! ContractCraft is then the contract system: SMBCraft drafts contracts in
//! ContractCraft's store on `contractcraft.db` and reads them back in
//! SMBCraft's contract shape, so the summary, cockpit, insights, exports,
//! timesheets, assistant and workflows all see ContractCraft's contracts.
//!
//! - A new contract is a ContractCraft **draft** (numbered `C-<year>-<n>`)
//!   with a short placeholder text, the client as counterparty, the value as
//!   annual value and a fixed term from today to the renewal date. Review,
//!   sealing and execution happen in ContractCraft; SMBCraft never seals or
//!   executes behind the reviewer's back. Executing there sends
//!   `contract.executed` to GainCraft, as ContractCraft always does.
//! - Statuses map to SMBCraft's: draft, under review and pending signature to
//!   Draft; executed to Active; terminated and expired to Completed.
//!   Cancelled contracts are left out.
//! - The renewal date is ContractCraft's current term end (its own deadline
//!   rules, auto-renewal included); empty when there are no terms or a fixed
//!   term has ended.
//! - The client is the SMBCraft client whose company (or name) matches the
//!   counterparty; empty when none does.
//! - Completing moves an executed contract to expired. Draft-side contracts
//!   are refused: finish or cancel them in ContractCraft. Changes are not
//!   undoable from SMBCraft.
//!
//! Unlinked (headless demo, tests) SMBCraft keeps using its own contracts.

use crate::model::{Contract, ContractStatus};
use crate::{fleet, SmbEngine, SmbError};
use chrono::{Months, NaiveDate};
use contractcraft_core::next_deadline;
use contractcraft_store::{
    Contract as CtcContract, ContractError, Contracts, NewContract, Status, Terms,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Actor recorded in ContractCraft's transition history.
pub const ACTOR: &str = "smbcraft";

fn status_of(s: Status) -> Option<ContractStatus> {
    match s {
        Status::Draft | Status::UnderReview | Status::PendingSignature => {
            Some(ContractStatus::Draft)
        }
        Status::Executed => Some(ContractStatus::Active),
        Status::Terminated | Status::Expired => Some(ContractStatus::Completed),
        Status::Cancelled => None,
    }
}

fn ctc_err(e: ContractError) -> SmbError {
    match e {
        ContractError::NotFound(t) => SmbError::NotFound(t),
        other => SmbError::Validation(format!("ContractCraft: {other}")),
    }
}

/// Fewest whole months from `start` whose fixed term (ending the day before
/// `start + months`) still covers `end`.
fn months_covering(start: NaiveDate, end: NaiveDate) -> Option<i64> {
    (1..=1200u32).find_map(|m| {
        let last = start.checked_add_months(Months::new(m))?.pred_opt()?;
        (last >= end).then_some(i64::from(m))
    })
}

impl SmbEngine {
    /// ContractCraft's store on the linked `contractcraft.db` (created when it
    /// is not there yet, as ContractCraft does); `None` when not linked.
    fn contract_store(&self) -> Option<Result<Contracts, SmbError>> {
        let links = self.links.as_ref()?;
        let path =
            fleet::craft_db_path(links.db_dir.as_deref(), "contractcraft", "contractcraft.db");
        Some((|| {
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir).map_err(|e| SmbError::Io(e.to_string()))?;
            }
            Contracts::open(&path).map_err(ctc_err)
        })())
    }

    fn client_display_name(&self, client_id: &str) -> Option<String> {
        self.ws.clients.iter().find(|c| c.id == client_id).map(|c| {
            if c.company.trim().is_empty() {
                c.name.clone()
            } else {
                c.company.clone()
            }
        })
    }

    fn client_for_counterparty(&self, counterparty: &str) -> String {
        let want = counterparty.trim().to_lowercase();
        self.ws
            .clients
            .iter()
            .find(|c| {
                c.company.trim().to_lowercase() == want || c.name.trim().to_lowercase() == want
            })
            .map(|c| c.id.clone())
            .unwrap_or_default()
    }

    fn contract_of(&self, c: &CtcContract, today: NaiveDate) -> Option<Contract> {
        let status = status_of(c.status)?;
        let renewal_date = next_deadline(c, today)
            .ok()
            .flatten()
            .and_then(|d| d["term_end"].as_str().map(str::to_string))
            .unwrap_or_default();
        Some(Contract {
            id: c.number.clone(),
            client_id: self.client_for_counterparty(&c.counterparty),
            title: c.title.clone(),
            value_cents: c.terms.annual_value_cents.unwrap_or(0),
            currency: "EUR".into(),
            status,
            renewal_date,
        })
    }

    /// The contracts everything reads: SMBCraft's own, or ContractCraft's in
    /// SMBCraft's shape when linked (cancelled left out).
    /// Empty when ContractCraft cannot be read; [`Self::unreadable_crafts`]
    /// says so.
    pub fn contracts_view(&self) -> Vec<Contract> {
        self.read_contracts().unwrap_or_default()
    }

    pub(crate) fn read_contracts(&self) -> Result<Vec<Contract>, SmbError> {
        let Some(links) = self.links.as_ref() else {
            return Ok(self.ws.contracts.clone());
        };
        let path =
            fleet::craft_db_path(links.db_dir.as_deref(), "contractcraft", "contractcraft.db");
        let fail = |why: String| fleet::unreadable("ContractCraft", &path, why);
        if !path.try_exists().map_err(|e| fail(e.to_string()))? {
            return Ok(Vec::new());
        }
        let today = self.today();
        Ok(Contracts::open(&path)
            .and_then(|store| store.contracts(None, None))
            .map_err(|e| fail(e.to_string()))?
            .iter()
            .filter_map(|c| self.contract_of(c, today))
            .collect())
    }

    /// A ContractCraft draft for an SMBCraft client. `None` when not linked.
    pub(crate) fn ctc_add_contract(
        &self,
        id: Option<&str>,
        client_id: &str,
        title: &str,
        value_cents: i64,
        renewal_date: Option<&str>,
    ) -> Option<Result<Value, SmbError>> {
        let store = match self.contract_store()? {
            Ok(s) => s,
            Err(e) => return Some(Err(e)),
        };
        Some((|| {
            if id.is_some_and(|i| !i.trim().is_empty()) {
                return Err(SmbError::Validation(
                    "ContractCraft numbers contracts itself (C-<year>-<n>); leave the id empty"
                        .into(),
                ));
            }
            let counterparty = self
                .client_display_name(client_id)
                .ok_or_else(|| SmbError::NotFound(format!("client:{client_id}")))?;
            let today = self.today();
            let end = match renewal_date.map(str::trim).filter(|d| !d.is_empty()) {
                Some(d) => {
                    let end = NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| {
                        SmbError::Validation(format!("Renewal date '{d}' is not YYYY-MM-DD"))
                    })?;
                    if end <= today {
                        return Err(SmbError::Validation(format!(
                            "Renewal date {d} is not in the future"
                        )));
                    }
                    Some(end)
                }
                None => None,
            };
            let body = format!(
                "# {title}\n\nCounterparty: {counterparty}\nAnnual value: EUR {}.{:02}\n{}\n\nDrafted in SMBCraft. Replace this text with the agreed contract in ContractCraft before review.\n",
                value_cents / 100,
                value_cents % 100,
                end.map(|e| format!("Term: {today} to {e}"))
                    .unwrap_or_else(|| "Term: not set".into()),
            );
            let c = store
                .create(
                    &NewContract {
                        title: title.to_string(),
                        counterparty,
                        template: None,
                        values: BTreeMap::new(),
                        body,
                    },
                    ACTOR,
                    today,
                )
                .map_err(ctc_err)?;
            let initial_months = match end {
                Some(e) => Some(months_covering(today, e).ok_or_else(|| {
                    SmbError::Validation("Renewal date is more than 100 years away".into())
                })?),
                None => None,
            };
            let c = store
                .set_terms(
                    &c.number,
                    &Terms {
                        start: end.map(|_| today),
                        initial_months,
                        renewal_months: 0,
                        notice_months: 0,
                        annual_value_cents: Some(value_cents),
                    },
                )
                .map_err(ctc_err)?;
            Ok(json!({
                "contract": self.contract_of(&c, today),
                "contractcraft_status": c.status.as_str(),
                "in": "contractcraft",
                "note": "draft: review, seal and execute it in ContractCraft",
            }))
        })())
    }

    /// Complete an executed ContractCraft contract (it expires). `None` when
    /// not linked.
    pub(crate) fn ctc_complete_contract(&self, id: &str) -> Option<Result<Value, SmbError>> {
        let store = match self.contract_store()? {
            Ok(s) => s,
            Err(e) => return Some(Err(e)),
        };
        Some((|| {
            let c = store.contract(id).map_err(ctc_err)?;
            if c.status != Status::Executed {
                return Err(SmbError::Validation(format!(
                    "{} is {} in ContractCraft; only an executed contract can be completed. Finish or cancel it in ContractCraft",
                    c.number,
                    c.status.as_str()
                )));
            }
            let c = store
                .transition(&c.number, Status::Expired, ACTOR, "completed in SMBCraft")
                .map_err(ctc_err)?;
            Ok(json!({
                "contract": self.contract_of(&c, self.today()),
                "contractcraft_status": c.status.as_str(),
                "in": "contractcraft",
            }))
        })())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn term_covers_the_renewal_date_without_a_spare_month() -> Result<(), String> {
        let start = NaiveDate::from_ymd_opt(2026, 12, 1).ok_or("date")?;
        let end = NaiveDate::from_ymd_opt(2027, 12, 31).ok_or("date")?;
        let m = months_covering(start, end).ok_or("no term")?;
        let last = |m: i64| {
            start
                .checked_add_months(Months::new(u32::try_from(m).unwrap_or(0)))
                .and_then(|d| d.pred_opt())
        };
        assert!(last(m).is_some_and(|d| d >= end));
        assert!(last(m - 1).is_some_and(|d| d < end));
        Ok(())
    }
}
