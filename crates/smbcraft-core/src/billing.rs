//! Invoices when SMBCraft is linked to the embedded BillCraft.
//!
//! BillCraft is then the invoice system: SMBCraft creates, issues and marks
//! invoices paid through BillCraft's own service on `billcraft.db` (its
//! validation, retention stamps and GainCraft notices included), and reads
//! them back in SMBCraft's invoice shape so the summary, cockpit, insights,
//! exports, assistant and workflows all see BillCraft's real receivables.
//!
//! - An SMBCraft amount is what the client pays (gross) unless the caller
//!   says it is net. The tax is the company's default (20 %, or none for an
//!   exempt small business) or one of [`InvoiceTax`]: 13 %, 10 %, reverse
//!   charge, intra-EU supply, export.
//! - Your company's address and the client's address are BillCraft's; SMBCraft
//!   sets them with `set_company_details` and `set_client_address`, so an
//!   invoice can be issued without opening BillCraft.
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
        return SmbError::NotFound(text);
    }
    // BillCraft's own layers prefix the message; the reader wants the point.
    let mut point = text.as_str();
    for prefix in ["Store error: ", "Validation error: "] {
        point = point.strip_prefix(prefix).unwrap_or(point);
    }
    let mut hint = String::new();
    if point.contains("your company") {
        hint.push_str(
            " Set your company's details with set_company_details (command line: smbcraft-mcp company).",
        );
    }
    if point.contains("Firmenbuch") {
        hint.push_str(
            " Set register_number, register_court and seat with set_company_details (command line: smbcraft-mcp company).",
        );
    }
    if point.contains("customer's address") || point.contains("customer's UID") {
        hint.push_str(
            " Set the client's address and VAT id with set_client_address (command line: smbcraft-mcp client-address).",
        );
    }
    let stop = if point.ends_with('.') { "" } else { "." };
    SmbError::Validation(format!("BillCraft: {point}{stop}{hint}"))
}

/// How an invoice is taxed: an Austrian rate, or one of the cross-border
/// cases with no Austrian VAT on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvoiceTax {
    /// Austrian VAT in percent: 20, 13 or 10.
    Rate(u32),
    /// The invoice of an exempt small business: no VAT, no note needed.
    SmallBusiness,
    /// Service to a business abroad; the customer owes the tax.
    ReverseCharge,
    /// Goods to a business in another EU country.
    IntraEu,
    /// Goods to a third country.
    Export,
}

impl InvoiceTax {
    pub const CHOICES: &'static [&'static str] =
        &["20", "13", "10", "reverse_charge", "intra_eu", "export"];

    /// `None` when `tax` is empty: the caller picks the company's default.
    pub fn parse(tax: Option<&str>) -> Result<Option<Self>, SmbError> {
        let Some(t) = tax.map(str::trim).filter(|t| !t.is_empty()) else {
            return Ok(None);
        };
        Ok(Some(
            match t.trim_end_matches('%').trim().to_ascii_lowercase().as_str() {
                "20" => Self::Rate(20),
                "13" => Self::Rate(13),
                "10" => Self::Rate(10),
                "reverse_charge" => Self::ReverseCharge,
                "intra_eu" => Self::IntraEu,
                "export" => Self::Export,
                _ => {
                    return Err(SmbError::Validation(format!(
                        "Tax '{t}' is not one of: {}",
                        Self::CHOICES.join(", ")
                    )))
                }
            },
        ))
    }

    fn rate(self) -> f64 {
        match self {
            Self::Rate(pct) => f64::from(pct) / 100.0,
            _ => 0.0,
        }
    }

    fn note(self) -> Option<billcraft_core::TaxNote> {
        use billcraft_core::TaxNote;
        match self {
            Self::Rate(_) | Self::SmallBusiness => None,
            Self::ReverseCharge => Some(TaxNote::ReverseCharge),
            Self::IntraEu => Some(TaxNote::IntraEu),
            Self::Export => Some(TaxNote::Export),
        }
    }

    /// Reverse charge and intra-EU supplies print the customer's VAT id.
    fn needs_uid(self) -> bool {
        matches!(self, Self::ReverseCharge | Self::IntraEu)
    }
}

