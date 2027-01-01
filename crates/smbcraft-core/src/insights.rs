//! Aggregations behind the dashboards: cash flow by month, receivables aging,
//! category and client rollups, task and onboarding completion. Pure and
//! free of UI code, so the desktop app, the CLI and MCP share one result
//! (`Command::Insights`).

use crate::model::{ContractStatus, Expense, InvoiceStatus, SmbWorkspace, TaskPriority};
use chrono::{Datelike, NaiveDate};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub fn parse_date(raw: &str) -> Option<NaiveDate> {
    let s = raw.trim();
    let head = s.get(..10).unwrap_or(s);
    NaiveDate::parse_from_str(head, "%Y-%m-%d").ok()
}

/// Average spending per month in cents over the 90 days up to `today`. Books
/// younger than that are averaged over the months they cover, so one month of
/// data is not divided by three. Future-dated and undated expenses are left out.
pub fn monthly_burn(expenses: &[Expense], today: NaiveDate) -> i64 {
    let dated: Vec<(i64, i64)> = expenses
        .iter()
        .filter_map(|e| Some(((today - parse_date(&e.date)?).num_days(), e.amount_cents)))
        .filter(|(age, _)| *age >= 0)
        .collect();
    let Some(oldest) = dated.iter().map(|(age, _)| *age).max() else {
        return 0;
    };
    let months = (oldest / 30 + 1).clamp(1, 3);
    let recent: i64 = dated
        .iter()
        .filter(|(age, _)| *age < 90)
        .map(|(_, cents)| cents)
        .sum();
    recent / months
}

/// Monthly cash flow in cents. Invoices are bucketed by due date (the model
/// has no payment date); expenses by expense date. `keys` are (year, month).
pub struct MonthlyFlow {
    pub keys: Vec<(i32, u32)>,
    pub paid: Vec<i64>,
    pub due: Vec<i64>,
    pub expenses: Vec<i64>,
}

/// The `months` calendar months ending at the later of `today` and the latest
/// dated record, so forward-dated invoices stay visible. A record more than a
/// year ahead (usually a mistyped year) does not move the window.
pub fn monthly_flow(ws: &SmbWorkspace, months: usize, today: NaiveDate) -> MonthlyFlow {
    let months = months.clamp(1, 120);
    let latest = ws
        .invoices
        .iter()
        .filter_map(|i| parse_date(&i.due_date))
        .chain(ws.expenses.iter().filter_map(|e| parse_date(&e.date)))
        .filter(|d| (*d - today).num_days() <= 366)
        .max()
        .map_or(today, |d| d.max(today));
    let mut keys = Vec::with_capacity(months);
    let (mut y, mut m) = (latest.year(), latest.month());
    for _ in 0..months {
        keys.push((y, m));
        if m == 1 {
            y -= 1;
            m = 12;
        } else {
            m -= 1;
        }
    }
    keys.reverse();
    let idx = |d: NaiveDate| keys.iter().position(|k| *k == (d.year(), d.month()));
    let mut paid = vec![0; keys.len()];
    let mut due = vec![0; keys.len()];
    let mut expenses = vec![0; keys.len()];
    for inv in &ws.invoices {
        if let Some(i) = parse_date(&inv.due_date).and_then(idx) {
            if inv.status == InvoiceStatus::Paid {
                paid[i] += inv.amount_cents;
            } else {
                due[i] += inv.amount_cents;
            }
        }
    }
    for e in &ws.expenses {
        if let Some(i) = parse_date(&e.date).and_then(idx) {
            expenses[i] += e.amount_cents;
        }
    }
    MonthlyFlow {
        keys,
        paid,
        due,
        expenses,
    }
}

pub const AGING_LABELS: [&str; 4] = [
    "Not yet due",
    "1-30 days late",
    "31-60 days late",
    "60+ days late",
];

/// Sent, unpaid invoices by days past due: not yet due, 1-30, 31-60, over 60.
/// Undated invoices count as not yet due. A draft was never sent, so nobody
/// owes it: drafts are left out, as in the summary's outstanding figure.
pub fn receivables_aging(ws: &SmbWorkspace, today: NaiveDate) -> [i64; 4] {
    let mut b = [0i64; 4];
    for inv in ws
        .invoices
        .iter()
        .filter(|i| i.status == InvoiceStatus::Sent)
    {
        let late = parse_date(&inv.due_date)
            .map(|d| (today - d).num_days())
            .unwrap_or(i64::MIN);
        let slot = match late {
            d if d <= 0 => 0,
            1..=30 => 1,
            31..=60 => 2,
            _ => 3,
        };
        b[slot] += inv.amount_cents;
    }
    b
}

