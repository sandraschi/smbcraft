//! Reads ShopCraft's events from the craft-biz file bus.
//!
//! This is a small reimplementation of the bus protocol in
//! `craft-biz/src/bus.rs` (kept compatible by the tests below), so SMBCraft
//! needs no dependency outside storytold/craft-libs:
//!
//! ```text
//! <root>/<app>/inbox/<id>.json    waiting events
//! <root>/<app>/done/<id>.json     acknowledged
//! <root>/<app>/failed/<id>.json   rejected, with "error" added
//! ```
//!
//! SMBCraft bundles BillCraft and StockCraft, so it reads the `billcraft` and
//! `stockcraft` inboxes. It leaves `buchcraft` (the ledger craft) alone:
//! ShopCraft sends it copies of the same orders.
//!
//! What an event does:
//! - `order.paid`, `ticket.issued`, `amazon.invoice_requested`: added to one
//!   paid "sales" invoice per shop and day (client "Shop sales").
//! - `b2b.invoice_due`: its own Sent invoice for the business account.
//! - `ticket.refunded`: a task to book the refund (the event has no amount).
//! - `channel.sale_committed`: stock goes down by SKU.
//! - `rental.booked`, `ticket.checked_in`, `sub.mandate_created`,
//!   `b2b.order_submitted`, `channel.stock_reserved`: acknowledged, no change.
//! - anything else: rejected with a reason, so the sender can see it.
//!
//! Every applied event also starts the workflows listening for its kind, and
//! a product that ends at 5 or fewer starts `stock.low` workflows.

use crate::auth::Permission;
use crate::model::{format_eur, Client, Invoice, InvoiceStatus, TaskItem, TaskPriority};
use crate::{SmbEngine, SmbError};
use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// Largest event file read, as in craft-biz.
pub const MAX_EVENT_BYTES: u64 = 256 * 1024;
/// The inboxes SMBCraft reads, and the permission each needs.
pub const INBOXES: &[(&str, Permission)] = &[
    ("billcraft", Permission::EditInvoices),
    ("stockcraft", Permission::EditCatalog),
];
/// Client that daily shop sales are booked to.
pub const SHOP_CLIENT: &str = "cli_shop_sales";
/// Imported events remembered (to skip duplicates and show history).
pub const MAX_RECORDS: usize = 500;
/// Stock at or below this starts `stock.low` workflows.
pub const LOW_STOCK: i64 = 5;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusEvent {
    pub id: String,
    pub kind: String,
    pub source: String,
    pub target: String,
    pub created: String,
    pub payload: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportRecord {
    pub id: String,
    pub inbox: String,
    pub kind: String,
    pub source: String,
    /// applied, ignored or rejected
    pub outcome: String,
    pub note: String,
    pub at: String,
}

/// `CRAFT_BIZ_BUS`, else `%LOCALAPPDATA%\craft-biz\bus`, else `./craft-biz-bus`
/// (the same order as craft-biz).
pub fn default_root() -> PathBuf {
    if let Ok(p) = std::env::var("CRAFT_BIZ_BUS") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    if let Ok(p) = std::env::var("LOCALAPPDATA") {
        if !p.trim().is_empty() {
            return Path::new(&p).join("craft-biz").join("bus");
        }
    }
    PathBuf::from("craft-biz-bus")
}

fn valid_id(s: &str) -> bool {
    s.len() == 36 && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

fn io(e: impl std::fmt::Display) -> SmbError {
    SmbError::Io(e.to_string())
}

fn write_atomic(dir: &Path, id: &str, bytes: &[u8]) -> Result<(), SmbError> {
    let tmp = dir.join(format!(".{id}.tmp"));
    fs::write(&tmp, bytes).map_err(io)?;
    fs::rename(&tmp, dir.join(format!("{id}.json"))).map_err(io)
}

/// Waiting events of one inbox, oldest first. With `quarantine`, unreadable
/// files move to `failed/` as craft-biz does; without it they are skipped.
pub fn pending(root: &Path, inbox: &str, quarantine: bool) -> Result<Vec<BusEvent>, SmbError> {
    let dir = root.join(inbox).join("inbox");
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut names: Vec<String> = fs::read_dir(&dir)
        .map_err(io)?
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".json") && !n.starts_with('.'))
        .collect();
    names.sort();
    let mut out = Vec::new();
    for name in names {
        let path = dir.join(&name);
        let parsed = fs::metadata(&path)
            .ok()
            .filter(|m| m.len() <= MAX_EVENT_BYTES)
            .and_then(|_| fs::read(&path).ok())
            .and_then(|b| serde_json::from_slice::<BusEvent>(&b).ok())
            .filter(|ev| valid_id(&ev.id) && format!("{}.json", ev.id) == name);
        match parsed {
            Some(ev) => out.push(ev),
            None if quarantine => {
                let failed = root.join(inbox).join("failed");
                fs::create_dir_all(&failed).map_err(io)?;
                fs::rename(&path, failed.join(&name)).map_err(io)?;
            }
            None => {}
        }
    }
    Ok(out)
}

