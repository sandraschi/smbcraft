//! Multi-jurisdiction company founding guide & workspace bootstrapper for
//! Austria (AT), United Kingdom (UK), and United States (US).
//!
//! Orientation only -- not legal, tax, or accounting advice. Founders should
//! confirm entity choice, tax elections, and filings with a local Notar /
//! Steuerberater / Solicitor / CPA.

use crate::model::{
    format_money, Account, CurrencyCode, ExecutiveSnapshot, InvoiceStatus, Jurisdiction,
    ShareholderGrant, SmbWorkspace, TaskItem, TaskPriority, WikiPage,
};
use crate::{today_iso, SmbEngine};
use serde::Serialize;

// The founding knowledge (legal forms and checklists, 14x employer cost,
// convertible note dilution, grant programs) lives in `craft_biz::founding`,
// shared with SetupCraft, which owns the founding desk since 2026-12-16.
// SMBCraft keeps what needs its workspace: bootstrap and the exports.
pub use craft_biz::founding::{
    estimate_employer_cost, find_form, forms_for, grants_for, simulate_convertible_dilution,
    DilutionEstimate, EmployerCostEstimate, FounderMode, FoundingStep, GrantProgram,
    LegalFormGuide, GRANT_PROGRAMS, LEGAL_FORMS,
};

#[derive(Debug, Clone, Serialize)]
pub struct BootstrapReport {
    pub company_name: String,
    pub country: &'static str,
    pub currency: &'static str,
    pub form_id: &'static str,
    pub form_name: &'static str,
    pub tasks_created: usize,
    pub wiki_pages_created: usize,
}