/// Totals grouped by a key, largest first.
fn grouped<I: Iterator<Item = (String, i64)>>(items: I) -> Vec<(String, i64)> {
    let mut map: BTreeMap<String, i64> = BTreeMap::new();
    for (k, v) in items {
        let key = if k.trim().is_empty() {
            "Uncategorised".to_string()
        } else {
            k
        };
        *map.entry(key).or_default() += v;
    }
    let mut out: Vec<_> = map.into_iter().collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

pub fn expenses_by_category(ws: &SmbWorkspace) -> Vec<(String, i64)> {
    grouped(
        ws.expenses
            .iter()
            .map(|e| (e.category.clone(), e.amount_cents)),
    )
}

pub fn assets_by_category(ws: &SmbWorkspace) -> Vec<(String, i64)> {
    grouped(
        ws.assets
            .iter()
            .map(|a| (a.category.clone(), a.value_cents)),
    )
}

pub fn contracts_by_status(ws: &SmbWorkspace) -> Vec<(String, i64)> {
    grouped(
        ws.contracts
            .iter()
            .map(|c| (c.status.label().to_string(), c.value_cents)),
    )
}

/// (deductible, non-deductible) expense totals.
pub fn deductible_split(ws: &SmbWorkspace) -> (i64, i64) {
    ws.expenses.iter().fold((0, 0), |(d, n), e| {
        if e.deductible {
            (d + e.amount_cents, n)
        } else {
            (d, n + e.amount_cents)
        }
    })
}

pub fn client_name(ws: &SmbWorkspace, id: &str) -> String {
    ws.clients
        .iter()
        .find(|c| c.id == id)
        .map(|c| {
            if c.company.trim().is_empty() {
                c.name.clone()
            } else {
                c.company.clone()
            }
        })
        .unwrap_or_else(|| id.to_string())
}

/// Revenue and commitments for one client, in cents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientValue {
    pub name: String,
    pub paid: i64,
    pub open: i64,
    pub active_contracts: i64,
}

/// Per client totals, largest overall first.
pub fn client_revenue(ws: &SmbWorkspace) -> Vec<ClientValue> {
    let mut out: Vec<ClientValue> = ws
        .clients
        .iter()
        .map(|c| {
            let (paid, open) =
                ws.invoices
                    .iter()
                    .filter(|i| i.client_id == c.id)
                    .fold((0, 0), |(p, o), i| {
                        if i.status == InvoiceStatus::Paid {
                            (p + i.amount_cents, o)
                        } else {
                            (p, o + i.amount_cents)
                        }
                    });
            let active_contracts = ws
                .contracts
                .iter()
                .filter(|k| k.client_id == c.id && k.status == ContractStatus::Active)
                .map(|k| k.value_cents)
                .sum();
            ClientValue {
                name: client_name(ws, &c.id),
                paid,
                open,
                active_contracts,
            }
        })
        .collect();
    out.sort_by_key(|r| std::cmp::Reverse(r.paid + r.open + r.active_contracts));
    out
}

/// Cash and burn per saved snapshot, oldest first, plus the live position.
pub fn cash_trend(
    ws: &SmbWorkspace,
    live_cash: i64,
    live_burn: i64,
) -> (Vec<String>, Vec<i64>, Vec<i64>) {
    let mut labels = Vec::new();
    let mut cash = Vec::new();
    let mut burn = Vec::new();
    for s in &ws.snapshots {
        labels.push(s.created_at.get(..10).unwrap_or(&s.created_at).to_string());
        cash.push(s.cash_cents);
        burn.push(s.burn_cents);
    }
    labels.push("Now".into());
    cash.push(live_cash);
    burn.push(live_burn);
    (labels, cash, burn)
}

pub const PRIORITY_LABELS: [&str; 3] = ["High", "Medium", "Low"];

/// Open and done task counts per priority, High first.
pub fn tasks_by_priority(ws: &SmbWorkspace) -> [(usize, usize); 3] {
    let mut out = [(0, 0); 3];
    for t in &ws.tasks {
        let i = match t.priority {
            TaskPriority::High => 0,
            TaskPriority::Medium => 1,
            TaskPriority::Low => 2,
        };
        if t.done {
            out[i].1 += 1;
        } else {
            out[i].0 += 1;
        }
    }
    out
}

/// Share of tasks done, 0..=1. An empty list counts as fully done.
pub fn task_completion(ws: &SmbWorkspace) -> f32 {
    if ws.tasks.is_empty() {
        return 1.0;
    }
    ws.tasks.iter().filter(|t| t.done).count() as f32 / ws.tasks.len() as f32
}

/// Share of onboarding steps done across active members, 0..=1.
pub fn onboarding_completion(ws: &SmbWorkspace) -> f32 {
    let (done, total) = ws
        .members
        .iter()
        .filter(|m| m.active)
        .flat_map(|m| m.onboarding_steps.iter())
        .fold((0usize, 0usize), |(d, t), s| {
            (d + usize::from(s.done), t + 1)
        });
    if total == 0 {
        1.0
    } else {
        done as f32 / total as f32
    }
}

fn pairs(v: &[(String, i64)]) -> Value {
    Value::Array(
        v.iter()
            .map(|(k, c)| json!({ "label": k, "cents": c }))
            .collect(),
    )
}

