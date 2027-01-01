//! Timesheets: time per team member, optionally against a contract or client.
//!
//! Time is valued at the member's hourly rate. Billable, unbilled time of a
//! client is billed with `BillTime`: linked to the embedded crafts, SMBCraft
//! sends BillCraft one `timesheet.approved` per rate and BillCraft drafts the
//! invoice; otherwise SMBCraft makes one Draft invoice itself. The entries
//! then point at that invoice and can no longer be deleted. Per contract, the value
//! of the time logged is compared with the contract value ("used %"), which
//! is what the contract-budget workflow watches.
//!
//! Rates are team data, and so is what one person's time is worth. What the
//! time for a client or on a contract adds up to also shows to roles that see
//! invoices; hours show to every role with timesheet access.

use crate::auth::Permission;
use crate::model::{format_eur, Contract, TimeEntry};
use crate::{Command, SmbEngine, SmbError};
use chrono::NaiveDate;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use uuid::Uuid;

/// Longest single entry: one day.
pub const MAX_MINUTES: i64 = 24 * 60;

/// Parse a duration typed by a person: `1.5`, `1,5`, `1:30`, `90m`, `2h`,
/// `1h30m`, `1h 30` (hours unless marked as minutes). Returns minutes.
pub fn parse_duration(raw: &str) -> Option<i64> {
    let s = raw
        .trim()
        .to_ascii_lowercase()
        .replace(',', ".")
        .replace(' ', "");
    if s.is_empty() {
        return None;
    }
    let minutes = if let Some((h, m)) = s.split_once(':') {
        h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?
    } else if let Some(m) = s.strip_suffix("min").or_else(|| s.strip_suffix('m')) {
        if let Some((h, rest)) = m.split_once('h') {
            h.parse::<i64>().ok()? * 60 + rest.parse::<i64>().ok()?
        } else {
            m.parse::<i64>().ok()?
        }
    } else if let Some((h, rest)) = s.split_once('h') {
        let mins = if rest.is_empty() {
            0
        } else {
            rest.parse::<i64>().ok()?
        };
        (h.parse::<f64>().ok()? * 60.0).round() as i64 + mins
    } else {
        (s.parse::<f64>().ok()? * 60.0).round() as i64
    };
    (minutes > 0 && minutes <= MAX_MINUTES).then_some(minutes)
}

/// Minutes as hours with one decimal.
pub fn hours(minutes: i64) -> f64 {
    (minutes as f64 / 6.0).round() / 10.0
}

