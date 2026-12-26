//! Plain-text business context for the assistant (`Command::AssistantContext`).
//!
//! Only sections the active role may view are included, so asking a model a
//! question as Stockroom never sends invoices or salaries anywhere. Lists are
//! capped so the context stays a predictable size.

use crate::auth::Permission;
use crate::insights::client_name;
use crate::model::format_money;
use crate::SmbEngine;
use std::fmt::Write as _;

/// Rows per list section.
pub const MAX_ROWS: usize = 40;

/// Build the context block for the active role.
pub fn context(engine: &SmbEngine) -> String {
    let role = engine.role();
    let view = engine.workspace_view();
    let ws: &crate::model::SmbWorkspace = &view;
    let cur = ws.currency;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Business: {}. Jurisdiction: {}. Viewer role: {}. Amounts are in {}.",
        ws.title,
        ws.jurisdiction.label(),
        role.label(),
        cur.code()
    );

    // Without a craft's records every total would be wrong: say so instead.
    let unreadable = engine.unreadable_crafts();
    if !unreadable.is_empty() {
        let _ = writeln!(
            out,
            "\n## Data that cannot be read\nThe records below leave these out and the totals are left out. They are unknown, not zero: do not state or estimate them."
        );
        for u in &unreadable {
            let _ = writeln!(out, "- {}", u.craft);
        }
    }

    if role.has(Permission::ViewDashboard) {
        let s = engine.compute_summary();
        if unreadable.is_empty() {
            let _ = writeln!(
            out,
            "\n## Summary\nPaid revenue {} | Outstanding {} | Expenses {} (deductible {}) | Net cashflow {} | Active contracts {} | Bank cash {} | Asset value {} | Clients {} | Open tasks {} | Active team {}",
            format_money(s.paid_revenue_cents, cur),
            format_money(s.outstanding_cents, cur),
            format_money(s.total_expenses_cents, cur),
            format_money(s.deductible_expenses_cents, cur),
            format_money(s.net_cashflow_cents, cur),
            format_money(s.active_contract_value_cents, cur),
            format_money(s.total_cash_cents, cur),
            format_money(s.total_asset_value_cents, cur),
            s.client_count,
            s.open_task_count,
            s.active_member_count,
        );
        }
        let attention = engine.attention();
        if !attention.is_empty() {
            let _ = writeln!(out, "\n## Needs attention ({})", attention.len());
            for item in attention.iter().take(MAX_ROWS) {
                let _ = writeln!(out, "- {}", item.message);
            }
        }
        if role.has(Permission::ViewTeam) && !ws.shareholders.is_empty() {
            let total_shares: u64 = ws.shareholders.iter().map(|sh| sh.shares).sum();
            let _ = writeln!(
                out,
                "\n## Cap Table ({} founders/shareholders, {} total shares)",
                ws.shareholders.len(),
                total_shares
            );
            for sh in ws.shareholders.iter().take(MAX_ROWS) {
                let pct = if total_shares == 0 {
                    0.0
                } else {
                    (sh.shares as f64 / total_shares as f64) * 100.0
                };
                let _ = writeln!(
                    out,
                    "- {} ({}) | {} shares ({:.1}%) | {}m/{}m cliff | 83(b): {}",
                    sh.name,
                    sh.role,
                    sh.shares,
                    pct,
                    sh.vesting_months,
                    sh.cliff_months,
                    if sh.eighty_three_b_filed {
                        "filed"
                    } else {
                        "not filed"
                    }
                );
            }
        }
        let sample_emp = crate::founding::estimate_employer_cost(ws.jurisdiction, 300_000, false);
        let grants = crate::founding::grants_for(ws.jurisdiction);
        let grant_names: Vec<&str> = grants.iter().map(|g| g.name).collect();
        let _ = writeln!(
            out,
            "\n## Startup Hiring & Grants ({})\nEmployer cost rule: {}x payments/yr (+{}% above naive 12x gross). Available non-dilutive grants: {}. Craft Bus recorded events: {}.",
            ws.jurisdiction.label(),
            sample_emp.payments_per_year,
            sample_emp.hidden_uplift_pct,
            grant_names.join(", "),
            ws.shop_imports.len(),
        );
    }
    if role.has(Permission::ViewCockpit) && unreadable.is_empty() {
        let c = engine.compute_cockpit();
        let _ = writeln!(out, "\n## Executive briefing");
        let _ = writeln!(out, "{}", c["briefing"].as_str().unwrap_or(""));
        if let Some(risks) = c["risks"].as_array() {
            for r in risks.iter().filter_map(|r| r.as_str()) {
                let _ = writeln!(out, "- Risk: {r}");
            }
        }
    }
    if role.has(Permission::ViewClients) {
        section(&mut out, "Clients", ws.clients.len());
        for c in ws.clients.iter().take(MAX_ROWS) {
            let _ = writeln!(out, "- {} | {} | {} | {}", c.id, c.name, c.company, c.email);
        }
    }
    if role.has(Permission::ViewInvoices) {
        section(&mut out, "Invoices", ws.invoices.len());
        for i in ws.invoices.iter().take(MAX_ROWS) {
            let _ = writeln!(
                out,
                "- {} | {} | client {} | {} | {} | due {}",
                i.id,
                i.title,
                client_name(ws, &i.client_id),
                format_money(i.amount_cents, cur),
                i.status.label(),
                i.due_date
            );
        }
    }
    if role.has(Permission::ViewExpenses) {
        section(&mut out, "Expenses", ws.expenses.len());
        for e in ws.expenses.iter().take(MAX_ROWS) {
            let _ = writeln!(
                out,
                "- {} | {} | {} | {} | {} | {}",
                e.id,
                e.date,
                e.vendor,
                e.category,
                format_money(e.amount_cents, cur),
                if e.deductible {
                    "deductible"
                } else {
                    "not deductible"
                }
            );
        }
    }
    if role.has(Permission::ViewContracts) {
        section(&mut out, "Contracts", ws.contracts.len());
        for k in ws.contracts.iter().take(MAX_ROWS) {
            let _ = writeln!(
                out,
                "- {} | {} | client {} | {} | {} | renews {}",
                k.id,
                k.title,
                client_name(ws, &k.client_id),
                format_money(k.value_cents, cur),
                k.status.label(),
                k.renewal_date
            );
        }
    }
    if role.has(Permission::ViewAccounts) {
        section(&mut out, "Bank accounts", ws.accounts.len());
        for a in ws.accounts.iter().take(MAX_ROWS) {
            let _ = writeln!(
                out,
                "- {} | {} | {} | {}",
                a.id,
                a.name,
                a.institution,
                format_money(a.balance_cents, cur)
            );
        }
    }
    if role.has(Permission::ViewTasks) {
        section(&mut out, "Tasks", ws.tasks.len());
        for t in ws.tasks.iter().take(MAX_ROWS) {
            let _ = writeln!(
                out,
                "- {} | {} | {} | {} | {}",
                t.id,
                t.title,
                t.project,
                t.priority.label(),
                if t.done { "done" } else { "open" }
            );
        }
    }
    if role.has(Permission::ViewTeam) {
        section(&mut out, "Team", ws.members.len());
        for m in ws.members.iter().take(MAX_ROWS) {
            let done = m.onboarding_steps.iter().filter(|s| s.done).count();
            let _ = writeln!(
                out,
                "- {} | {} | {} | {} | onboarding {}/{} | {}",
                m.id,
                m.name,
                m.role,
                m.department,
                done,
                m.onboarding_steps.len(),
                if m.active { "active" } else { "inactive" }
            );
        }
    }
    if role.has(Permission::ViewAssets) {
        section(&mut out, "Assets", ws.assets.len());
        for a in ws.assets.iter().take(MAX_ROWS) {
            let _ = writeln!(
                out,
                "- {} | {} | {} | {} | assigned to {}",
                a.id,
                a.name,
                a.category,
                format_money(a.value_cents, cur),
                if a.assigned_to.trim().is_empty() {
                    "nobody"
                } else {
                    &a.assigned_to
                }
            );
        }
    }
    if role.has(Permission::ViewCatalog) {
        section(&mut out, "Catalog", ws.products.len());
        for p in ws.products.iter().take(MAX_ROWS) {
            let _ = writeln!(
                out,
                "- {} | {} | {} | stock {}",
                p.sku,
                p.name,
                format_money(p.unit_price_cents, cur),
                p.stock_qty
            );
        }
    }
    if role.has(Permission::ViewWiki) {
        section(&mut out, "SOPs", ws.wiki_pages.len());
        for w in ws.wiki_pages.iter().take(MAX_ROWS) {
            let _ = writeln!(out, "- {} ({})", w.title, w.category);
        }
    }
    out
}