/// Configure SMBCraft's jurisdiction/currency and populate founding tasks,
/// country-specific wiki playbooks, and an initial bank/capital account.
pub fn bootstrap_company(
    engine: &mut SmbEngine,
    company_name: &str,
    country: Jurisdiction,
    mode: FounderMode,
    form_id: &str,
    currency_override: Option<CurrencyCode>,
    reset_demo: bool,
) -> Result<BootstrapReport, String> {
    let clean_name = company_name.trim();
    if clean_name.is_empty() {
        return Err("Company name cannot be empty".into());
    }
    let form = find_form(form_id)
        .or_else(|| forms_for(country, mode).into_iter().next())
        .ok_or_else(|| format!("Unknown legal form '{form_id}'"))?;

    let currency = currency_override.unwrap_or_else(|| country.default_currency());

    if reset_demo {
        if engine.ws.demo {
            engine.snapshot_before_clearing();
        } else {
            engine.snapshot_for_undo();
        }
        engine.ws.clients.clear();
        engine.ws.invoices.clear();
        engine.ws.expenses.clear();
        engine.ws.contracts.clear();
        engine.ws.tasks.clear();
        engine.ws.accounts.clear();
        engine.ws.assets.clear();
        engine.ws.products.clear();
        engine.ws.snapshots.clear();
        engine.ws.time_entries.clear();
        engine.ws.wiki_pages.clear();
        engine.ws.founding_checklist_done.clear();
        engine.ws.shareholders.clear();
        if engine.ws.demo {
            // The rest of the demo company goes too, so that what is left
            // is the user's and no longer carries the demo mark. The bus
            // history stays: without it events would start workflows again.
            engine.ws.members.clear();
            engine.ws.time_entries.clear();
            engine.ws.bill_reminders.clear();
            engine.ws.workflow_runs.clear();
            engine.ws.demo = false;
        }
    } else {
        engine.snapshot_for_undo();
    }
    // Without a reset the user's own records stay, but never the demo's.
    engine.ws.drop_demo_records();

    engine.ws.title = format!("{clean_name} ({})", form.short_name);
    engine.ws.jurisdiction = country;
    engine.ws.currency = currency;

    let mut tasks_created = 0usize;
    for step in form.steps {
        let task_id = format!("fnd_{}", step.id);
        if !engine.ws.tasks.iter().any(|t| t.id == task_id) {
            engine.ws.tasks.push(TaskItem {
                id: task_id,
                title: format!("[{}] {} ({})", step.timing, step.title, step.authority),
                project: format!("Founding: {}", form.short_name),
                priority: if step.critical {
                    TaskPriority::High
                } else {
                    TaskPriority::Medium
                },
                done: false,
            });
            tasks_created += 1;
        }
    }

    let mut wiki_pages_created = 0usize;
    let playbook_id = format!("wiki_founding_{}", form.id);
    if !engine.ws.wiki_pages.iter().any(|w| w.id == playbook_id) {
        let mut body = format!(
            "# {} -- Founding Playbook ({})\n\n\
             Jurisdiction: {} | Currency: {}\n\
             Minimum Capital: {}\n\
             Liability: {}\n\
             Tax & Social: {}\n\
             Accounting: {}\n\n\
             Best for: {}\n\
             Watch out for: {}\n\n\
             ## Step-by-Step Checklist\n",
            clean_name,
            form.name,
            country.label(),
            currency.code(),
            form.min_capital,
            form.liability,
            form.tax_and_social,
            form.accounting,
            form.best_for,
            form.watch_outs
        );
        for (i, step) in form.steps.iter().enumerate() {
            body.push_str(&format!(
                "{}. **{}** ({} -- {})\n   {}\n",
                i + 1,
                step.title,
                step.authority,
                step.timing,
                step.detail
            ));
        }
        body.push_str(
            "\n> Orientation only -- not legal or tax advice. Verify filings with your local Notar, Steuerberater, Solicitor, or CPA.",
        );
        engine.ws.wiki_pages.push(WikiPage {
            id: playbook_id,
            title: format!("Founding Playbook: {} ({})", clean_name, form.short_name),
            category: "Founding & Legal".into(),
            body,
        });
        wiki_pages_created += 1;
    }

    if mode == FounderMode::StartupWithMates
        && !engine
            .ws
            .wiki_pages
            .iter()
            .any(|w| w.id == "wiki_founder_equity_ip")
    {
        engine.ws.wiki_pages.push(WikiPage {
            id: "wiki_founder_equity_ip".into(),
            title: "Co-Founder Equity, Vesting & IP Checklist".into(),
            category: "Founding & Legal".into(),
            body: "1. Agree equity split in writing BEFORE writing production code.\n\
                   2. Standard startup vesting: 4-year schedule with a 1-year cliff (no equity vests if a mate leaves in Year 1).\n\
                   3. Sign IP Assignment / PIIA transferring all pre-incorporation code, domains, and trademarks to the company.\n\
                   4. Define decision-making thresholds (unanimous vs majority) and bad-leaver buyout terms.\n\
                   5. US C-Corp founders: mail IRS Section 83(b) election within 30 days of stock grant!"
                .into(),
        });
        wiki_pages_created += 1;
    }

    if engine.ws.accounts.is_empty() {
        engine.ws.accounts.push(Account {
            id: "acc_operating".into(),
            name: format!("{} Operating Account", clean_name),
            institution: match country {
                Jurisdiction::Austria => "Austrian / SEPA Business Bank".into(),
                Jurisdiction::UnitedKingdom => "UK Business Bank".into(),
                Jurisdiction::UnitedStates => "US Business Checking".into(),
            },
            balance_cents: 0,
            currency: currency.code().into(),
        });
    }

    if mode == FounderMode::StartupWithMates && engine.ws.shareholders.is_empty() {
        let today = today_iso();
        engine.ws.shareholders.push(ShareholderGrant {
            id: "sh_founder_1".into(),
            name: "Founder 1 (You)".into(),
            role: "CEO / Co-Founder".into(),
            shares: 5_000_000,
            vesting_months: 48,
            cliff_months: 12,
            start_date: today.clone(),
            paid_in_cents: 250_000,
            eighty_three_b_filed: false,
        });
        engine.ws.shareholders.push(ShareholderGrant {
            id: "sh_founder_2".into(),
            name: "Founder 2 (Mate)".into(),
            role: "CTO / Co-Founder".into(),
            shares: 5_000_000,
            vesting_months: 48,
            cliff_months: 12,
            start_date: today,
            paid_in_cents: 250_000,
            eighty_three_b_filed: false,
        });
    }

    if engine.ws.snapshots.is_empty() {
        engine.ws.snapshots.push(ExecutiveSnapshot {
            id: "snp_founding".into(),
            created_at: today_iso(),
            cash_cents: 0,
            burn_cents: 0,
            runway_label: "Day 0".into(),
            open_risks: tasks_created,
            briefing: format!(
                "Initialized {} as {} ({}, {}). {} founding checklist tasks queued.",
                clean_name,
                form.short_name,
                country.code(),
                currency.code(),
                tasks_created
            ),
        });
    }

    let compliance_key = match country {
        Jurisdiction::Austria => "at_compliance_calendar",
        Jurisdiction::UnitedKingdom => "uk_compliance_calendar",
        Jurisdiction::UnitedStates => "us_compliance_calendar",
    };
    if !engine.ws.workflows.iter().any(|w| w.id == compliance_key) {
        if let Some(mut wf) = crate::workflows::template(compliance_key) {
            wf.id = compliance_key.into();
            wf.created_at = today_iso();
            engine.ws.workflows.push(wf);
        }
    }

    Ok(BootstrapReport {
        company_name: clean_name.to_string(),
        country: country.code(),
        currency: currency.code(),
        form_id: form.id,
        form_name: form.name,
        tasks_created,
        wiki_pages_created,
    })
}

