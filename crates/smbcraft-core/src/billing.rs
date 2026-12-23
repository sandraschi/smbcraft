//! Invoices when SMBCraft is linked to the embedded BillCraft.
//!
//! BillCraft is then the invoice system: SMBCraft creates, issues and marks
//! invoices paid through BillCraft's own service on `billcraft.db` (its
//! validation, retention stamps and GainCraft notices included), and reads
//! them back in SMBCraft's invoice shape so the summary, cockpit, insights,
//! exports, assistant and workflows all see BillCraft's real receivables.
//!
//! - SMBCraft amounts are what the client pays: the gross total with the
//!   Austrian standard rate ([`VAT_RATE`]) included, as for shop orders.
//! - BillCraft statuses map to SMBCraft's: draft to Draft, issued and overdue
//!   to Sent, paid to Paid. Canceled invoices are left out.
//! - BillCraft keeps no reminder count; SMBCraft's `bill_reminders` do.
//! - Changes in BillCraft are not undoable from SMBCraft.
//!
//! Unlinked (headless demo, tests) and outside Austria (see [`crate::linked`])
//! SMBCraft keeps using its own invoices.

use crate::model::{Invoice, InvoiceStatus, SmbWorkspace};
use crate::{fleet, CraftLinks, SmbEngine, SmbError};
use billcraft_core::{BillService, BillStore, InvoiceStatus as BillStatus};
use chrono::NaiveDate;
use craft_biz::bus::Bus;
use serde_json::{json, Value};
use std::borrow::Cow;

/// VAT included in SMBCraft invoice amounts sent to BillCraft.
pub const VAT_RATE: f64 = 0.20;

fn status_of(billcraft: &str) -> Option<InvoiceStatus> {
    match billcraft {
        "draft" => Some(InvoiceStatus::Draft),
        "issued" | "overdue" => Some(InvoiceStatus::Sent),
        "paid" => Some(InvoiceStatus::Paid),
        _ => None,
    }
}

fn bill_err(e: impl std::fmt::Display) -> SmbError {
    let text = e.to_string();
    if text.contains("not found") || text.contains("NotFound") {
        SmbError::NotFound(text)
    } else {
        SmbError::Validation(format!("BillCraft: {text}"))
    }
}

/// Net cents of a gross amount with [`VAT_RATE`] included.
pub fn net_of(gross_cents: i64) -> i64 {
    (gross_cents as f64 / (1.0 + VAT_RATE)).round() as i64
}