fn ack(root: &Path, inbox: &str, id: &str) -> Result<(), SmbError> {
    let done = root.join(inbox).join("done");
    fs::create_dir_all(&done).map_err(io)?;
    fs::rename(
        root.join(inbox).join("inbox").join(format!("{id}.json")),
        done.join(format!("{id}.json")),
    )
    .map_err(io)
}

fn reject(root: &Path, inbox: &str, ev: &BusEvent, reason: &str) -> Result<(), SmbError> {
    let mut ev = ev.clone();
    ev.error = Some(reason.chars().take(2000).collect());
    let failed = root.join(inbox).join("failed");
    fs::create_dir_all(&failed).map_err(io)?;
    let bytes = serde_json::to_vec_pretty(&ev).map_err(io)?;
    write_atomic(&failed, &ev.id, &bytes)?;
    fs::remove_file(
        root.join(inbox)
            .join("inbox")
            .join(format!("{}.json", ev.id)),
    )
    .map_err(io)
}

/// What one event will do, before anything happens.
enum Effect {
    Sale {
        cents: i64,
        reference: String,
    },
    B2bInvoice {
        account: String,
        reference: String,
        cents: i64,
    },
    RefundTask {
        reference: String,
    },
    Stock {
        lines: Vec<(String, i64)>,
        reference: String,
    },
    Ignore(&'static str),
    Reject(String),
}

fn cents(p: &Value, keys: &[&str]) -> Option<i64> {
    keys.iter().find_map(|k| p.get(*k).and_then(Value::as_i64))
}

fn text(p: &Value, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|k| {
            p.get(*k).and_then(|v| {
                v.as_str()
                    .map(str::to_string)
                    .or_else(|| v.as_i64().map(|n| n.to_string()))
            })
        })
        .unwrap_or_default()
}

