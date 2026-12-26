//! What needs a person today: one ranked list over invoices, contracts, tasks,
//! stock, cash, waiting workflow runs and, when SMBCraft runs linked, the
//! embedded crafts. The dashboard, the CLI and the MCP server read the same list.
//!
//! Every item is limited to what the active role may see.

use crate::auth::Permission;
use crate::error::SmbError;
use crate::model::{
    format_money, Client, ContractStatus, InvoiceStatus, LedgerSummary, TaskPriority,
};
use crate::workflows::{covers, RunStatus};
use crate::{backup_state, fleet, SmbEngine};
use chrono::NaiveDate;
use serde::Serialize;
use std::collections::HashMap;

/// Contracts that renew or end within this many days are listed.
const RENEWAL_WINDOW_DAYS: i64 = 30;
/// An invoice this many days late is urgent, not only due.
const URGENT_LATE_DAYS: i64 = 30;
/// Stock at or below this counts as low when an item has no own minimum.
const LOW_STOCK_QTY: i64 = 5;

/// How pressing an item is, most pressing first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Urgent,
    Soon,
    Note,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AttentionKind {
    /// First in every severity: a craft's records are missing everywhere else.
    /// `subject` is the craft.
    UnreadableData,
    /// Next: without a backup everything else can be lost.
    Backup,
    /// Records in BillCraft or BuchCraft (`subject`) that a company outside
    /// Austria does not see in its figures.
    UncountedRecords,
    ShortRunway,
    WorkingTimeFindings,
    OverdueInvoice,
    WaitingRun,
    ExpiredContract,
    LowStock,
    HighPriorityTask,
    ContractRenewal,
    AccountsAtRisk,
    ExpenseClaims,
    LeaveRequests,
    OpenTickets,
    DraftInvoices,
}

/// One thing to act on. `message` is complete English text; the other fields
/// carry the same facts for callers that word or translate it themselves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AttentionItem {
    pub severity: Severity,
    pub kind: AttentionKind,
    /// Record id, or empty when the item sums up several records.
    pub id: String,
    /// Name of the record: client, contract, task or product.
    pub subject: String,
    /// Days late (overdue, expired) or days left (renewal).
    pub days: Option<i64>,
    /// Number of records, or units left in stock.
    pub count: Option<i64>,
    pub amount_cents: Option<i64>,
    pub message: String,
}

impl AttentionItem {
    fn new(severity: Severity, kind: AttentionKind, message: String) -> Self {
        Self {
            severity,
            kind,
            id: String::new(),
            subject: String::new(),
            days: None,
            count: None,
            amount_cents: None,
            message,
        }
    }
}

fn parse_day(raw: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(raw.get(..10)?, "%Y-%m-%d").ok()
}

fn client_label(clients: &[Client], id: &str) -> String {
    match clients.iter().find(|c| c.id == id) {
        Some(c) if c.company.is_empty() => c.name.clone(),
        Some(c) => c.company.clone(),
        None => id.to_string(),
    }
}