/// Inputs from the SetupCraft Runway & Convertible Dilution simulators for
/// generating a printable Investor / Grant / Steuerberater briefing pack.
#[derive(Debug, Clone)]
pub struct StartupPackInput {
    pub founder_cash_cents: i64,
    pub angel_cents: i64,
    pub grant_cents: i64,
    pub hw_capex_cents: i64,
    pub opex_monthly_cents: i64,
    pub hire_gross_monthly_cents: i64,
    pub hire_count: i64,
    pub geringfuegig: bool,
    pub note_principal_cents: i64,
    pub note_cap_cents: i64,
    pub note_discount_pct: f64,
    pub note_pre_money_cents: i64,
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Render a self-contained printable HTML briefing pack (Cap Table, 14x Employer Cost,
/// Runway Shock, Convertible Dilution, and Jurisdiction Grant Checklist).
pub fn render_startup_pack_html(ws: &SmbWorkspace, inp: &StartupPackInput) -> String {
    use std::fmt::Write as _;
    let cur = ws.currency;
    let jur = ws.jurisdiction;
    let emp = estimate_employer_cost(jur, inp.hire_gross_monthly_cents, inp.geringfuegig);
    let monthly_payroll = emp
        .monthly_true_burn_cents
        .saturating_mul(inp.hire_count.max(0));
    let monthly_burn = monthly_payroll.saturating_add(inp.opex_monthly_cents);
    let net_cash = inp
        .founder_cash_cents
        .saturating_add(inp.angel_cents)
        .saturating_add(inp.grant_cents)
        .saturating_sub(inp.hw_capex_cents);
    let runway = if monthly_burn > 0 && net_cash > 0 {
        net_cash as f64 / monthly_burn as f64
    } else {
        0.0
    };
    let dil = simulate_convertible_dilution(
        inp.note_principal_cents,
        inp.note_cap_cents,
        inp.note_discount_pct,
        inp.note_pre_money_cents,
    );
    let total_shares: u64 = ws.shareholders.iter().map(|s| s.shares).sum();
    let mut out = String::with_capacity(4096);
    let _ = writeln!(
        out,
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <title>{} -- Startup Briefing Pack</title>\
         <style>body{{font-family:system-ui,sans-serif;max-width:900px;margin:24px auto;color:#111;line-height:1.45}}\
         h1,h2{{border-bottom:1px solid #ddd;padding-bottom:4px}}table{{width:100%;border-collapse:collapse;margin:10px 0 20px}}\
         th,td{{border:1px solid #ccc;padding:6px 8px;text-align:left;font-size:14px}}th{{background:#f5f5f5}}\
         .kpi{{display:inline-block;padding:8px 12px;margin:4px 8px 4px 0;border:1px solid #ccc;border-radius:6px}}</style></head><body>",
        html_escape(&ws.title)
    );
    let _ = writeln!(
        out,
        "<h1>{} -- Investor, Grant &amp; Steuerberater Pack</h1><p>Jurisdiction: <strong>{}</strong> | Currency: <strong>{}</strong></p>",
        html_escape(&ws.title),
        jur.label(),
        cur.code()
    );
    let _ = writeln!(
        out,
        "<h2>1. Runway &amp; True Employer Cost ({}x)</h2>\
         <div class=\"kpi\">Net Cash after HW CapEx: <strong>{}</strong></div>\
         <div class=\"kpi\">True Burn / mo: <strong>{}</strong></div>\
         <div class=\"kpi\">Runway: <strong>{:.1} months</strong></div>\
         <div class=\"kpi\">True Cost / Hire: <strong>{} / yr</strong> (+{}% vs 12x)</div>",
        emp.payments_per_year,
        format_money(net_cash, cur),
        format_money(monthly_burn, cur),
        runway,
        format_money(emp.annual_total_cents, cur),
        emp.hidden_uplift_pct
    );
    let _ = writeln!(
        out,
        "<h2>2. Wandeldarlehen / SAFE Dilution</h2>\
         <p>{} | Effective Val: <strong>{}</strong> | Angel Post-Money: <strong>{:.2}%</strong> | Founders Retain: <strong>{:.2}%</strong></p>",
        dil.conversion_mechanism,
        format_money(dil.effective_valuation_cents, cur),
        dil.angel_ownership_pct,
        dil.founders_retained_pct
    );
    let _ = writeln!(
        out,
        "<h2>3. Cap Table ({} shareholders, {} total shares)</h2>\
         <table><tr><th>Name</th><th>Role</th><th>Shares</th><th>Ownership</th><th>Vesting / Cliff</th><th>Paid-in</th></tr>",
        ws.shareholders.len(),
        total_shares
    );
    for sh in &ws.shareholders {
        let pct = if total_shares == 0 {
            0.0
        } else {
            (sh.shares as f64 / total_shares as f64) * 100.0
        };
        let _ = writeln!(
            out,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{:.2}%</td><td>{}m / {}m</td><td>{}</td></tr>",
            html_escape(&sh.name),
            html_escape(&sh.role),
            sh.shares,
            pct,
            sh.vesting_months,
            sh.cliff_months,
            format_money(sh.paid_in_cents, cur)
        );
    }
    let _ = writeln!(
        out,
        "</table><h2>4. Non-Dilutive Grants ({})</h2><ul>",
        jur.label()
    );
    for g in grants_for(jur) {
        let _ = writeln!(
            out,
            "<li><strong>{}</strong> ({}) -- {}: {}</li>",
            html_escape(g.name),
            html_escape(g.agency),
            html_escape(g.funding_range),
            html_escape(g.focus)
        );
    }
    let _ = writeln!(out, "</ul></body></html>");
    out
}

/// Export Cap Table as RFC-4180 CSV.
pub fn render_cap_table_csv(ws: &SmbWorkspace) -> String {
    use std::fmt::Write as _;
    let total_shares: u64 = ws.shareholders.iter().map(|s| s.shares).sum();
    let mut out = String::from(
        "id,name,role,shares,ownership_pct,vesting_months,cliff_months,start_date,paid_in_cents,eighty_three_b_filed\n",
    );
    for sh in &ws.shareholders {
        let pct = if total_shares == 0 {
            0.0
        } else {
            (sh.shares as f64 / total_shares as f64) * 100.0
        };
        let _ = writeln!(
            out,
            "{},\"{}\",\"{}\",{},{:.4},{},{},{},{},{}",
            sh.id,
            sh.name.replace('"', "\"\""),
            sh.role.replace('"', "\"\""),
            sh.shares,
            pct,
            sh.vesting_months,
            sh.cliff_months,
            sh.start_date,
            sh.paid_in_cents,
            sh.eighty_three_b_filed
        );
    }
    out
}

/// Export Austrian BMD/DATEV-compatible journal CSV with UVA (20% USt / Vorsteuer) summary rows.
pub fn render_at_uva_bmd_csv(ws: &SmbWorkspace) -> String {
    use std::fmt::Write as _;
    let mut out = String::from(
        "satzart;belegdatum;belegnr;konto;gegenkonto;buchungstext;betrag_eur;ust_pct;ust_eur\n",
    );
    let mut output_vat_cents: i64 = 0;
    let mut input_vat_cents: i64 = 0;
    for inv in &ws.invoices {
        if matches!(inv.status, InvoiceStatus::Paid | InvoiceStatus::Sent) {
            let vat = (inv.amount_cents * 20) / 120;
            output_vat_cents = output_vat_cents.saturating_add(vat);
            let _ = writeln!(
                out,
                "0;{};{};2000;4000;\"{}\";{:.2};20;{:.2}",
                inv.due_date,
                inv.id,
                inv.title.replace('"', "\"\""),
                inv.amount_cents as f64 / 100.0,
                vat as f64 / 100.0
            );
        }
    }
    for exp in &ws.expenses {
        let (vat_pct, vat) = if exp.deductible {
            (20, (exp.amount_cents * 20) / 120)
        } else {
            (0, 0)
        };
        input_vat_cents = input_vat_cents.saturating_add(vat);
        let _ = writeln!(
            out,
            "0;{};{};7000;3300;\"{} ({})\";{:.2};{};{:.2}",
            exp.date,
            exp.id,
            exp.vendor.replace('"', "\"\""),
            exp.category.replace('"', "\"\""),
            -(exp.amount_cents as f64 / 100.0),
            vat_pct,
            -(vat as f64 / 100.0)
        );
    }
    let zahllast = output_vat_cents.saturating_sub(input_vat_cents);
    let _ = writeln!(
        out,
        "UVA_SUMMARY;;;3500;2500;\"USt Zahllast (Output {:.2} - Vorsteuer {:.2})\";{:.2};20;{:.2}",
        output_vat_cents as f64 / 100.0,
        input_vat_cents as f64 / 100.0,
        zahllast as f64 / 100.0,
        zahllast as f64 / 100.0
    );
    out
}

/// Export an invoice as Austrian ebInterface 6.1 XML (B2G / B2B e-Rechnung).
pub fn render_ebinterface_xml(ws: &SmbWorkspace, invoice_id: &str) -> Result<String, String> {
    let inv = ws
        .invoices
        .iter()
        .find(|i| i.id == invoice_id)
        .ok_or_else(|| format!("invoice '{invoice_id}' not found"))?;
    let client_name = ws
        .clients
        .iter()
        .find(|c| c.id == inv.client_id)
        .map(|c| c.company.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Customer");
    let gross = inv.amount_cents as f64 / 100.0;
    let net = gross / 1.20;
    let vat = gross - net;
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <Invoice xmlns=\"http://www.ebinterface.at/schema/6p1/\" GeneratingSystem=\"SMBCraft 0.1.0\" DocumentType=\"Invoice\" InvoiceCurrency=\"{cur}\">\n\
           <InvoiceNumber>{id}</InvoiceNumber>\n\
           <InvoiceDate>{date}</InvoiceDate>\n\
           <Biller><Address><Name>{biller}</Name><Country CountryCode=\"{cc}\">{country}</Country></Address></Biller>\n\
           <InvoiceRecipient><Address><Name>{client}</Name></Address></InvoiceRecipient>\n\
           <Details><ItemList><ListLineItem>\n\
             <Description>{title}</Description>\n\
             <Quantity Unit=\"STK\">1</Quantity>\n\
             <UnitPrice>{net:.2}</UnitPrice>\n\
             <TaxItem><TaxableAmount>{net:.2}</TaxableAmount><TaxPercent TaxCategoryCode=\"S\">20</TaxPercent><TaxAmount>{vat:.2}</TaxAmount></TaxItem>\n\
             <LineItemAmount>{net:.2}</LineItemAmount>\n\
           </ListLineItem></ItemList></Details>\n\
           <Tax><TaxItem><TaxableAmount>{net:.2}</TaxableAmount><TaxPercent TaxCategoryCode=\"S\">20</TaxPercent><TaxAmount>{vat:.2}</TaxAmount></TaxItem></Tax>\n\
           <TotalGrossAmount>{gross:.2}</TotalGrossAmount>\n\
           <PayableAmount>{gross:.2}</PayableAmount>\n\
         </Invoice>\n",
        cur = ws.currency.code(),
        id = html_escape(&inv.id),
        date = html_escape(&inv.due_date),
        biller = html_escape(&ws.title),
        cc = ws.jurisdiction.code(),
        country = ws.jurisdiction.label(),
        client = html_escape(client_name),
        title = html_escape(&inv.title),
        net = net,
        vat = vat,
        gross = gross,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_three_jurisdictions_and_modes_have_guides_and_steps() {
        for c in Jurisdiction::ALL {
            for m in FounderMode::ALL {
                let forms = forms_for(c, m);
                assert!(!forms.is_empty(), "missing forms for {:?} {:?}", c, m);
                for f in forms {
                    assert!(!f.steps.is_empty(), "{} has no steps", f.id);
                }
            }
        }
    }

    #[test]
    fn bootstrap_company_configures_jurisdiction_currency_tasks_and_wiki() {
        let mut eng = SmbEngine::new_with_demo();
        let report = bootstrap_company(
            &mut eng,
            "Joe Shmoe Labs",
            Jurisdiction::UnitedStates,
            FounderMode::StartupWithMates,
            "us_de_ccorp",
            None,
            true,
        );
        assert!(report.is_ok());
        let r = report.unwrap_or_else(|_| BootstrapReport {
            company_name: String::new(),
            country: "",
            currency: "",
            form_id: "",
            form_name: "",
            tasks_created: 0,
            wiki_pages_created: 0,
        });
        assert_eq!(r.country, "US");
        assert_eq!(r.currency, "USD");
        assert!(r.tasks_created >= 5);
        assert_eq!(r.wiki_pages_created, 2);
        assert_eq!(eng.ws.jurisdiction, Jurisdiction::UnitedStates);
        assert_eq!(eng.ws.currency, CurrencyCode::Usd);
        assert!(eng.ws.tasks.iter().any(|t| t.title.contains("83(b)")));
        assert_eq!(eng.ws.shareholders.len(), 2);
        assert!(eng
            .ws
            .workflows
            .iter()
            .any(|w| w.id == "us_compliance_calendar"));
    }

    #[test]
    fn shareholder_vesting_respects_12_month_cliff_and_48_month_schedule() {
        let g = ShareholderGrant {
            id: "sh_1".into(),
            name: "Joe".into(),
            role: "CEO".into(),
            shares: 4_800_000,
            vesting_months: 48,
            cliff_months: 12,
            start_date: "2026-01-01".into(),
            paid_in_cents: 0,
            eighty_three_b_filed: true,
        };
        let d_6m = chrono::NaiveDate::from_ymd_opt(2026, 7, 1).unwrap_or_default();
        let d_12m = chrono::NaiveDate::from_ymd_opt(2027, 1, 1).unwrap_or_default();
        let d_24m = chrono::NaiveDate::from_ymd_opt(2028, 1, 1).unwrap_or_default();
        let d_60m = chrono::NaiveDate::from_ymd_opt(2031, 1, 1).unwrap_or_default();
        assert_eq!(g.vested_shares(d_6m), 0);
        assert_eq!(g.vested_shares(d_12m), 1_200_000);
        assert_eq!(g.vested_shares(d_24m), 2_400_000);
        assert_eq!(g.vested_shares(d_60m), 4_800_000);
    }

    #[test]
    fn austrian_14x_employer_cost_and_convertible_dilution_math() {
        // EUR 2,000/mo gross in Austria = 14 * 2,000 = 28,000 + 30.1% on-costs = 36,428/yr
        let at = estimate_employer_cost(Jurisdiction::Austria, 200_000, false);
        assert_eq!(at.payments_per_year, 14);
        assert_eq!(at.annual_gross_cents, 2_800_000);
        assert_eq!(at.annual_total_cents, 3_642_800);
        assert!(at.hidden_uplift_pct >= 50);

        let uk = estimate_employer_cost(Jurisdiction::UnitedKingdom, 300_000, false);
        assert_eq!(uk.payments_per_year, 12);
        assert_eq!(uk.hidden_uplift_pct, 18);

        // EUR 100k Wandeldarlehen @ EUR 1M cap vs EUR 2M priced round (20% discount -> 1.6M) => Cap wins
        let dil = simulate_convertible_dilution(10_000_000, 100_000_000, 20.0, 200_000_000);
        assert_eq!(dil.effective_valuation_cents, 100_000_000);
        assert!((dil.angel_ownership_pct - 9.09).abs() < 0.05);
        assert_eq!(dil.conversion_mechanism, "Valuation Cap applies");

        assert!(grants_for(Jurisdiction::Austria).len() >= 3);
        assert!(!grants_for(Jurisdiction::UnitedKingdom).is_empty());
        assert!(!grants_for(Jurisdiction::UnitedStates).is_empty());
    }

    #[test]
    fn tier2_exports_html_cap_table_uva_bmd_and_ebinterface_xml() {
        let eng = SmbEngine::new_with_demo();
        let inp = StartupPackInput {
            founder_cash_cents: 1_500_000,
            angel_cents: 10_000_000,
            grant_cents: 5_000_000,
            hw_capex_cents: 2_500_000,
            opex_monthly_cents: 180_000,
            hire_gross_monthly_cents: 200_000,
            hire_count: 1,
            geringfuegig: false,
            note_principal_cents: 10_000_000,
            note_cap_cents: 100_000_000,
            note_discount_pct: 20.0,
            note_pre_money_cents: 200_000_000,
        };
        let html = render_startup_pack_html(&eng.ws, &inp);
        assert!(html.contains("Investor, Grant &amp; Steuerberater Pack"));
        assert!(html.contains("FFG Basisprogramm"));

        let cap = render_cap_table_csv(&eng.ws);
        assert!(cap.starts_with("id,name,role,shares,ownership_pct"));

        let uva = render_at_uva_bmd_csv(&eng.ws);
        assert!(uva.contains("UVA_SUMMARY"));
        assert!(uva.contains("USt Zahllast"));

        if let Some(first_inv) = eng.ws.invoices.first() {
            let xml = render_ebinterface_xml(&eng.ws, &first_inv.id);
            assert!(xml.is_ok());
            let xml = xml.unwrap_or_default();
            assert!(xml.contains("http://www.ebinterface.at/schema/6p1/"));
            assert!(xml.contains(&first_inv.id));
        }
    }
}
