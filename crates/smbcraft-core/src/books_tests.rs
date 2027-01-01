//! What SMBCraft says when an embedded craft's database cannot be read, and
//! whose books a company outside Austria uses.

use crate::attention::{AttentionItem, AttentionKind, Severity};
use crate::{dispatch, Command, CraftLinks, SmbEngine};
use serde_json::Value;
use std::path::PathBuf;

const DATABASES: [(&str, &str); 5] = [
    ("BillCraft", "billcraft.db"),
    ("BuchCraft", "buchcraft.db"),
    ("ContractCraft", "contractcraft.db"),
    ("StockCraft", "stockcraft.db"),
    ("TaskCraft", "taskcraft.db"),
];

struct Company {
    dir: PathBuf,
    engine: SmbEngine,
}

impl Drop for Company {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Company {
    /// An empty company with one client, linked to an empty folder.
    fn new() -> Result<Self, String> {
        let dir =
            std::env::temp_dir().join(format!("smbcraft-books-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut engine = SmbEngine::new_empty();
        engine.set_craft_links(Some(CraftLinks {
            db_dir: Some(dir.clone()),
            bus_root: dir.join("bus"),
        }));
        let mut c = Self { dir, engine };
        c.ok(Command::AddClient {
            id: Some("cli_a".into()),
            name: "Ada".into(),
            company: None,
            email: None,
            notes: None,
        })?;
        Ok(c)
    }

    fn run(&mut self, cmd: Command) -> Value {
        dispatch(&mut self.engine, cmd)
    }

    fn ok(&mut self, cmd: Command) -> Result<Value, String> {
        let res = self.run(cmd);
        if res["ok"] == true {
            Ok(res["data"].clone())
        } else {
            Err(res.to_string())
        }
    }

    fn settle_in(&mut self, country: &str, currency: Option<&str>) -> Result<(), String> {
        self.ok(Command::SetJurisdiction {
            country: country.into(),
            currency: currency.map(Into::into),
        })
        .map(drop)
    }

    fn invoice(&mut self) -> Result<Value, String> {
        self.ok(Command::AddInvoice {
            id: None,
            client_id: "cli_a".into(),
            title: "Work".into(),
            amount_cents: 120_000,
            due_date: None,
            tax: None,
            net: None,
        })
        .map(|d| d["invoice"].clone())
    }

    fn expense(&mut self) -> Result<Value, String> {
        self.ok(Command::AddExpense {
            id: None,
            vendor: "Host".into(),
            category: "Software".into(),
            amount_cents: 12_000,
            date: None,
            deductible: None,
            notes: None,
            tax: None,
            vendor_country: None,
        })
        .map(|d| d["expense"].clone())
    }

    fn damage(&self, file: &str) -> Result<(), String> {
        std::fs::write(self.dir.join(file), vec![0x5a; 8192]).map_err(|e| e.to_string())
    }

    fn warnings(&self, kind: AttentionKind) -> Vec<AttentionItem> {
        let mut items = self.engine.attention();
        items.retain(|i| i.kind == kind);
        items
    }
}

#[test]
fn a_damaged_database_is_an_error_and_not_an_empty_list() -> Result<(), String> {
    let mut c = Company::new()?;
    c.invoice()?;
    c.damage("billcraft.db")?;

    for cmd in [
        Command::ListInvoices,
        Command::Summary,
        Command::ExecutiveCockpit,
        Command::SaveSnapshot { note: None },
        Command::ExportCsv {
            entity: "Invoices".into(),
        },
        // The client still has an invoice, even if it cannot be seen now.
        Command::DeleteClient { id: "cli_a".into() },
    ] {
        let label = format!("{cmd:?}");
        let res = c.run(cmd);
        assert_eq!(res["ok"], false, "{label}: {res}");
        let error = res["error"].as_str().unwrap_or_default();
        assert!(error.contains("BillCraft"), "{label}: {error}");
    }
    // What does not depend on BillCraft keeps working.
    c.ok(Command::ListTasks)?;
    c.ok(Command::ListClients)?;

    let warnings = c.warnings(AttentionKind::UnreadableData);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0].subject, "BillCraft");
    assert_eq!(warnings[0].severity, Severity::Urgent);
    let context = c.ok(Command::AssistantContext)?.to_string();
    assert!(context.contains("BillCraft"), "{context}");
    assert!(!context.contains("Outstanding"), "{context}");
    Ok(())
}

#[test]
fn every_linked_database_reports_damage() -> Result<(), String> {
    for (craft, file) in DATABASES {
        let mut c = Company::new()?;
        c.damage(file)?;
        let res = c.run(match craft {
            "BillCraft" => Command::ListInvoices,
            "BuchCraft" => Command::ListExpenses,
            "ContractCraft" => Command::ListContracts,
            "StockCraft" => Command::ListProducts,
            _ => Command::ListTasks,
        });
        assert_eq!(res["ok"], false, "{craft}: {res}");
        assert!(res["error"].to_string().contains(craft), "{craft}: {res}");
        let named: Vec<String> = c
            .warnings(AttentionKind::UnreadableData)
            .into_iter()
            .map(|i| i.subject)
            .collect();
        assert_eq!(named, [craft]);
    }
    Ok(())
}

#[test]
fn crafts_not_used_yet_are_empty_and_no_problem() -> Result<(), String> {
    let mut c = Company::new()?;
    assert_eq!(c.ok(Command::Summary)?["outstanding_cents"], 0);
    assert!(c.warnings(AttentionKind::UnreadableData).is_empty());
    Ok(())
}

#[test]
fn conditions_do_not_fire_on_figures_that_cannot_be_read() -> Result<(), String> {
    let c = Company::new()?;
    let today = c.engine.today();
    assert_eq!(c.engine.workflow_metrics(today)["outstanding_cents"], 0);
    c.damage("billcraft.db")?;
    let metrics = c.engine.workflow_metrics(today);
    assert!(metrics["outstanding_cents"].is_null(), "{metrics}");
    let source = crate::workflows::Source::DraftInvoices;
    assert!(c.engine.workflow_source(&source, today).is_err());
    Ok(())
}

#[test]
fn companies_outside_austria_get_their_currency_and_no_austrian_vat() -> Result<(), String> {
    for (country, currency, expected) in [
        ("US", None, "USD"),
        ("UK", None, "GBP"),
        ("UK", Some("EUR"), "EUR"),
        ("AT", Some("USD"), "USD"),
    ] {
        let mut c = Company::new()?;
        c.settle_in(country, currency)?;
        let inv = c.invoice()?;
        assert_eq!(inv["currency"], expected, "{country}: {inv}");
        assert_eq!(inv["amount_cents"], 120_000);
        assert!(inv["tax_cents"].is_null(), "{country}: {inv}");
        let exp = c.expense()?;
        assert_eq!(exp["currency"], expected, "{country}: {exp}");
        assert_eq!(exp["amount_cents"], 12_000, "{country}: {exp}");

        let id = inv["id"].as_str().unwrap_or_default().to_string();
        c.ok(Command::SendInvoice { id: id.clone() })?;
        assert_eq!(c.ok(Command::Summary)?["outstanding_cents"], 120_000);
        c.ok(Command::MarkInvoicePaid { id })?;
        let s = c.ok(Command::Summary)?;
        assert_eq!(s["paid_revenue_cents"], 120_000);
        assert_eq!(s["total_expenses_cents"], 12_000);
        for file in ["billcraft.db", "buchcraft.db"] {
            assert!(!c.dir.join(file).exists(), "{country} wrote to {file}");
        }
    }
    Ok(())
}

#[test]
fn austrian_companies_keep_using_billcraft_and_buchcraft() -> Result<(), String> {
    let mut c = Company::new()?;
    let inv = c.invoice()?;
    assert_eq!(inv["currency"], "EUR");
    assert_eq!(inv["tax_cents"], 20_000);
    c.expense()?;
    assert!(c.dir.join("billcraft.db").exists());
    assert!(c.dir.join("buchcraft.db").exists());
    assert!(c.engine.ws.invoices.is_empty() && c.engine.ws.expenses.is_empty());
    Ok(())
}

#[test]
fn records_left_in_the_austrian_books_are_named_and_not_added_up() -> Result<(), String> {
    let mut c = Company::new()?;
    c.invoice()?;
    c.expense()?;
    assert!(c.warnings(AttentionKind::UncountedRecords).is_empty());
    c.settle_in("US", None)?;
    let s = c.ok(Command::Summary)?;
    assert_eq!(s["outstanding_cents"], 0, "euros are not dollars: {s}");
    let left = c.warnings(AttentionKind::UncountedRecords);
    let named: Vec<(&str, Option<i64>)> =
        left.iter().map(|i| (i.subject.as_str(), i.count)).collect();
    assert_eq!(named, [("BillCraft", Some(1)), ("BuchCraft", Some(1))]);
    Ok(())
}