/// "1 day", "3 days".
fn plural(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl SmbEngine {
    /// Everything the active role should look at, most pressing first.
    pub fn attention(&self) -> Vec<AttentionItem> {
        self.attention_from(&self.compute_summary())
    }

    /// [`Self::attention`] for a summary that is already at hand.
    pub fn attention_from(&self, summary: &LedgerSummary) -> Vec<AttentionItem> {
        let role = self.role();
        let today = self.today();
        let money = |cents: i64| format_money(cents, self.ws.currency);
        let view = self.workspace_view();
        let mut out = Vec::new();

        if role.has(Permission::ViewCockpit) {
            self.runway_item(summary, &mut out);
        }
        if role.has(Permission::ViewInvoices) {
            // BillCraft knows its customers by name; SMBCraft may not have
            // them as clients.
            let billed: HashMap<String, String> = self
                .book_links()
                .and_then(|l| {
                    fleet::bill_invoices(l.db_dir.as_deref(), &["issued", "overdue"])
                        .ok()
                        .flatten()
                })
                .unwrap_or_default()
                .into_iter()
                .filter(|r| !r.customer_name.is_empty())
                .map(|r| (r.id, r.customer_name))
                .collect();
            let (mut drafts, mut draft_cents) = (0, 0);
            for inv in &view.invoices {
                match inv.status {
                    InvoiceStatus::Paid => {}
                    InvoiceStatus::Draft => {
                        drafts += 1;
                        draft_cents += inv.amount_cents;
                    }
                    InvoiceStatus::Sent => {
                        let Some(late) = parse_day(&inv.due_date).map(|d| (today - d).num_days())
                        else {
                            continue;
                        };
                        if late <= 0 {
                            continue;
                        }
                        let client = billed
                            .get(&inv.id)
                            .cloned()
                            .unwrap_or_else(|| client_label(&view.clients, &inv.client_id));
                        let reminders = i64::from(inv.reminder_count);
                        let mut item = AttentionItem::new(
                            if late > URGENT_LATE_DAYS {
                                Severity::Urgent
                            } else {
                                Severity::Soon
                            },
                            AttentionKind::OverdueInvoice,
                            format!(
                                "Invoice {} ({client}) is {} overdue: {}, {}",
                                inv.id,
                                plural(late, "day", "days"),
                                money(inv.amount_cents),
                                plural(reminders, "reminder", "reminders"),
                            ),
                        );
                        item.id = inv.id.clone();
                        item.subject = client;
                        item.days = Some(late);
                        item.count = Some(reminders);
                        item.amount_cents = Some(inv.amount_cents);
                        out.push(item);
                    }
                }
            }
            if drafts > 0 {
                let mut item = AttentionItem::new(
                    Severity::Note,
                    AttentionKind::DraftInvoices,
                    format!(
                        "{} not sent yet: {}",
                        plural(drafts, "draft invoice", "draft invoices"),
                        money(draft_cents)
                    ),
                );
                item.count = Some(drafts);
                item.amount_cents = Some(draft_cents);
                out.push(item);
            }
        }
        if role.has(Permission::ViewContracts) {
            for contract in &view.contracts {
                if contract.status != ContractStatus::Active {
                    continue;
                }
                let Some(left) = parse_day(&contract.renewal_date).map(|d| (d - today).num_days())
                else {
                    continue;
                };
                if left > RENEWAL_WINDOW_DAYS {
                    continue;
                }
                let (kind, days, when) = if left < 0 {
                    (
                        AttentionKind::ExpiredContract,
                        -left,
                        format!("ended {} ago", plural(-left, "day", "days")),
                    )
                } else {
                    (
                        AttentionKind::ContractRenewal,
                        left,
                        format!("renews in {}", plural(left, "day", "days")),
                    )
                };
                let mut item = AttentionItem::new(
                    Severity::Soon,
                    kind,
                    format!(
                        "Contract {} ({}) {when}: {}",
                        contract.id,
                        contract.title,
                        money(contract.value_cents)
                    ),
                );
                item.id = contract.id.clone();
                item.subject = contract.title.clone();
                item.days = Some(days);
                item.amount_cents = Some(contract.value_cents);
                out.push(item);
            }
        }
        if role.has(Permission::ViewTasks) {
            for task in &view.tasks {
                if task.done || task.priority != TaskPriority::High {
                    continue;
                }
                let mut item = AttentionItem::new(
                    Severity::Soon,
                    AttentionKind::HighPriorityTask,
                    format!("High-priority task {} is open: {}", task.id, task.title),
                );
                item.id = task.id.clone();
                item.subject = task.title.clone();
                out.push(item);
            }
        }
        if role.has(Permission::ViewCatalog) {
            for (id, name, left) in self.low_stock() {
                let mut item = AttentionItem::new(
                    if left <= 0 {
                        Severity::Urgent
                    } else {
                        Severity::Soon
                    },
                    AttentionKind::LowStock,
                    format!("Low stock {id} ({name}): {left} left"),
                );
                item.id = id;
                item.subject = name;
                item.count = Some(left);
                out.push(item);
            }
        }
        if role.has(Permission::EditWorkflows) {
            for run in &self.ws.workflow_runs {
                let reason = match run.status {
                    RunStatus::AwaitingApproval => "waits for approval",
                    RunStatus::AwaitingAi => "waits for an AI answer",
                    _ => continue,
                };
                if !covers(role, run.workflow.run_as) {
                    continue;
                }
                let mut item = AttentionItem::new(
                    Severity::Soon,
                    AttentionKind::WaitingRun,
                    format!("Workflow \"{}\" {reason} ({})", run.workflow.name, run.id),
                );
                item.id = run.id.clone();
                item.subject = run.workflow.name.clone();
                out.push(item);
            }
        }
        self.linked_items(summary, &mut out);
        self.uncounted_items(&mut out);
        self.backup_items(&mut out);

        out.sort_by(|a, b| {
            (a.severity, a.kind)
                .cmp(&(b.severity, b.kind))
                .then_with(|| match a.kind {
                    // Fewest days left first; otherwise the longest wait first.
                    AttentionKind::ContractRenewal => a.days.cmp(&b.days),
                    _ => b.days.cmp(&a.days),
                })
                .then_with(|| b.amount_cents.cmp(&a.amount_cents))
                .then_with(|| a.id.cmp(&b.id))
        });
        out
    }

    fn runway_item(&self, summary: &LedgerSummary, out: &mut Vec<AttentionItem>) {
        let (cash, burn) = (summary.total_cash_cents, summary.monthly_burn_cents);
        if self.ws.accounts.is_empty() || burn <= 0 || cash >= burn.saturating_mul(6) {
            return;
        }
        let days = (cash.max(0) as i128 * 30 / burn as i128) as i64;
        let mut item = AttentionItem::new(
            if cash < burn.saturating_mul(3) {
                Severity::Urgent
            } else {
                Severity::Soon
            },
            AttentionKind::ShortRunway,
            format!(
                "Cash lasts about {} at the recent spending of {} a month",
                plural(days, "day", "days"),
                format_money(burn, self.ws.currency)
            ),
        );
        item.days = Some(days);
        item.amount_cents = Some(cash);
        out.push(item);
    }

    /// Items at or below their minimum: id, name, units left.
    fn low_stock(&self) -> Vec<(String, String, i64)> {
        match self.craft_links() {
            Some(links) => fleet::stock_low(links.db_dir.as_deref(), 0)
                .ok()
                .flatten()
                .unwrap_or_default()
                .into_iter()
                .map(|r| (r.sku, r.name, r.qty_on_hand))
                .collect(),
            None => self
                .ws
                .products
                .iter()
                .filter(|p| p.stock_qty <= LOW_STOCK_QTY)
                .map(|p| (p.sku.clone(), p.name.clone(), p.stock_qty))
                .collect(),
        }
    }

    /// What is wrong with the backup. Nothing for the demo company, and
    /// nothing without a database: there is no data of the user's to lose.
    fn backup_items(&self, out: &mut Vec<AttentionItem>) {
        let Some((smb_db, _)) = self.home.as_ref().filter(|_| self.links.is_some()) else {
            return;
        };
        if self.ws.demo || !self.role().has(Permission::AdminReset) {
            return;
        }
        for problem in backup_state::problems_for(smb_db, chrono::Utc::now()) {
            let severity = if problem.kind.urgent() {
                Severity::Urgent
            } else {
                Severity::Soon
            };
            let mut item = AttentionItem::new(
                severity,
                AttentionKind::Backup,
                problem.kind.text().to_string(),
            );
            item.subject = problem.place.map_or("", backup_state::Place::text).into();
            out.push(item);
        }
    }

    pub(crate) fn backup_status(&self) -> Result<serde_json::Value, SmbError> {
        let state = match &self.home {
            Some((smb_db, _)) => backup_state::BackupState::load(&backup_state::path_for(smb_db))?,
            // Records in memory only: nothing is backed up.
            None => backup_state::BackupState::default(),
        };
        Ok(state.report(chrono::Utc::now()))
    }

    /// Records BillCraft and BuchCraft hold from when this company had
    /// Austrian books, or entered there directly: other currency, other VAT.
    fn uncounted_items(&self, out: &mut Vec<AttentionItem>) {
        let Some(links) = self.craft_links().filter(|_| !self.keeps_austrian_books()) else {
            return;
        };
        let role = self.role();
        for (permission, craft, count, one, many) in [
            (
                Permission::ViewInvoices,
                "BillCraft",
                self.billcraft_invoices(links).map(|v| v.len()),
                "invoice",
                "invoices",
            ),
            (
                Permission::ViewExpenses,
                "BuchCraft",
                Self::buchcraft_expenses(links).map(|v| v.len()),
                "expense",
                "expenses",
            ),
        ] {
            let count = count.map_or(0, |n| i64::try_from(n).unwrap_or(i64::MAX));
            if count == 0 || !role.has(permission) {
                continue;
            }
            let mut item = AttentionItem::new(
                Severity::Soon,
                AttentionKind::UncountedRecords,
                format!(
                    "{} in {craft} not in your figures: {craft} works in EUR with Austrian VAT only",
                    plural(count, one, many)
                ),
            );
            item.subject = craft.into();
            item.count = Some(count);
            out.push(item);
        }
    }

    /// Counts from the crafts whose records SMBCraft does not hold itself,
    /// and every craft that cannot be read.
    fn linked_items(&self, summary: &LedgerSummary, out: &mut Vec<AttentionItem>) {
        let Some(links) = self.craft_links() else {
            return;
        };
        let role = self.role();
        let status = fleet::collect_status(links.db_dir.as_deref(), role);
        let mut unreadable = summary.unreadable.clone();
        for u in status.unreadable {
            if !unreadable.iter().any(|known| known.craft == u.craft) {
                unreadable.push(u);
            }
        }
        for u in unreadable {
            let permission = match u.craft.as_str() {
                "BillCraft" => Permission::ViewInvoices,
                "BuchCraft" | "SpendCraft" => Permission::ViewExpenses,
                "ContractCraft" => Permission::ViewContracts,
                "StockCraft" => Permission::ViewCatalog,
                "TaskCraft" | "DeskCraft" => Permission::ViewTasks,
                "GainCraft" => Permission::ViewClients,
                "AssetCraft" => Permission::ViewAssets,
                _ => Permission::ViewTeam,
            };
            if !role.has(permission) {
                continue;
            }
            let mut item = AttentionItem::new(
                Severity::Urgent,
                AttentionKind::UnreadableData,
                format!("{}. Its records are missing from all figures.", u.reason),
            );
            item.subject = u.craft;
            out.push(item);
        }
        let kpis = status.kpis;
        for (permission, severity, kind, count, one, many) in [
            (
                Permission::ViewTeam,
                Severity::Urgent,
                AttentionKind::WorkingTimeFindings,
                kpis.team_azg_violations,
                "open working-time finding in TeamCraft",
                "open working-time findings in TeamCraft",
            ),
            (
                Permission::ViewTeam,
                Severity::Soon,
                AttentionKind::LeaveRequests,
                kpis.team_pending_leave,
                "leave request to decide in TeamCraft",
                "leave requests to decide in TeamCraft",
            ),
            (
                Permission::ViewExpenses,
                Severity::Soon,
                AttentionKind::ExpenseClaims,
                kpis.spend_pending_claims,
                "expense claim to approve in SpendCraft",
                "expense claims to approve in SpendCraft",
            ),
            (
                Permission::ViewClients,
                Severity::Soon,
                AttentionKind::AccountsAtRisk,
                kpis.gain_at_risk,
                "client account at risk in GainCraft",
                "client accounts at risk in GainCraft",
            ),
            (
                Permission::ViewTasks,
                Severity::Note,
                AttentionKind::OpenTickets,
                kpis.desk_open_tickets,
                "open support ticket in DeskCraft",
                "open support tickets in DeskCraft",
            ),
        ] {
            let count = i64::try_from(count).unwrap_or(i64::MAX);
            if count == 0 || !role.has(permission) {
                continue;
            }
            let mut item = AttentionItem::new(severity, kind, plural(count, one, many));
            item.count = Some(count);
            out.push(item);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::Role;

    fn engine_on(day: &str) -> SmbEngine {
        let mut engine = SmbEngine::new_with_demo();
        engine.set_today(parse_day(day));
        engine
    }

    fn of(items: &[AttentionItem], kind: AttentionKind) -> Vec<&AttentionItem> {
        items.iter().filter(|i| i.kind == kind).collect()
    }

    #[test]
    fn an_invoice_is_listed_only_once_it_is_late_and_paying_it_clears_it() {
        let mut engine = engine_on("2026-11-01");
        for inv in &mut engine.ws.invoices {
            inv.status = InvoiceStatus::Sent;
            inv.due_date = "2026-11-10".into();
        }
        assert!(of(&engine.attention(), AttentionKind::OverdueInvoice).is_empty());

        engine.set_today(parse_day("2026-11-11"));
        let sent = engine.ws.invoices.len();
        let late = engine.attention();
        let late = of(&late, AttentionKind::OverdueInvoice);
        assert_eq!(late.len(), sent);
        assert!(late.iter().all(|i| i.severity == Severity::Soon));

        engine.set_today(parse_day("2027-02-01"));
        let id = engine.ws.invoices[0].id.clone();
        assert!(engine.attention()[0].severity == Severity::Urgent);
        assert!(engine
            .execute(crate::Command::MarkInvoicePaid { id: id.clone() })
            .is_ok());
        assert!(engine.attention().iter().all(|i| i.id != id));
    }

    #[test]
    fn the_most_pressing_items_come_first() {
        let items = engine_on("2026-12-20").attention();
        assert!(items.len() > 1);
        assert!(items.windows(2).all(|w| w[0].severity <= w[1].severity));
    }

    #[test]
    fn a_role_sees_only_its_own_areas() {
        let mut engine = engine_on("2027-02-01");
        engine.ws.products[0].stock_qty = 0;
        engine.set_role(Role::Stockroom);
        let items = engine.attention();
        assert!(!of(&items, AttentionKind::LowStock).is_empty());
        for kind in [
            AttentionKind::OverdueInvoice,
            AttentionKind::DraftInvoices,
            AttentionKind::ShortRunway,
            AttentionKind::ExpiredContract,
        ] {
            assert!(of(&items, kind).is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn a_contract_is_listed_near_its_renewal_and_after_it() {
        let mut engine = engine_on("2026-06-01");
        for c in &mut engine.ws.contracts {
            c.status = ContractStatus::Active;
            c.renewal_date = "2026-12-31".into();
        }
        assert!(of(&engine.attention(), AttentionKind::ContractRenewal).is_empty());
        engine.set_today(parse_day("2026-12-20"));
        assert!(!of(&engine.attention(), AttentionKind::ContractRenewal).is_empty());
        engine.set_today(parse_day("2027-01-05"));
        assert!(!of(&engine.attention(), AttentionKind::ExpiredContract).is_empty());
    }
}