/// Your company as invoices print it; every field optional, so a call
/// changes only what it names.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CompanyDetails {
    pub name: Option<String>,
    pub street: Option<String>,
    pub postcode: Option<String>,
    pub city: Option<String>,
    /// Two-letter country code.
    pub country: Option<String>,
    /// VAT id (UID, ATU...).
    pub uid: Option<String>,
    pub email: Option<String>,
    pub iban: Option<String>,
    /// For example GmbH, FlexCo, e.U., Einzelunternehmen.
    pub legal_form: Option<String>,
    pub seat: Option<String>,
    pub register_number: Option<String>,
    pub register_court: Option<String>,
    /// Exempt small business (Kleinunternehmer): no VAT on invoices.
    pub small_business: Option<bool>,
}

const NOT_LINKED: &str = "Company details and client addresses on invoices are kept in BillCraft, and this company does not use it (SMBCraft uses BillCraft for Austrian companies).";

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

    /// Your company as BillCraft prints it on invoices, and what is still
    /// missing before an invoice can be issued.
    pub(crate) fn company_details(&self) -> Result<Value, SmbError> {
        let service = self
            .bill_service()
            .ok_or_else(|| SmbError::Validation(NOT_LINKED.into()))??;
        let store = service.store();
        let party = store
            .get_xrechnung_party("seller")
            .map_err(bill_err)?
            .unwrap_or_default();
        let profile = store.company_profile().map_err(bill_err)?;
        let blank = |s: &str| s.trim().is_empty();
        let mut missing = Vec::new();
        for (what, value) in [
            ("name", &party.name),
            ("street", &party.street),
            ("postcode", &party.postcode),
            ("city", &party.city),
            ("country", &party.country),
        ] {
            if blank(value) {
                missing.push(what);
            }
        }
        let uid = party.vat_id.clone().unwrap_or_default();
        if !profile.kleinunternehmer && blank(&uid) {
            missing.push("uid (or small_business)");
        }
        if profile.needs_register() {
            for (what, value) in [
                ("register_number", &profile.register_number),
                ("register_court", &profile.register_court),
                ("seat", &profile.seat),
            ] {
                if blank(value) {
                    missing.push(what);
                }
            }
        }
        Ok(json!({
            "company": {
                "name": party.name, "street": party.street, "postcode": party.postcode,
                "city": party.city, "country": party.country, "uid": uid,
                "email": party.email, "iban": party.iban.unwrap_or_default(),
                "legal_form": profile.legal_form, "seat": profile.seat,
                "register_number": profile.register_number,
                "register_court": profile.register_court,
                "small_business": profile.kleinunternehmer,
            },
            "missing": missing,
            "can_issue_invoices": missing.is_empty(),
            "in": "billcraft",
        }))
    }

    /// Change the named fields of your company in BillCraft; the rest stays.
    pub(crate) fn set_company_details(&self, d: &CompanyDetails) -> Result<Value, SmbError> {
        let service = self
            .bill_service()
            .ok_or_else(|| SmbError::Validation(NOT_LINKED.into()))??;
        let store = service.store();
        let mut party = store
            .get_xrechnung_party("seller")
            .map_err(bill_err)?
            .unwrap_or_else(|| billcraft_core::XrParty {
                name: self.ws.title.clone(),
                country: self.ws.jurisdiction.code().to_string(),
                ..Default::default()
            });
        let set = |field: &mut String, value: &Option<String>| {
            if let Some(v) = value {
                *field = v.trim().to_string();
            }
        };
        set(&mut party.name, &d.name);
        set(&mut party.street, &d.street);
        set(&mut party.postcode, &d.postcode);
        set(&mut party.city, &d.city);
        set(&mut party.email, &d.email);
        if let Some(c) = &d.country {
            let c = c.trim().to_ascii_uppercase();
            if c.len() != 2 || !c.chars().all(|ch| ch.is_ascii_alphabetic()) {
                return Err(SmbError::Validation(format!(
                    "Country '{c}' is not a two-letter code such as AT"
                )));
            }
            party.country = c;
        }
        let optional = |value: &Option<String>| {
            value
                .as_ref()
                .map(|v| Some(v.trim().to_string()).filter(|v| !v.is_empty()))
        };
        if let Some(uid) = optional(&d.uid) {
            party.vat_id = uid.map(|u| u.replace(' ', "").to_ascii_uppercase());
        }
        if let Some(iban) = optional(&d.iban) {
            party.iban = iban.map(|i| i.replace(' ', "").to_ascii_uppercase());
        }
        let mut profile = store.company_profile().map_err(bill_err)?;
        set(&mut profile.legal_form, &d.legal_form);
        set(&mut profile.seat, &d.seat);
        set(&mut profile.register_number, &d.register_number);
        set(&mut profile.register_court, &d.register_court);
        if let Some(small) = d.small_business {
            profile.kleinunternehmer = small;
        }
        store
            .save_xrechnung_party("seller", &party)
            .map_err(bill_err)?;
        store.set_company_profile(&profile).map_err(bill_err)?;
        self.company_details()
    }

    /// Whether your company is an exempt small business, as set in BillCraft;
    /// false when SMBCraft is not linked.
    pub(crate) fn is_small_business(&self) -> Result<bool, SmbError> {
        match self.bill_service() {
            Some(service) => Ok(service?
                .store()
                .company_profile()
                .map_err(bill_err)?
                .kleinunternehmer),
            None => Ok(false),
        }
    }

    /// Carry a corrected client address and VAT id to the client's BillCraft
    /// drafts. Only what came from the `old` address is replaced; what was
    /// typed in BillCraft stays. Returns how many drafts changed.
    pub(crate) fn refresh_draft_addresses(
        &self,
        client_id: &str,
        old: &crate::model::ClientAddress,
    ) -> Result<usize, SmbError> {
        let Some(service) = self.bill_service() else {
            return Ok(0);
        };
        let service = service?;
        let Some(client) = self.ws.clients.iter().find(|c| c.id == client_id) else {
            return Ok(0);
        };
        let (a, store) = (&client.address, service.store());
        let mut changed = 0;
        for inv in store
            .list_invoices(Some(BillStatus::Draft))
            .map_err(bill_err)?
        {
            if inv.customer_id != client_id {
                continue;
            }
            let same_address = old.is_complete()
                && store
                    .get_xrechnung_party(&inv.id)
                    .map_err(bill_err)?
                    .is_some_and(|p| {
                        p.street == old.street
                            && p.postcode == old.postcode
                            && p.city == old.city
                            && p.country == old.country
                    });
            let uid = inv.customer_uid.as_deref().unwrap_or_default();
            let same_uid = uid == old.uid && uid != a.uid;
            if same_uid {
                store
                    .set_draft_details(
                        &inv.id,
                        &billcraft_core::DraftDetails {
                            customer_uid: Some(Some(a.uid.clone()).filter(|u| !u.is_empty())),
                            ..Default::default()
                        },
                    )
                    .map_err(bill_err)?;
            }
            if same_address {
                store
                    .set_customer_address(&inv.id, &a.street, &a.postcode, &a.city, &a.country)
                    .map_err(bill_err)?;
            }
            changed += usize::from(same_uid || same_address);
        }
        Ok(changed)
    }

    /// Put the client's stored address on a BillCraft draft that has none.
    fn fill_customer_address(
        &self,
        store: &BillStore,
        invoice: &billcraft_core::Invoice,
    ) -> Result<(), SmbError> {
        let Some(client) = self.ws.clients.iter().find(|c| c.id == invoice.customer_id) else {
            return Ok(());
        };
        let a = &client.address;
        if !a.is_complete() {
            return Ok(());
        }
        let has_one = store
            .get_xrechnung_party(&invoice.id)
            .map_err(bill_err)?
            .is_some_and(|p| !p.street.trim().is_empty());
        if has_one {
            return Ok(());
        }
        if invoice.customer_uid.is_none() && !a.uid.trim().is_empty() {
            store
                .set_draft_details(
                    &invoice.id,
                    &billcraft_core::DraftDetails {
                        customer_uid: Some(Some(a.uid.clone())),
                        ..Default::default()
                    },
                )
                .map_err(bill_err)?;
        }
        store
            .set_customer_address(&invoice.id, &a.street, &a.postcode, &a.city, &a.country)
            .map_err(bill_err)
    }

    /// A draft BillCraft invoice for an SMBCraft client: one line. `amount`
    /// is the total the client pays unless `net` is set; `tax` is the
    /// company's default when `None` (20 %, or none for a small business).
    /// `None` when SMBCraft is not linked.
    pub(crate) fn bill_add_invoice(
        &mut self,
        id: Option<String>,
        client_id: &str,
        title: &str,
        (amount_cents, tax, net): (i64, Option<InvoiceTax>, bool),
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
            let small = store.company_profile().map_err(bill_err)?.kleinunternehmer;
            let tax = match tax {
                Some(InvoiceTax::Rate(pct)) if small => {
                    return Err(SmbError::Validation(format!(
                        "Your company is set as an exempt small business, so an invoice cannot carry {pct} % VAT. Leave tax out, or change small_business with set_company_details."
                    )))
                }
                Some(t) => t,
                None if small => InvoiceTax::SmallBusiness,
                None => InvoiceTax::Rate(20),
            };
            let uid = client.address.uid.trim();
            if tax.needs_uid() && uid.is_empty() {
                return Err(SmbError::Validation(format!(
                    "Reverse charge and intra-EU invoices print the client's VAT id, and client '{client_id}' has none. Set it with set_client_address."
                )));
            }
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
            // Unless `net` is set the amount includes VAT: BillCraft's gross
            // mode keeps the invoiced total exactly the amount entered here.
            // The supply date defaults to today and can be changed in
            // BillCraft before issuing.
            store
                .set_draft_details(
                    &iid,
                    &billcraft_core::DraftDetails {
                        supply_date: Some(today),
                        prices_gross: Some(!net),
                        tax_note: tax.note().map(Some),
                        customer_uid: (!uid.is_empty()).then(|| Some(uid.to_string())),
                        ..Default::default()
                    },
                )
                .map_err(bill_err)?;
            store
                .add_item(&iid, title, 1.0, amount_cents, tax.rate())
                .map_err(bill_err)?;
            let inv = store.get_invoice(&iid).map_err(bill_err)?;
            self.fill_customer_address(store, &inv)?;
            let inv = store.get_invoice(&iid).map_err(bill_err)?;
            let warnings = store.issue_warnings(&iid).map_err(bill_err)?;
            Ok(json!({ "invoice": self.bill_view_of(&inv), "warnings": warnings }))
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
                (false, BillStatus::Draft) => {
                    self.fill_customer_address(service.store(), &current)?;
                    service.issue_invoice(id).map_err(bill_err)?
                }
                (false, _) => current,
                (true, BillStatus::Paid) => current,
                (true, BillStatus::Draft) => {
                    self.fill_customer_address(service.store(), &current)?;
                    service.issue_invoice(id).map_err(bill_err)?;
                    service.mark_paid(id).map_err(bill_err)?
                }
                (true, _) => service.mark_paid(id).map_err(bill_err)?,
            };
            Ok(json!({ "invoice": self.bill_view_of(&inv) }))
        })())
    }
}
