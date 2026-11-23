//! Pure aggregations behind the charts. No egui here, so these are easy to
//! test and can move into smbcraft-core as commands later.

use crate::context::AppLocale;
use chrono::{Datelike, NaiveDate};
use smbcraft_core::model::{ContractStatus, InvoiceStatus, SmbWorkspace};
use std::collections::BTreeMap;

pub fn parse_date(raw: &str) -> Option<NaiveDate> {
    let s = raw.trim();
    let head = s.get(..10).unwrap_or(s);
    NaiveDate::parse_from_str(head, "%Y-%m-%d").ok()
}

fn month_key(d: NaiveDate) -> (i32, u32) {
    (d.year(), d.month())
}

fn month_label(locale: AppLocale, y: i32, m: u32) -> String {
    const EN: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const DE: [&str; 12] = [
        "Jän", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez",
    ];
    let names = match locale {
        AppLocale::English => EN,
        AppLocale::Deutsch => DE,
    };
    let idx = (m.clamp(1, 12) - 1) as usize;
    format!("{} {:02}", names[idx], y.rem_euclid(100))
}

/// Monthly cash flow in cents. Invoices are bucketed by due date (the model
/// has no payment date); expenses by expense date.
pub struct MonthlyFlow {
    pub labels: Vec<String>,
    pub paid: Vec<i64>,
    pub due: Vec<i64>,
    pub expenses: Vec<i64>,
}

/// The `months` calendar months ending at the later of `today` and the latest
/// dated record, so forward-dated invoices stay visible.
pub fn monthly_flow(
    ws: &SmbWorkspace,
    months: usize,
    today: NaiveDate,
    locale: AppLocale,
) -> MonthlyFlow {
    let latest = ws
        .invoices
        .iter()
        .filter_map(|i| parse_date(&i.due_date))
        .chain(ws.expenses.iter().filter_map(|e| parse_date(&e.date)))
        .max()
        .map_or(today, |d| d.max(today));
    let mut keys = Vec::with_capacity(months);
    let (mut y, mut m) = month_key(latest);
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
    let idx = |d: NaiveDate| keys.iter().position(|k| *k == month_key(d));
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
    let labels = keys
        .iter()
        .map(|(y, m)| month_label(locale, *y, *m))
        .collect();
    MonthlyFlow {
        labels,
        paid,
        due,
        expenses,
    }
}

/// Unpaid invoices by days past due: not yet due, 1-30, 31-60, over 60.
/// Undated invoices count as not yet due.
pub fn receivables_aging(ws: &SmbWorkspace, today: NaiveDate) -> [i64; 4] {
    let mut b = [0i64; 4];
    for inv in ws
        .invoices
        .iter()
        .filter(|i| i.status != InvoiceStatus::Paid)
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

pub const AGING_LABELS: [&str; 4] = [
    "Not yet due",
    "1-30 days late",
    "31-60 days late",
    "60+ days late",
];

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

/// Per client: (name, paid cents, unpaid cents, active contract cents).
pub fn client_revenue(ws: &SmbWorkspace) -> Vec<(String, i64, i64, i64)> {
    let mut out: Vec<(String, i64, i64, i64)> = ws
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
            let contracts = ws
                .contracts
                .iter()
                .filter(|k| k.client_id == c.id && k.status == ContractStatus::Active)
                .map(|k| k.value_cents)
                .sum();
            (client_name(ws, &c.id), paid, open, contracts)
        })
        .collect();
    out.sort_by_key(|r| std::cmp::Reverse(r.1 + r.2 + r.3));
    out
}

pub fn contracts_by_status(ws: &SmbWorkspace) -> Vec<(String, i64)> {
    grouped(
        ws.contracts
            .iter()
            .map(|c| (c.status.label().to_string(), c.value_cents)),
    )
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

/// Open and done task counts per priority, High first.
pub fn tasks_by_priority(ws: &SmbWorkspace) -> [(usize, usize); 3] {
    use smbcraft_core::model::TaskPriority as P;
    let mut out = [(0, 0); 3];
    for t in &ws.tasks {
        let i = match t.priority {
            P::High => 0,
            P::Medium => 1,
            P::Low => 2,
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

#[cfg(test)]
mod tests {
    use super::*;
    use smbcraft_core::SmbEngine;

    fn d(s: &str) -> NaiveDate {
        parse_date(s).unwrap_or_default()
    }

    #[test]
    fn aging_buckets_cover_every_unpaid_invoice() {
        let engine = SmbEngine::new_with_demo();
        let ws = &engine.ws;
        let unpaid: i64 = ws
            .invoices
            .iter()
            .filter(|i| i.status != InvoiceStatus::Paid)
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
        let f = monthly_flow(ws, 6, d("2026-01-15"), AppLocale::English);
        assert_eq!(f.labels.len(), 6);
        let total_inv: i64 = ws.invoices.iter().map(|i| i.amount_cents).sum();
        let total_exp: i64 = ws.expenses.iter().map(|e| e.amount_cents).sum();
        assert_eq!(
            f.paid.iter().sum::<i64>() + f.due.iter().sum::<i64>(),
            total_inv
        );
        assert_eq!(f.expenses.iter().sum::<i64>(), total_exp);
        assert!(f.paid.len() == 6 && f.due.len() == 6 && f.expenses.len() == 6);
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