impl SmbEngine {
    /// BillCraft's service on the linked `billcraft.db` (created when it is
    /// not there yet, as BillCraft does); `None` when SMBCraft is not linked.
    pub(crate) fn bill_service(&self) -> Option<Result<BillService, SmbError>> {
        let links = self.book_links()?;
        let path = fleet::craft_db_path(links.db_dir.as_deref(), "billcraft", "billcraft.db");
        Some((|| {
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir).map_err(|e| SmbError::Io(e.to_string()))?;
            }
            let store = BillStore::open(&path).map_err(bill_err)?;
            Ok(BillService::new(
                store,
                Some(Bus::new(links.bus_root.clone())),
            ))
        })())
    }

    /// The invoices everything reads: SMBCraft's own, or BillCraft's in
    /// SMBCraft's shape when linked (amount = gross, canceled left out).
    /// Empty when BillCraft cannot be read; [`Self::unreadable_crafts`] says so.
    pub fn invoices_view(&self) -> Vec<Invoice> {
        self.read_invoices().unwrap_or_default()
    }

    pub(crate) fn read_invoices(&self) -> Result<Vec<Invoice>, SmbError> {
        match self.book_links() {
            Some(links) => self.billcraft_invoices(links),
            None => Ok(self.ws.invoices.clone()),
        }
    }

    pub(crate) fn billcraft_invoices(&self, links: &CraftLinks) -> Result<Vec<Invoice>, SmbError> {
        let rows = fleet::bill_invoices(
            links.db_dir.as_deref(),
            &["draft", "issued", "overdue", "paid"],
        )?
        .unwrap_or_default()
        .into_iter()
        .filter_map(|r| {
            let status = status_of(&r.status)?;
            let sent = self.ws.bill_reminders.iter().find(|x| x.invoice_id == r.id);
            Some(Invoice {
                title: if r.notes.trim().is_empty() {
                    r.customer_name.clone()
                } else {
                    r.notes.clone()
                },
                id: r.id,
                client_id: r.customer_id,
                amount_cents: r.gross_cents,
                currency: "EUR".into(),
                status,
                due_date: r.due_date,
                reminder_count: sent.map_or(0, |x| x.count),
                last_reminder: sent.map(|x| x.last.clone()).unwrap_or_default(),
            })
        })
        .collect();
        Ok(rows)
    }

    /// The workspace with BillCraft's invoices, TaskCraft's tasks,
    /// StockCraft's items and BuchCraft's expenses in place of SMBCraft's own
    /// when linked: borrowed as is when unlinked.
    pub fn workspace_view(&self) -> Cow<'_, SmbWorkspace> {
        if self.links.is_none() {
            return Cow::Borrowed(&self.ws);
        }
        Cow::Owned(self.linked_workspace())
    }

    fn bill_view_of(&self, inv: &billcraft_core::Invoice) -> Value {
        let status = match inv.status {
            BillStatus::Draft => "Draft",
            BillStatus::Issued | BillStatus::Overdue => "Sent",
            BillStatus::Paid => "Paid",
            BillStatus::Canceled => "Canceled",
        };
        json!({
            "id": inv.id, "client_id": inv.customer_id, "client_name": inv.customer_name,
            "title": inv.notes.clone().unwrap_or_default(), "amount_cents": inv.gross_cents,
            "net_cents": inv.net_cents, "tax_cents": inv.tax_cents, "currency": inv.currency,
            "status": status, "billcraft_status": inv.status, "due_date": inv.due_date.to_string(),
            "in": "billcraft",
        })
    }

    /// A draft BillCraft invoice for an SMBCraft client: one line, `gross`
    /// with [`VAT_RATE`] included. `None` when SMBCraft is not linked.
    pub(crate) fn bill_add_invoice(
        &mut self,
        id: Option<String>,
        client_id: &str,
        title: &str,
        gross_cents: i64,
        due_date: Option<String>,
    ) -> Option<Result<Value, SmbError>> {
        let service = match self.bill_service()? {
            Ok(s) => s,
            Err(e) => return Some(Err(e)),
        };
        Some((|| {
            let client = self
                .ws
                .clients
                .iter()
                .find(|c| c.id == client_id)
                .ok_or_else(|| SmbError::NotFound(format!("client:{client_id}")))?;
            let today = self.today();
            let due = match due_date.filter(|d| !d.trim().is_empty()) {
                Some(d) => NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d").map_err(|_| {
                    SmbError::Validation(format!("Due date '{d}' is not YYYY-MM-DD"))
                })?,
                None => today + chrono::Duration::days(crate::DEFAULT_PAYMENT_DAYS),
            };
            let iid = id.filter(|i| !i.trim().is_empty()).unwrap_or_else(|| {
                format!(
                    "INV-SMB-{}-{}",
                    today.format("%Y%m%d"),
                    uuid::Uuid::new_v4().simple().to_string()[..6].to_uppercase()
                )
            });
            let store = service.store();
            if store.get_invoice(&iid).is_ok() {
                return Err(SmbError::Validation(format!(
                    "BillCraft already has invoice {iid}"
                )));
            }
            let name = if client.company.trim().is_empty() {
                client.name.clone()
            } else {
                client.company.clone()
            };
            store
                .create_invoice(
                    &iid,
                    client_id,
                    &name,
                    &client.email,
                    None,
                    None,
                    None,
                    today,
                    due,
                    Some(title),
                )
                .map_err(bill_err)?;
            // SMBCraft amounts include VAT: BillCraft's gross mode keeps the
            // invoiced total exactly the amount entered here. The supply date
            // defaults to today and can be changed in BillCraft before issuing.
            store
                .set_draft_details(
                    &iid,
                    &billcraft_core::DraftDetails {
                        supply_date: Some(today),
                        prices_gross: Some(true),
                        ..Default::default()
                    },
                )
                .map_err(bill_err)?;
            store
                .add_item(&iid, title, 1.0, gross_cents, VAT_RATE)
                .map_err(bill_err)?;
            let inv = store.get_invoice(&iid).map_err(bill_err)?;
            Ok(json!({ "invoice": self.bill_view_of(&inv) }))
        })())
    }

    /// Issue (SMBCraft: send) or mark paid a BillCraft invoice. `None` when
    /// SMBCraft is not linked.
    pub(crate) fn bill_transition(&self, id: &str, paid: bool) -> Option<Result<Value, SmbError>> {
        let service = match self.bill_service()? {
            Ok(s) => s,
            Err(e) => return Some(Err(e)),
        };
        Some((|| {
            let current = service
                .store()
                .get_invoice(id)
                .map_err(|_| SmbError::NotFound(format!("invoice:{id}")))?;
            let inv = match (paid, current.status) {
                (_, BillStatus::Canceled) => {
                    return Err(SmbError::Validation(format!(
                        "BillCraft invoice {id} is canceled"
                    )))
                }
                (false, BillStatus::Draft) => service.issue_invoice(id).map_err(bill_err)?,
                (false, _) => current,
                (true, BillStatus::Paid) => current,
                (true, BillStatus::Draft) => {
                    service.issue_invoice(id).map_err(bill_err)?;
                    service.mark_paid(id).map_err(bill_err)?
                }
                (true, _) => service.mark_paid(id).map_err(bill_err)?,
            };
            Ok(json!({ "invoice": self.bill_view_of(&inv) }))
        })())
    }
}