fn section(out: &mut String, title: &str, total: usize) {
    if total > MAX_ROWS {
        let _ = writeln!(out, "\n## {title} (first {MAX_ROWS} of {total})");
    } else {
        let _ = writeln!(out, "\n## {title} ({total})");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::Role;

    #[test]
    fn context_only_contains_sections_the_role_may_view() {
        let mut engine = SmbEngine::new_with_demo();
        let ceo = context(&engine);
        assert!(ceo.contains("## Invoices") && ceo.contains("## Summary"));

        engine.set_role(Role::Stockroom);
        let stock = context(&engine);
        for hidden in [
            "## Invoices",
            "## Summary",
            "## Bank accounts",
            "## Executive briefing",
            "## Team",
        ] {
            assert!(!stock.contains(hidden), "stockroom context leaks {hidden}");
        }
        assert!(stock.contains("## Catalog"));
        assert!(stock.len() < ceo.len());
    }

    #[test]
    fn long_lists_are_capped() {
        let mut engine = SmbEngine::new_with_demo();
        let base = engine.ws.tasks[0].clone();
        for i in 0..(MAX_ROWS + 25) {
            let mut t = base.clone();
            t.id = format!("t_cap_{i}");
            engine.ws.tasks.push(t);
        }
        let ctx = context(&engine);
        let listed = ctx.lines().filter(|l| l.starts_with("- t_cap_")).count();
        assert!(listed <= MAX_ROWS);
        assert!(ctx.contains(&format!("first {MAX_ROWS} of")));
    }
}