fn effect(inbox: &str, ev: &BusEvent) -> Effect {
    let p = &ev.payload;
    let reference = text(
        p,
        &[
            "order_no",
            "order_number",
            "booking_number",
            "sub_number",
            "amazon_order_id",
            "ticket_code",
            "code",
        ],
    );
    match (inbox, ev.kind.as_str()) {
        ("billcraft", "order.paid" | "ticket.issued" | "amazon.invoice_requested") => {
            match cents(
                p,
                &[
                    "total_cents",
                    "amount_cents",
                    "total_fee_cents",
                    "gross_cents",
                ],
            ) {
                Some(c) if c > 0 => Effect::Sale {
                    cents: c,
                    reference,
                },
                Some(_) => Effect::Ignore("zero amount"),
                None => Effect::Reject(format!("{} has no amount (total_cents)", ev.kind)),
            }
        }
        ("billcraft", "b2b.invoice_due") => match cents(p, &["total_cents"]) {
            Some(c) if c > 0 => Effect::B2bInvoice {
                account: text(p, &["account_code"]),
                reference,
                cents: c,
            },
            _ => Effect::Reject("b2b.invoice_due has no total_cents".into()),
        },
        ("billcraft", "ticket.refunded") => Effect::RefundTask { reference },
        (
            "billcraft",
            "rental.booked" | "ticket.checked_in" | "sub.mandate_created" | "b2b.order_submitted",
        ) => Effect::Ignore("informational"),
        ("stockcraft", "channel.sale_committed") => {
            let mut lines = Vec::new();
            for key in ["items", "lines"] {
                for it in p.get(key).and_then(Value::as_array).into_iter().flatten() {
                    let sku = text(it, &["sku"]);
                    let qty = it.get("qty").and_then(Value::as_i64).unwrap_or(0);
                    if !sku.is_empty() && qty > 0 {
                        lines.push((sku, qty));
                    }
                }
            }
            if lines.is_empty() {
                let sku = text(p, &["sku", "plan_sku"]);
                let qty = p.get("qty").and_then(Value::as_i64).unwrap_or(1);
                if !sku.is_empty() && qty > 0 {
                    lines.push((sku, qty));
                }
            }
            if lines.is_empty() {
                Effect::Reject("channel.sale_committed lists no sku and qty".into())
            } else {
                Effect::Stock { lines, reference }
            }
        }
        ("stockcraft", "channel.stock_reserved") => {
            Effect::Ignore("reservation; stock moves on sale")
        }
        (_, kind) => Effect::Reject(format!(
            "SMBCraft does not handle {kind} in its {inbox} inbox"
        )),
    }
}

fn shop_label(source: &str) -> String {
    let base = source.strip_suffix("craft").unwrap_or(source);
    let mut c = base.chars();
    match c.next() {
        Some(f) => format!("{}{}", f.to_uppercase(), c.as_str()),
        None => "Shop".into(),
    }
}

impl SmbEngine {
    /// Pending counts per inbox and the recent import history.
    pub fn shop_inbox_status(&self, root: &Path) -> Value {
        let inboxes: Vec<Value> = INBOXES
            .iter()
            .map(|(name, perm)| {
                let waiting = pending(root, name, false).map(|v| v.len()).unwrap_or(0);
                json!({ "inbox": name, "waiting": waiting, "can_import": self.role().has(*perm) })
            })
            .collect();
        let recent: Vec<&ImportRecord> = self.ws.shop_imports.iter().rev().take(50).collect();
        json!({ "root": root.display().to_string(), "inboxes": inboxes, "recent": recent })
    }

    /// Read the inboxes the active role may handle. A dry run reports what
    /// would happen and moves nothing.
    pub(crate) fn shop_import(&mut self, root: &Path, dry_run: bool) -> Result<Value, SmbError> {
        let mut report = Vec::new();
        let mut events_for_flows: Vec<(String, Value)> = Vec::new();
        let mut skipped_inboxes = Vec::new();
        for (inbox, perm) in INBOXES {
            if !self.role().has(*perm) {
                skipped_inboxes.push(*inbox);
                continue;
            }
            for ev in pending(root, inbox, !dry_run)? {
                if self.ws.shop_imports.iter().any(|r| r.id == ev.id) {
                    if !dry_run {
                        ack(root, inbox, &ev.id)?;
                    }
                    report.push(json!({ "id": ev.id, "kind": ev.kind, "outcome": "duplicate", "note": "already imported" }));
                    continue;
                }
                let eff = effect(inbox, &ev);
                let (outcome, note) = if dry_run {
                    match &eff {
                        Effect::Reject(r) => ("rejected", r.clone()),
                        Effect::Ignore(r) => ("ignored", (*r).to_string()),
                        _ => ("applied", "would apply".to_string()),
                    }
                } else {
                    match self.apply_effect(&ev, eff, &mut events_for_flows) {
                        Ok(Some(note)) => {
                            ack(root, inbox, &ev.id)?;
                            ("applied", note)
                        }
                        Ok(None) => {
                            ack(root, inbox, &ev.id)?;
                            ("ignored", "no change".to_string())
                        }
                        Err(reason) => {
                            reject(root, inbox, &ev, &reason)?;
                            ("rejected", reason)
                        }
                    }
                };
                if !dry_run {
                    self.ws.shop_imports.push(ImportRecord {
                        id: ev.id.clone(),
                        inbox: (*inbox).into(),
                        kind: ev.kind.clone(),
                        source: ev.source.clone(),
                        outcome: outcome.into(),
                        note: note.clone(),
                        at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
                    });
                }
                report.push(json!({
                    "id": ev.id, "inbox": inbox, "kind": ev.kind, "source": ev.source,
                    "outcome": outcome, "note": note,
                }));
            }
        }
        let excess = self.ws.shop_imports.len().saturating_sub(MAX_RECORDS);
        self.ws.shop_imports.drain(..excess);
        let mut runs = Vec::new();
        for (kind, payload) in events_for_flows {
            for r in self.workflow_event(&kind, payload) {
                runs.push(r.summary());
            }
        }
        Ok(json!({
            "root": root.display().to_string(),
            "dry_run": dry_run,
            "events": report,
            "skipped_inboxes": skipped_inboxes,
            "workflow_runs": runs,
        }))
    }