fn day(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

impl SmbEngine {
    fn rate_of(&self, member_id: &str) -> i64 {
        self.ws
            .members
            .iter()
            .find(|m| m.id == member_id)
            .map_or(0, |m| m.hourly_rate_cents)
    }

    /// Cost of an entry at the member's cost rate (the billing rate when no
    /// cost rate is set), in cents.
    pub fn time_cost_cents(&self, e: &TimeEntry) -> i64 {
        let rate = self
            .ws
            .members
            .iter()
            .find(|m| m.id == e.member_id)
            .map_or(0, |m| {
                if m.cost_rate_cents > 0 {
                    m.cost_rate_cents
                } else {
                    m.hourly_rate_cents
                }
            });
        (rate * e.minutes + 30) / 60
    }

    fn has_cost_rate(&self, member_id: &str) -> bool {
        self.ws
            .members
            .iter()
            .any(|m| m.id == member_id && m.cost_rate_cents > 0)
    }

    /// Whether the active role may see cost rates, profit and what one
    /// person's time is worth (team data: it gives away the hourly rate).
    pub fn sees_time_cost(&self) -> bool {
        self.role().has(Permission::ViewTeam)
    }

    /// Value of an entry at the member's hourly rate, in cents.
    pub fn time_value_cents(&self, e: &TimeEntry) -> i64 {
        (self.rate_of(&e.member_id) * e.minutes + 30) / 60
    }

    /// Whether the active role may see what the time for a client or on a
    /// contract adds up to.
    pub fn sees_time_money(&self) -> bool {
        self.role().has(Permission::ViewTeam) || self.role().has(Permission::ViewInvoices)
    }

    fn member_name(&self, id: &str) -> String {
        self.ws
            .members
            .iter()
            .find(|m| m.id == id)
            .map_or_else(|| id.to_string(), |m| m.name.clone())
    }

    fn client_label(&self, id: &str) -> String {
        self.ws.clients.iter().find(|c| c.id == id).map_or_else(
            || id.to_string(),
            |c| {
                if c.company.is_empty() {
                    c.name.clone()
                } else {
                    c.company.clone()
                }
            },
        )
    }

    fn entry_view(&self, e: &TimeEntry, contracts: &[Contract]) -> Value {
        let mut v = json!({
            "id": e.id, "member_id": e.member_id, "member": self.member_name(&e.member_id),
            "date": e.date, "minutes": e.minutes, "hours": hours(e.minutes),
            "contract_id": e.contract_id,
            "contract": contracts.iter().find(|c| c.id == e.contract_id && self.role().has(Permission::ViewContracts)).map(|c| c.title.clone()).unwrap_or_default(),
            "client_id": e.client_id,
            "client": if e.client_id.is_empty() || !self.role().has(Permission::ViewClients) { String::new() } else { self.client_label(&e.client_id) },
            "project": e.project, "note": e.note, "billable": e.billable, "invoice_id": crate::role_view::invoice_number(self.role(), &e.invoice_id),
        });
        if self.sees_time_cost() {
            v["value_cents"] = json!(self.time_value_cents(e));
            v["value"] = json!(format_eur(self.time_value_cents(e)));
        }
        v
    }

    /// Take the amounts out that the active role may not see. Workflows read
    /// these lists too, so this belongs here and not where they are shown.
    fn hide_amounts(&self, mut v: Value) -> Value {
        let Some(o) = v.as_object_mut() else {
            return v;
        };
        if !self.sees_time_money() {
            for k in [
                "value_cents",
                "value",
                "contract_value_cents",
                "contract_value",
            ] {
                o.remove(k);
            }
        }
        if !self.sees_time_cost() {
            for k in [
                "cost_cents",
                "cost",
                "profit_cents",
                "profit",
                "margin_pct",
                "time_margin_pct",
                "cost_estimated",
            ] {
                o.remove(k);
            }
        }
        v
    }

    /// Billable time not yet on an invoice, per client.
    pub fn unbilled_time(&self, until: Option<NaiveDate>) -> Vec<Value> {
        let mut by: BTreeMap<String, (i64, i64, usize, String)> = BTreeMap::new();
        for e in self.ws.time_entries.iter().filter(|e| {
            e.billable
                && e.invoice_id.is_empty()
                && !e.client_id.is_empty()
                && until.is_none_or(|u| day(&e.date).is_some_and(|d| d <= u))
        }) {
            let slot = by
                .entry(e.client_id.clone())
                .or_insert((0, 0, 0, e.date.clone()));
            slot.0 += e.minutes;
            slot.1 += self.time_value_cents(e);
            slot.2 += 1;
            if e.date < slot.3 {
                slot.3 = e.date.clone();
            }
        }
        by.into_iter()
            .map(|(cid, (min, cents, n, since))| {
                self.hide_amounts(json!({
                    "client_id": cid, "client_name": self.client_label(&cid),
                    "minutes": min, "hours": hours(min), "entries": n, "since": since,
                    "value_cents": cents, "value": format_eur(cents),
                }))
            })
            .collect()
    }

    /// Per contract with time logged: hours, time value and share of the
    /// contract value used.
    pub fn contract_budgets(&self) -> Vec<Value> {
        self.contracts_view()
            .iter()
            .filter_map(|c| {
                let entries: Vec<&TimeEntry> =
                    self.ws.time_entries.iter().filter(|e| e.contract_id == c.id).collect();
                if entries.is_empty() {
                    return None;
                }
                let minutes: i64 = entries.iter().map(|e| e.minutes).sum();
                let value: i64 = entries.iter().map(|e| self.time_value_cents(e)).sum();
                let cost: i64 = entries.iter().map(|e| self.time_cost_cents(e)).sum();
                let estimated = entries.iter().any(|e| !self.has_cost_rate(&e.member_id));
                let profit = c.value_cents - cost;
                let margin = if c.value_cents > 0 {
                    ((profit as f64 / c.value_cents as f64) * 1000.0).round() / 10.0
                } else {
                    0.0
                };
                let time_margin = if value > 0 {
                    (((value - cost) as f64 / value as f64) * 1000.0).round() / 10.0
                } else {
                    0.0
                };
                let used = if c.value_cents > 0 {
                    ((value as f64 / c.value_cents as f64) * 1000.0).round() / 10.0
                } else {
                    0.0
                };
                Some(self.hide_amounts(json!({
                    "contract_id": c.id, "title": c.title, "client_name": self.client_label(&c.client_id),
                    "status": c.status.label(), "minutes": minutes, "hours": hours(minutes),
                    "value_cents": value, "value": format_eur(value),
                    "contract_value_cents": c.value_cents, "contract_value": format_eur(c.value_cents),
                    "used_pct": used,
                    "cost_cents": cost, "cost": format_eur(cost),
                    "profit_cents": profit, "profit": format_eur(profit),
                    "margin_pct": margin, "time_margin_pct": time_margin, "cost_estimated": estimated,
                })))
            })
            .collect()
    }

    pub(crate) fn time_command(&mut self, cmd: Command) -> Result<Value, SmbError> {
        match cmd {
            Command::LogTime {
                id,
                member_id,
                date,
                minutes,
                contract_id,
                client_id,
                project,
                note,
                billable,
            } => {
                if !self.ws.members.iter().any(|m| m.id == member_id) {
                    return Err(SmbError::NotFound(format!("member:{member_id}")));
                }
                if minutes <= 0 || minutes > MAX_MINUTES {
                    return Err(SmbError::Validation(format!(
                        "Minutes must be between 1 and {MAX_MINUTES}"
                    )));
                }
                let today = self.today();
                let date = match date.filter(|d| !d.trim().is_empty()) {
                    Some(d) => {
                        let parsed = day(&d).ok_or_else(|| {
                            SmbError::Validation(format!("Date '{d}' is not YYYY-MM-DD"))
                        })?;
                        if parsed > today {
                            return Err(SmbError::Validation(
                                "Time cannot be logged for a future day".into(),
                            ));
                        }
                        parsed
                    }
                    None => today,
                };
                let contract_id = contract_id.unwrap_or_default().trim().to_string();
                let mut client = client_id.unwrap_or_default().trim().to_string();
                if !contract_id.is_empty() {
                    let contracts = self.contracts_view();
                    let c = contracts
                        .iter()
                        .find(|c| c.id == contract_id)
                        .ok_or_else(|| SmbError::NotFound(format!("contract:{contract_id}")))?;
                    if !client.is_empty() && client != c.client_id {
                        return Err(SmbError::Validation(format!(
                            "Contract {contract_id} belongs to {}, not {client}",
                            c.client_id
                        )));
                    }
                    client = c.client_id.clone();
                } else if !client.is_empty() && !self.ws.clients.iter().any(|c| c.id == client) {
                    return Err(SmbError::NotFound(format!("client:{client}")));
                }
                let billable = billable.unwrap_or(!client.is_empty());
                if billable && client.is_empty() {
                    return Err(SmbError::Validation(
                        "Billable time needs a client or a contract".into(),
                    ));
                }
                let entry = TimeEntry {
                    id: id.unwrap_or_else(|| {
                        format!("tim_{}", &Uuid::new_v4().simple().to_string()[..8])
                    }),
                    member_id,
                    date: date.format("%Y-%m-%d").to_string(),
                    minutes,
                    contract_id,
                    client_id: client,
                    project: project.unwrap_or_default().trim().to_string(),
                    note: note.unwrap_or_default().trim().to_string(),
                    billable,
                    invoice_id: String::new(),
                };
                if self.ws.time_entries.iter().any(|e| e.id == entry.id) {
                    return Err(SmbError::Validation(format!(
                        "Time entry {} exists",
                        entry.id
                    )));
                }
                self.snapshot_for_undo();
                let view = self.entry_view(&entry, &self.contracts_view());
                self.ws.time_entries.push(entry);
                Ok(json!({ "entry": view }))
            }
            Command::DeleteTimeEntry { id } => {
                let i = self
                    .ws
                    .time_entries
                    .iter()
                    .position(|e| e.id == id)
                    .ok_or_else(|| SmbError::NotFound(format!("time:{id}")))?;
                if !self.ws.time_entries[i].invoice_id.is_empty() {
                    return Err(SmbError::Validation(format!(
                        "Time entry {id} is billed on {}; it stays",
                        crate::role_view::invoice_number(
                            self.role(),
                            &self.ws.time_entries[i].invoice_id
                        )
                    )));
                }
                self.snapshot_for_undo();
                self.ws.time_entries.remove(i);
                Ok(json!({ "deleted": id }))
            }
            Command::ListTimeEntries {
                member_id,
                from,
                to,
                unbilled_only,
            } => {
                let from = from.as_deref().and_then(day);
                let to = to.as_deref().and_then(day);
                let mut list: Vec<&TimeEntry> = self
                    .ws
                    .time_entries
                    .iter()
                    .filter(|e| member_id.as_deref().is_none_or(|m| e.member_id == m))
                    .filter(|e| {
                        let d = day(&e.date);
                        from.is_none_or(|f| d.is_some_and(|d| d >= f))
                            && to.is_none_or(|t| d.is_some_and(|d| d <= t))
                    })
                    .filter(|e| !unbilled_only || (e.billable && e.invoice_id.is_empty()))
                    .collect();
                list.sort_by(|a, b| b.date.cmp(&a.date).then(b.id.cmp(&a.id)));
                let minutes: i64 = list.iter().map(|e| e.minutes).sum();
                let contracts = self.contracts_view();
                let mut out = json!({
                    "entries": list.iter().map(|e| self.entry_view(e, &contracts)).collect::<Vec<_>>(),
                    "minutes": minutes, "hours": hours(minutes),
                });
                if self.sees_time_cost() {
                    let cents: i64 = list.iter().map(|e| self.time_value_cents(e)).sum();
                    out["value_cents"] = json!(cents);
                    out["value"] = json!(format_eur(cents));
                }
                Ok(out)
            }
            Command::TimeSummary { from, to } => {
                let cost_visible = self.sees_time_cost();
                let from = from.as_deref().and_then(day);
                let to = to.as_deref().and_then(day);
                let in_range = |e: &&TimeEntry| {
                    let d = day(&e.date);
                    from.is_none_or(|f| d.is_some_and(|d| d >= f))
                        && to.is_none_or(|t| d.is_some_and(|d| d <= t))
                };
                let members: Vec<Value> = self
                    .ws
                    .members
                    .iter()
                    .map(|m| {
                        let mine: Vec<&TimeEntry> = self
                            .ws
                            .time_entries
                            .iter()
                            .filter(|e| e.member_id == m.id)
                            .filter(in_range)
                            .collect();
                        let min: i64 = mine.iter().map(|e| e.minutes).sum();
                        let bill: i64 = mine.iter().filter(|e| e.billable).map(|e| e.minutes).sum();
                        let mut v = json!({
                            "member_id": m.id, "name": m.name, "minutes": min, "hours": hours(min),
                            "billable_hours": hours(bill),
                            "billable_pct": if min > 0 { (bill * 100 + min / 2) / min } else { 0 },
                        });
                        if cost_visible {
                            let cents: i64 = mine.iter().map(|e| self.time_value_cents(e)).sum();
                            v["value_cents"] = json!(cents);
                        }
                        v
                    })
                    .collect();
                let contracts: Vec<Value> = if self.role().has(Permission::ViewContracts) {
                    self.contract_budgets()
                } else {
                    Vec::new()
                };
                let unbilled: Vec<Value> = if self.role().has(Permission::ViewClients) {
                    self.unbilled_time(None)
                } else {
                    Vec::new()
                };
                Ok(json!({ "members": members, "contracts": contracts, "unbilled": unbilled }))
            }
            Command::BillTime { client_id, until } => {
                if !self.role().has(Permission::ViewTime) {
                    return Err(SmbError::Forbidden(format!(
                        "Role '{}' cannot read timesheets",
                        self.role().label()
                    )));
                }
                let until = match until.filter(|u| !u.trim().is_empty()) {
                    Some(u) => day(&u).ok_or_else(|| {
                        SmbError::Validation(format!("Date '{u}' is not YYYY-MM-DD"))
                    })?,
                    None => self.today(),
                };
                let picked: Vec<usize> = self
                    .ws
                    .time_entries
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| {
                        e.billable
                            && e.invoice_id.is_empty()
                            && e.client_id == client_id
                            && day(&e.date).is_some_and(|d| d <= until)
                    })
                    .map(|(i, _)| i)
                    .collect();
                if picked.is_empty() {
                    return Err(SmbError::Validation(format!(
                        "No unbilled time for {client_id} up to {until}"
                    )));
                }
                let minutes: i64 = picked
                    .iter()
                    .map(|i| self.ws.time_entries[*i].minutes)
                    .sum();
                let amount: i64 = picked
                    .iter()
                    .map(|i| self.time_value_cents(&self.ws.time_entries[*i]))
                    .sum();
                if amount <= 0 {
                    return Err(SmbError::Validation(
                        "That time has no value: set hourly rates on the team members first".into(),
                    ));
                }
                let first = picked
                    .iter()
                    .map(|i| self.ws.time_entries[*i].date.clone())
                    .min()
                    .unwrap_or_default();
                let last = picked
                    .iter()
                    .map(|i| self.ws.time_entries[*i].date.clone())
                    .max()
                    .unwrap_or_default();
                if let Some(root) = self.book_links().map(|l| l.bus_root.clone()) {
                    return self
                        .bill_time_in_billcraft(&root, &client_id, &picked, minutes, amount);
                }
                let res = self.execute(Command::AddInvoice {
                    id: None,
                    client_id,
                    title: format!("Time {first} to {last} ({:.1} h)", hours(minutes)),
                    amount_cents: amount,
                    due_date: None,
                    tax: None,
                    net: None,
                })?;
                let inv_id = res["invoice"]["id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                for i in &picked {
                    self.ws.time_entries[*i].invoice_id = inv_id.clone();
                }
                Ok(
                    json!({ "invoice": res["invoice"], "entries": picked.len(), "hours": hours(minutes) }),
                )
            }
            other => Err(SmbError::Validation(format!(
                "{other:?} is not a timesheet command"
            ))),
        }
    }

    /// Sends BillCraft one `timesheet.approved` per member rate. BillCraft
    /// adds each as a line to its draft `INV-TS-<client>-<yyyymmdd>`, so the
    /// entries are locked to that id. Time of members without a rate stays
    /// unbilled. Not undoable: the events are already on their way.
    fn bill_time_in_billcraft(
        &mut self,
        root: &std::path::Path,
        client_id: &str,
        picked: &[usize],
        minutes: i64,
        amount: i64,
    ) -> Result<Value, SmbError> {
        let client = self
            .ws
            .clients
            .iter()
            .find(|c| c.id == client_id)
            .map(|c| {
                if c.company.trim().is_empty() {
                    c.name.clone()
                } else {
                    c.company.clone()
                }
            })
            .ok_or_else(|| SmbError::NotFound(format!("client:{client_id}")))?;
        let mut by_rate: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
        for i in picked {
            let rate = self.rate_of(&self.ws.time_entries[*i].member_id);
            if rate > 0 {
                by_rate.entry(rate).or_default().push(*i);
            }
        }
        let invoice_id = format!("INV-TS-{client}-{}", self.today().format("%Y%m%d"));
        // BillCraft assumes 20 % when no rate comes along.
        let vat_pct = self.is_small_business()?.then_some(0);
        let mut events = Vec::new();
        let mut billed = Vec::new();
        for (rate, entries) in by_rate {
            let mins: i64 = entries
                .iter()
                .map(|i| self.ws.time_entries[*i].minutes)
                .sum();
            let first = entries
                .iter()
                .map(|i| self.ws.time_entries[*i].date.clone())
                .min()
                .unwrap_or_default();
            let last = entries
                .iter()
                .map(|i| self.ws.time_entries[*i].date.clone())
                .max()
                .unwrap_or_default();
            self.forget_history();
            let ev = self.bus_send(
                root,
                "billcraft",
                "timesheet.approved",
                json!({
                    "project": client, "hours": hours(mins), "rate_cents": rate,
                    "client_id": client_id, "from": first, "to": last, "entries": entries.len(),
                    "vat_pct": vat_pct,
                }),
            )?;
            let mut sent = json!({ "event": ev.id, "hours": hours(mins) });
            if self.sees_time_cost() {
                sent["rate_cents"] = json!(rate);
            }
            events.push(sent);
            billed.extend(entries);
        }
        for i in &billed {
            self.ws.time_entries[*i].invoice_id = invoice_id.clone();
        }
        Ok(json!({
            "invoice": {
                "id": invoice_id, "client_id": client_id, "amount_cents": amount,
                "status": "sent to BillCraft",
            },
            "entries": billed.len(),
            "unbilled_without_rate": picked.len() - billed.len(),
            "hours": hours(minutes),
            "events": events,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::Role;
    use crate::dispatch;

    fn log(
        e: &mut SmbEngine,
        member: &str,
        minutes: i64,
        contract: Option<&str>,
        date: Option<&str>,
    ) -> Value {
        dispatch(
            e,
            Command::LogTime {
                id: None,
                member_id: member.into(),
                date: date.map(str::to_string),
                minutes,
                contract_id: contract.map(str::to_string),
                client_id: None,
                project: None,
                note: Some("work".into()),
                billable: None,
            },
        )
    }

    #[test]
    fn durations_parse_the_ways_people_type_them() {
        for (raw, want) in [
            ("1.5", Some(90)),
            ("1,5", Some(90)),
            ("1:30", Some(90)),
            ("90m", Some(90)),
            ("2h", Some(120)),
            ("1h30m", Some(90)),
            ("1h 30", Some(90)),
            ("45min", Some(45)),
            ("0", None),
            ("25h", None),
            ("abc", None),
            ("", None),
        ] {
            assert_eq!(parse_duration(raw), want, "{raw}");
        }
    }

    #[test]
    fn logging_checks_member_contract_date_and_billability() {
        let mut e = SmbEngine::new_with_demo();
        e.set_today(day("2026-11-24"));
        let ok = log(&mut e, "mem_steve", 90, Some("ctr_001"), Some("2026-11-24"));
        assert_eq!(ok["ok"], true, "{ok}");
        assert_eq!(ok["data"]["entry"]["client_id"], "cli_tuw");
        assert_eq!(ok["data"]["entry"]["billable"], true);
        assert_eq!(ok["data"]["entry"]["value_cents"], 18_000);
        assert_eq!(log(&mut e, "mem_nobody", 30, None, None)["ok"], false);
        assert_eq!(log(&mut e, "mem_steve", 0, None, None)["ok"], false);
        assert_eq!(
            log(&mut e, "mem_steve", 30, Some("ctr_x"), None)["ok"],
            false
        );
        assert_eq!(
            log(&mut e, "mem_steve", 30, None, Some("2026-11-25"))["ok"],
            false,
            "no future time"
        );
        let internal = log(&mut e, "mem_steve", 30, None, None);
        assert_eq!(
            internal["data"]["entry"]["billable"], false,
            "no client, not billable"
        );
    }

    #[test]
    fn billing_turns_unbilled_time_into_one_draft_and_locks_the_entries() {
        let mut e = SmbEngine::new_with_demo();
        e.set_today(day("2026-11-24"));
        let before = e.unbilled_time(None);
        let story = before
            .iter()
            .find(|c| c["client_id"] == "cli_storytold")
            .cloned()
            .unwrap_or_default();
        assert!(
            story["minutes"].as_i64().unwrap_or(0) > 0,
            "demo has unbilled time"
        );
        e.set_role(Role::Finance);
        let res = dispatch(
            &mut e,
            Command::BillTime {
                client_id: "cli_storytold".into(),
                until: None,
            },
        );
        assert_eq!(res["ok"], true, "{res}");
        assert_eq!(res["data"]["invoice"]["status"], "draft");
        assert_eq!(res["data"]["invoice"]["amount_cents"], story["value_cents"]);
        let inv = res["data"]["invoice"]["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let locked =
            e.ws.time_entries
                .iter()
                .find(|t| t.invoice_id == inv)
                .map(|t| t.id.clone())
                .unwrap_or_default();
        assert!(!locked.is_empty());
        e.set_role(Role::Ops);
        assert_eq!(
            dispatch(&mut e, Command::DeleteTimeEntry { id: locked })["ok"],
            false,
            "billed time stays"
        );
        e.set_role(Role::Finance);
        assert_eq!(
            dispatch(
                &mut e,
                Command::BillTime {
                    client_id: "cli_storytold".into(),
                    until: None
                }
            )["ok"],
            false,
            "nothing left"
        );
        assert!(e
            .unbilled_time(None)
            .iter()
            .all(|c| c["client_id"] != "cli_storytold"));
    }

    /// Hours and an amount for one person are that person's hourly rate.
    #[test]
    fn amounts_per_person_are_for_roles_that_see_the_team() {
        let mut e = SmbEngine::new_with_demo();
        for role in Role::all() {
            if !role.has(Permission::ViewTime) {
                continue;
            }
            e.set_role(*role);
            let list = dispatch(
                &mut e,
                Command::ListTimeEntries {
                    member_id: Some("mem_steve".into()),
                    from: None,
                    to: None,
                    unbilled_only: false,
                },
            );
            let summary = dispatch(
                &mut e,
                Command::TimeSummary {
                    from: None,
                    to: None,
                },
            );
            let team = role.has(Permission::ViewTeam);
            let has = |v: &Value| v.get("value_cents").is_some();
            assert_eq!(has(&list["data"]["entries"][0]), team, "{}", role.label());
            assert_eq!(has(&list["data"]), team, "{}", role.label());
            assert_eq!(
                has(&summary["data"]["members"][0]),
                team,
                "{}",
                role.label()
            );
            if role.has(Permission::ViewInvoices) {
                let client = &summary["data"]["unbilled"][0];
                assert!(has(client), "what a client owes stays visible: {client}");
            }
        }
    }

    #[test]
    fn budgets_compare_time_value_with_contract_value_and_money_follows_the_role() {
        let mut e = SmbEngine::new_with_demo();
        e.set_today(day("2026-11-24"));
        let b = e.contract_budgets();
        let c1 = b
            .iter()
            .find(|c| c["contract_id"] == "ctr_001")
            .cloned()
            .unwrap_or_default();
        let expect = c1["value_cents"].as_f64().unwrap_or(0.0)
            / c1["contract_value_cents"].as_f64().unwrap_or(1.0)
            * 100.0;
        assert!((c1["used_pct"].as_f64().unwrap_or(-1.0) - expect).abs() < 0.1);
        e.set_role(Role::Ops);
        let s = dispatch(
            &mut e,
            Command::TimeSummary {
                from: None,
                to: None,
            },
        );
        assert_eq!(s["ok"], true);
        assert!(
            s["data"]["members"][0].get("value_cents").is_none(),
            "Ops sees hours, not rates"
        );
        assert!(s["data"]["contracts"][0].get("used_pct").is_some());
        assert!(
            s["data"]["contracts"][0].get("profit_cents").is_none(),
            "cost rates are team data"
        );
        e.set_role(Role::Viewer);
        assert_eq!(
            dispatch(
                &mut e,
                Command::TimeSummary {
                    from: None,
                    to: None
                }
            )["ok"],
            false
        );
    }

    #[test]
    fn profit_uses_cost_rates_and_flags_estimates() {
        let mut e = SmbEngine::new_with_demo();
        let b = e.contract_budgets();
        let c1 = b
            .iter()
            .find(|c| c["contract_id"] == "ctr_001")
            .cloned()
            .unwrap_or_default();
        let cost: i64 =
            e.ws.time_entries
                .iter()
                .filter(|t| t.contract_id == "ctr_001")
                .map(|t| {
                    let r =
                        e.ws.members
                            .iter()
                            .find(|m| m.id == t.member_id)
                            .map_or(0, |m| m.cost_rate_cents);
                    (r * t.minutes + 30) / 60
                })
                .sum();
        assert_eq!(c1["cost_cents"], cost);
        assert_eq!(
            c1["profit_cents"].as_i64(),
            c1["contract_value_cents"].as_i64().map(|v| v - cost)
        );
        assert_eq!(c1["cost_estimated"], false);
        dispatch(
            &mut e,
            Command::UpdateMember {
                id: "mem_steve".into(),
                role: None,
                department: None,
                email: None,
                hourly_rate_cents: None,
                cost_rate_cents: Some(0),
                rbac_role: None,
                notes: None,
            },
        );
        let c1 = e
            .contract_budgets()
            .into_iter()
            .find(|c| c["contract_id"] == "ctr_001")
            .unwrap_or_default();
        assert_eq!(
            c1["cost_estimated"], true,
            "a member without a cost rate makes it an estimate"
        );
    }

    #[test]
    fn time_entries_survive_a_save_and_load() -> Result<(), String> {
        let path =
            std::env::temp_dir().join(format!("smbcraft_time_{}.db", Uuid::new_v4().simple()));
        let mut e = SmbEngine::new_with_demo();
        log(&mut e, "mem_sandra", 75, Some("ctr_002"), None);
        e.save_db(&path).map_err(|x| x.to_string())?;
        let back = SmbEngine::open_or_seed(&path).map_err(|x| x.to_string())?;
        let _ = std::fs::remove_file(&path);
        assert_eq!(back.ws.time_entries, e.ws.time_entries);
        Ok(())
    }
}