/// Everything above as one JSON document, for `Command::Insights`.
pub fn insights_json(
    ws: &SmbWorkspace,
    months: usize,
    today: NaiveDate,
    live_cash: i64,
    live_burn: i64,
) -> Value {
    let flow = monthly_flow(ws, months, today);
    let aging = receivables_aging(ws, today);
    let (ded, non) = deductible_split(ws);
    let (trend_labels, trend_cash, trend_burn) = cash_trend(ws, live_cash, live_burn);
    let prio = tasks_by_priority(ws);
    json!({
        "as_of": today.format("%Y-%m-%d").to_string(),
        "monthly_flow": flow.keys.iter().enumerate().map(|(i, (y, m))| json!({
            "month": format!("{y:04}-{m:02}"),
            "paid_cents": flow.paid[i],
            "due_cents": flow.due[i],
            "expense_cents": flow.expenses[i],
        })).collect::<Vec<_>>(),
        "receivables_aging": AGING_LABELS.iter().zip(aging).map(|(l, c)| json!({ "bucket": l, "cents": c })).collect::<Vec<_>>(),
        "expenses_by_category": pairs(&expenses_by_category(ws)),
        "deductible_cents": ded,
        "non_deductible_cents": non,
        "assets_by_category": pairs(&assets_by_category(ws)),
        "contracts_by_status": pairs(&contracts_by_status(ws)),
        "clients": client_revenue(ws).iter().map(|c| json!({
            "name": c.name,
            "paid_cents": c.paid,
            "open_cents": c.open,
            "active_contract_cents": c.active_contracts,
        })).collect::<Vec<_>>(),
        "cash_trend": trend_labels.iter().zip(trend_cash.iter().zip(trend_burn.iter())).map(|(l, (c, b))| json!({
            "label": l, "cash_cents": c, "burn_cents": b,
        })).collect::<Vec<_>>(),
        "tasks_by_priority": PRIORITY_LABELS.iter().zip(prio).map(|(p, (open, done))| json!({
            "priority": p, "open": open, "done": done,
        })).collect::<Vec<_>>(),
        "task_completion": task_completion(ws),
        "onboarding_completion": onboarding_completion(ws),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SmbEngine;

    fn d(s: &str) -> NaiveDate {
        parse_date(s).unwrap_or_default()
    }

    #[test]
    fn aging_buckets_cover_every_sent_invoice_and_no_draft() {
        let engine = SmbEngine::new_with_demo();
        let ws = &engine.ws;
        assert!(ws.invoices.iter().any(|i| i.status == InvoiceStatus::Draft));
        let unpaid: i64 = ws
            .invoices
            .iter()
            .filter(|i| i.status == InvoiceStatus::Sent)
            .map(|i| i.amount_cents)
            .sum();
        for today in ["2026-01-01", "2026-12-10", "2027-01-20", "2027-06-01"] {
            let b = receivables_aging(ws, d(today));
            assert_eq!(b.iter().sum::<i64>(), unpaid, "{today}");
        }
        let early = receivables_aging(ws, d("2026-01-01"));
        let late = receivables_aging(ws, d("2027-06-01"));
        assert!(late[3] > early[3], "invoices should age into 60+");
    }

    #[test]
    fn monthly_flow_window_keeps_forward_dated_records() {
        let engine = SmbEngine::new_with_demo();
        let ws = &engine.ws;
        let f = monthly_flow(ws, 6, d("2026-01-15"));
        assert_eq!(f.keys.len(), 6);
        let total_inv: i64 = ws.invoices.iter().map(|i| i.amount_cents).sum();
        let total_exp: i64 = ws.expenses.iter().map(|e| e.amount_cents).sum();
        assert_eq!(
            f.paid.iter().sum::<i64>() + f.due.iter().sum::<i64>(),
            total_inv
        );
        assert_eq!(f.expenses.iter().sum::<i64>(), total_exp);
        assert!(f.keys.windows(2).all(|w| w[0] < w[1]), "months ascending");
    }

    #[test]
    fn a_mistyped_year_does_not_push_this_month_off_the_chart() {
        let mut engine = SmbEngine::new_with_demo();
        engine.ws.invoices[0].due_date = "2126-11-10".into();
        let f = monthly_flow(&engine.ws, 6, d("2026-12-22"));
        assert_eq!(f.keys.last(), Some(&(2026, 12)));
    }

    #[test]
    fn category_rollup_preserves_total_and_sorts_descending() {
        let engine = SmbEngine::new_with_demo();
        let cats = expenses_by_category(&engine.ws);
        let total: i64 = engine.ws.expenses.iter().map(|e| e.amount_cents).sum();
        assert_eq!(cats.iter().map(|c| c.1).sum::<i64>(), total);
        assert!(cats.windows(2).all(|w| w[0].1 >= w[1].1));
    }

    #[test]
    fn unparseable_dates_never_panic() {
        assert!(parse_date("").is_none());
        assert!(parse_date("2026-13-40").is_none());
        assert!(parse_date("ünïcødé-garbage").is_none());
        assert!(parse_date("2026-11-04T09:00:00Z").is_some());
    }
}