    fn apply_effect(
        &mut self,
        ev: &BusEvent,
        eff: Effect,
        flows: &mut Vec<(String, Value)>,
    ) -> Result<Option<String>, String> {
        let day = ev
            .created
            .get(..10)
            .filter(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok())
            .map(str::to_string)
            .unwrap_or_else(|| self.today().format("%Y-%m-%d").to_string());
        let mut payload = ev.payload.clone();
        if let Some(o) = payload.as_object_mut() {
            o.insert("source".into(), json!(ev.source));
            o.insert("event_id".into(), json!(ev.id));
        }
        let note = match eff {
            Effect::Reject(r) => return Err(r),
            Effect::Ignore(_) => return Ok(None),
            Effect::Sale { cents, reference } => {
                self.ensure_shop_client();
                let id = format!(
                    "inv_shop_{}_{}",
                    ev.source.replace(['.', '-'], "_"),
                    day.replace('-', "")
                );
                let note = match self.ws.invoices.iter_mut().find(|i| i.id == id) {
                    Some(inv) => {
                        inv.amount_cents += cents;
                        format!(
                            "{} added to {id} (now {})",
                            format_eur(cents),
                            format_eur(inv.amount_cents)
                        )
                    }
                    None => {
                        self.ws.invoices.push(Invoice {
                            id: id.clone(),
                            client_id: SHOP_CLIENT.into(),
                            title: format!("{} sales {day}", shop_label(&ev.source)),
                            amount_cents: cents,
                            currency: "EUR".into(),
                            status: InvoiceStatus::Paid,
                            due_date: day.clone(),
                            reminder_count: 0,
                            last_reminder: String::new(),
                        });
                        format!("{} booked as {id}", format_eur(cents))
                    }
                };
                if reference.is_empty() {
                    note
                } else {
                    format!("{reference}: {note}")
                }
            }
            Effect::B2bInvoice {
                account,
                reference,
                cents,
            } => {
                let account = if account.is_empty() {
                    "unknown".to_string()
                } else {
                    account
                };
                let cid = format!(
                    "cli_b2b_{}",
                    account
                        .to_ascii_lowercase()
                        .replace(|c: char| !c.is_ascii_alphanumeric(), "_")
                );
                if !self.ws.clients.iter().any(|c| c.id == cid) {
                    self.ws.clients.push(Client {
                        id: cid.clone(),
                        name: account.clone(),
                        company: format!("{account} (wholesale)"),
                        email: String::new(),
                        notes: "Created from a ShopCraft wholesale order.".into(),
                    });
                }
                let id = format!(
                    "inv_b2b_{}",
                    reference
                        .to_ascii_lowercase()
                        .replace(|c: char| !c.is_ascii_alphanumeric(), "_")
                );
                if self.ws.invoices.iter().any(|i| i.id == id) {
                    return Err(format!("invoice {id} already exists"));
                }
                let due = (self.today() + chrono::Duration::days(crate::DEFAULT_PAYMENT_DAYS))
                    .format("%Y-%m-%d")
                    .to_string();
                self.ws.invoices.push(Invoice {
                    id: id.clone(),
                    client_id: cid,
                    title: format!("Wholesale order {reference}"),
                    amount_cents: cents,
                    currency: "EUR".into(),
                    status: InvoiceStatus::Sent,
                    due_date: due,
                    reminder_count: 0,
                    last_reminder: String::new(),
                });
                format!("{} invoiced as {id}", format_eur(cents))
            }
            Effect::RefundTask { reference } => {
                let id = format!("tsk_refund_{}", &ev.id[..8]);
                self.ws.tasks.push(TaskItem {
                    id: id.clone(),
                    title: format!("Book refund for ticket {reference} ({})", ev.source),
                    project: "Shop".into(),
                    priority: TaskPriority::High,
                    done: false,
                });
                format!("refund task {id}")
            }
            Effect::Stock { lines, reference } => {
                let mut done = Vec::new();
                let mut unknown = Vec::new();
                for (sku, qty) in &lines {
                    match self
                        .ws
                        .products
                        .iter_mut()
                        .find(|p| p.sku.eq_ignore_ascii_case(sku))
                    {
                        Some(p) => {
                            p.stock_qty -= qty;
                            done.push(format!("{sku} -{qty} (now {})", p.stock_qty));
                            if p.stock_qty <= LOW_STOCK {
                                flows.push((
                                    "stock.low".into(),
                                    json!({ "sku": p.sku, "name": p.name, "stock_qty": p.stock_qty, "source": ev.source }),
                                ));
                            }
                        }
                        None => unknown.push(sku.clone()),
                    }
                }
                if done.is_empty() {
                    return Err(format!(
                        "no product in the catalog has SKU {}",
                        unknown.join(", ")
                    ));
                }
                let mut note = format!("{reference} {}", done.join(", "))
                    .trim()
                    .to_string();
                if !unknown.is_empty() {
                    note.push_str(&format!("; not in catalog: {}", unknown.join(", ")));
                }
                note
            }
        };
        flows.push((ev.kind.clone(), payload));
        Ok(Some(note))
    }

