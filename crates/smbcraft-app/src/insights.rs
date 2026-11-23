//! Chart data for the views. The aggregations live in
//! `smbcraft_core::insights` (shared with the CLI and MCP through
//! `Command::Insights`); this module only adds localized month labels and
//! the tuple shapes the views use.

use crate::context::AppLocale;
use chrono::NaiveDate;
use smbcraft_core::model::SmbWorkspace;

pub use smbcraft_core::insights::{
    assets_by_category, cash_trend, client_name, contracts_by_status, deductible_split,
    expenses_by_category, onboarding_completion, parse_date, receivables_aging, task_completion,
    tasks_by_priority, AGING_LABELS,
};

pub fn month_label(locale: AppLocale, y: i32, m: u32) -> String {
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

/// Monthly cash flow in cents with display labels.
pub struct MonthlyFlow {
    pub labels: Vec<String>,
    pub paid: Vec<i64>,
    pub due: Vec<i64>,
    pub expenses: Vec<i64>,
}

pub fn monthly_flow(
    ws: &SmbWorkspace,
    months: usize,
    today: NaiveDate,
    locale: AppLocale,
) -> MonthlyFlow {
    let f = smbcraft_core::insights::monthly_flow(ws, months, today);
    MonthlyFlow {
        labels: f
            .keys
            .iter()
            .map(|(y, m)| month_label(locale, *y, *m))
            .collect(),
        paid: f.paid,
        due: f.due,
        expenses: f.expenses,
    }
}

/// Per client: (name, paid cents, unpaid cents, active contract cents).
pub fn client_revenue(ws: &SmbWorkspace) -> Vec<(String, i64, i64, i64)> {
    smbcraft_core::insights::client_revenue(ws)
        .into_iter()
        .map(|c| (c.name, c.paid, c.open, c.active_contracts))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_labels_follow_the_locale() {
        assert_ne!(
            month_label(AppLocale::English, 2026, 3),
            month_label(AppLocale::Deutsch, 2026, 3)
        );
        assert!(month_label(AppLocale::Deutsch, 2026, 12).starts_with("Dez"));
        assert_eq!(
            month_label(AppLocale::English, 2026, 0),
            month_label(AppLocale::English, 2026, 1)
        );
    }
}