    fn ensure_shop_client(&mut self) {
        if !self.ws.clients.iter().any(|c| c.id == SHOP_CLIENT) {
            self.ws.clients.push(Client {
                id: SHOP_CLIENT.into(),
                name: "Shop sales".into(),
                company: "ShopCraft".into(),
                email: String::new(),
                notes: "Daily sales imported from ShopCraft.".into(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::Role;
    use crate::{dispatch, Command};
    use uuid::Uuid;

    struct TempBus(PathBuf);
    impl Drop for TempBus {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn bus() -> TempBus {
        TempBus(std::env::temp_dir().join(format!("smbcraft-bus-{}", Uuid::new_v4().simple())))
    }

    /// Write an event exactly as craft-biz `Bus::emit` does (pretty JSON,
    /// file named `<id>.json`, atomic rename).
    fn emit(
        root: &Path,
        source: &str,
        target: &str,
        kind: &str,
        created: &str,
        payload: Value,
    ) -> Result<String, String> {
        let id = Uuid::new_v4().to_string();
        let ev = json!({ "id": id, "kind": kind, "source": source, "target": target, "created": created, "payload": payload });
        let dir = root.join(target).join("inbox");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec_pretty(&ev).map_err(|e| e.to_string())?;
        write_atomic(&dir, &id, &bytes).map_err(|e| e.to_string())?;
        Ok(id)
    }

    fn import(e: &mut SmbEngine, root: &Path, dry_run: bool) -> Value {
        dispatch(
            e,
            Command::ImportShopEvents {
                root: Some(root.display().to_string()),
                dry_run,
            },
        )
    }

    #[test]
    fn web_orders_pool_into_one_paid_invoice_per_shop_and_day() -> Result<(), String> {
        let b = bus();
        let mut e = SmbEngine::new_with_demo();
        for (n, c) in [("W-1", 2990), ("W-2", 1010)] {
            emit(
                &b.0,
                "webshopcraft",
                "billcraft",
                "order.paid",
                "2026-11-24T10:00:00+00:00",
                json!({ "order_no": n, "total_cents": c, "customer_name": "Ada", "items": [] }),
            )?;
        }
        emit(
            &b.0,
            "webshopcraft",
            "buchcraft",
            "order.paid",
            "2026-11-24T10:00:00+00:00",
            json!({ "total_cents": 2990 }),
        )?;
        let res = import(&mut e, &b.0, false);
        assert_eq!(res["ok"], true, "{res}");
        let inv =
            e.ws.invoices
                .iter()
                .find(|i| i.id == "inv_shop_webshopcraft_20261124")
                .cloned()
                .ok_or("no sales invoice")?;
        assert_eq!(
            (inv.amount_cents, inv.status, inv.client_id.as_str()),
            (4000, InvoiceStatus::Paid, SHOP_CLIENT)
        );
        assert_eq!(inv.title, "Webshop sales 2026-11-24");
        assert_eq!(
            pending(&b.0, "billcraft", false)
                .map_err(|e| e.to_string())?
                .len(),
            0
        );
        assert_eq!(
            fs::read_dir(b.0.join("billcraft").join("done"))
                .map_err(|e| e.to_string())?
                .count(),
            2
        );
        assert_eq!(
            pending(&b.0, "buchcraft", false)
                .map_err(|e| e.to_string())?
                .len(),
            1,
            "the ledger craft's inbox is left alone"
        );
        Ok(())
    }

    #[test]
    fn stock_moves_by_sku_and_unknown_skus_are_rejected_with_a_reason() -> Result<(), String> {
        let b = bus();
        let mut e = SmbEngine::new_with_demo();
        let kit =
            e.ws.products
                .iter()
                .find(|p| p.id == "prd_kit")
                .map(|p| p.sku.clone())
                .ok_or("no kit")?;
        emit(
            &b.0,
            "webshopcraft",
            "stockcraft",
            "channel.sale_committed",
            "2026-11-24T10:00:00Z",
            json!({ "order_no": "W-3", "items": [{ "sku": kit, "qty": 8, "title": "Kit" }] }),
        )?;
        let bad = emit(
            &b.0,
            "amazonshopcraft",
            "stockcraft",
            "channel.sale_committed",
            "2026-11-24T10:00:00Z",
            json!({ "amazon_order_id": "A-1", "sku": "NOPE-1", "qty": 1 }),
        )?;
        emit(
            &b.0,
            "wholesalecraft",
            "stockcraft",
            "channel.stock_reserved",
            "2026-11-24T10:00:00Z",
            json!({}),
        )?;
        let res = import(&mut e, &b.0, false);
        assert_eq!(
            e.ws.products
                .iter()
                .find(|p| p.id == "prd_kit")
                .map(|p| p.stock_qty),
            Some(4)
        );
        let failed: BusEvent = serde_json::from_slice(
            &fs::read(
                b.0.join("stockcraft")
                    .join("failed")
                    .join(format!("{bad}.json")),
            )
            .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        assert!(failed.error.is_some_and(|r| r.contains("NOPE-1")));
        let mut outcomes: Vec<&str> = res["data"]["events"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["outcome"].as_str())
            .collect();
        outcomes.sort_unstable();
        assert_eq!(outcomes, vec!["applied", "ignored", "rejected"]);
        Ok(())
    }

    #[test]
    fn low_stock_and_order_events_start_listening_workflows() -> Result<(), String> {
        let b = bus();
        let mut e = SmbEngine::new_with_demo();
        dispatch(
            &mut e,
            Command::AddWorkflowFromTemplate {
                template: "low_stock_reorder".into(),
            },
        );
        let mut wf = e.ws.workflows.last().cloned().ok_or("no workflow")?;
        wf.trigger = crate::workflows::Trigger::Event {
            event: "stock.low".into(),
        };
        dispatch(&mut e, Command::SaveWorkflow { workflow: wf });
        let kit =
            e.ws.products
                .iter()
                .find(|p| p.id == "prd_kit")
                .map(|p| p.sku.clone())
                .ok_or("no kit")?;
        emit(
            &b.0,
            "webshopcraft",
            "stockcraft",
            "channel.sale_committed",
            "2026-11-24T10:00:00Z",
            json!({ "items": [{ "sku": kit, "qty": 10 }] }),
        )?;
        let res = import(&mut e, &b.0, false);
        let runs = res["data"]["workflow_runs"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert_eq!(runs.len(), 1, "{res}");
        assert_eq!(runs[0]["status"], "awaiting_approval");
        assert_eq!(runs[0]["started_by"], "event:stock.low");
        Ok(())
    }

    #[test]
    fn wholesale_gets_its_own_invoice_and_refunds_become_tasks() -> Result<(), String> {
        let b = bus();
        let mut e = SmbEngine::new_with_demo();
        emit(
            &b.0,
            "wholesalecraft",
            "billcraft",
            "b2b.invoice_due",
            "2026-11-24T10:00:00Z",
            json!({ "order_number": "B2B-7", "account_code": "ACME", "total_cents": 120000, "reverse_charge": true }),
        )?;
        emit(
            &b.0,
            "ticketshopcraft",
            "billcraft",
            "ticket.refunded",
            "2026-11-24T10:00:00Z",
            json!({ "ticket_code": "T-9", "code": "X" }),
        )?;
        emit(
            &b.0,
            "ticketshopcraft",
            "billcraft",
            "ticket.checked_in",
            "2026-11-24T10:00:00Z",
            json!({}),
        )?;
        import(&mut e, &b.0, false);
        let inv =
            e.ws.invoices
                .iter()
                .find(|i| i.id == "inv_b2b_b2b_7")
                .cloned()
                .ok_or("no b2b invoice")?;
        assert_eq!(
            (inv.status, inv.amount_cents, inv.client_id.as_str()),
            (InvoiceStatus::Sent, 120000, "cli_b2b_acme")
        );
        assert!(e.ws.tasks.iter().any(|t| t.title.contains("T-9")));
        Ok(())
    }

    #[test]
    fn dry_runs_move_nothing_duplicates_are_skipped_and_roles_limit_inboxes() -> Result<(), String>
    {
        let b = bus();
        let mut e = SmbEngine::new_with_demo();
        let id = emit(
            &b.0,
            "webshopcraft",
            "billcraft",
            "order.paid",
            "2026-11-24T10:00:00Z",
            json!({ "total_cents": 500 }),
        )?;
        fs::write(
            b.0.join("billcraft").join("inbox").join("junk.json"),
            b"{not json",
        )
        .map_err(|e| e.to_string())?;
        let dry = import(&mut e, &b.0, true);
        assert_eq!(dry["data"]["events"][0]["outcome"], "applied");
        assert_eq!(
            pending(&b.0, "billcraft", false)
                .map_err(|e| e.to_string())?
                .len(),
            1
        );
        assert!(
            b.0.join("billcraft")
                .join("inbox")
                .join("junk.json")
                .exists(),
            "dry runs quarantine nothing"
        );

        e.set_role(Role::Stockroom);
        let res = import(&mut e, &b.0, false);
        assert_eq!(res["data"]["skipped_inboxes"], json!(["billcraft"]));
        assert_eq!(
            pending(&b.0, "billcraft", false)
                .map_err(|e| e.to_string())?
                .len(),
            1
        );

        e.set_role(Role::Ceo);
        import(&mut e, &b.0, false);
        assert!(b
            .0
            .join("billcraft")
            .join("failed")
            .join("junk.json")
            .exists());
        // The same event delivered again (e.g. retried by the sender) is not booked twice.
        let dir = b.0.join("billcraft").join("inbox");
        fs::copy(
            b.0.join("billcraft")
                .join("done")
                .join(format!("{id}.json")),
            dir.join(format!("{id}.json")),
        )
        .map_err(|e| e.to_string())?;
        let again = import(&mut e, &b.0, false);
        assert_eq!(again["data"]["events"][0]["outcome"], "duplicate");
        let total: i64 =
            e.ws.invoices
                .iter()
                .filter(|i| i.id.starts_with("inv_shop_"))
                .map(|i| i.amount_cents)
                .sum();
        assert_eq!(total, 500);
        Ok(())
    }
}
