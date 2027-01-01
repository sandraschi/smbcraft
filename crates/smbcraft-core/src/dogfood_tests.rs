//! What a first day with real data needs from SMBCraft alone: your company
//! and a client's address set by command so an invoice can be issued, the tax
//! treatment an invoice names, and the tax key an expense gets from its
//! category and the vendor's country. Each engine is linked to its own empty
//! folder, so BillCraft and BuchCraft start with nothing.

use crate::{dispatch, Command, CraftLinks, SmbEngine};
use chrono::NaiveDate;
use serde_json::{json, Value};
use std::path::PathBuf;

struct Fresh {
    dir: PathBuf,
    engine: SmbEngine,
}

impl Drop for Fresh {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn fresh() -> Result<Fresh, String> {
    let dir = std::env::temp_dir().join(format!(
        "smbcraft-dogfood-{}",
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut engine = SmbEngine::new_with_demo();
    engine.set_today(NaiveDate::from_ymd_opt(2026, 12, 1));
    engine.set_craft_links(Some(CraftLinks {
        db_dir: Some(dir.clone()),
        bus_root: dir.join("bus"),
    }));
    Ok(Fresh { dir, engine })
}

fn ok(e: &mut SmbEngine, cmd: Command) -> Result<Value, String> {
    let r = dispatch(e, cmd);
    if r["ok"] == true {
        Ok(r["data"].clone())
    } else {
        Err(r.to_string())
    }
}

/// The error text of a command that must be refused.
fn refused(e: &mut SmbEngine, cmd: Command) -> Result<String, String> {
    let r = dispatch(e, cmd);
    if r["ok"] == false {
        Ok(r["error"].as_str().unwrap_or_default().to_string())
    } else {
        Err(format!("was not refused: {r}"))
    }
}

fn command(id: &str, params: Value) -> Result<Command, String> {
    crate::registry::parse(id, &params)
}

fn invoice(client: &str, amount_cents: i64, tax: Option<&str>, net: bool) -> Command {
    Command::AddInvoice {
        id: None,
        client_id: client.into(),
        title: "Workshop".into(),
        amount_cents,
        due_date: None,
        tax: tax.map(str::to_string),
        net: Some(net),
    }
}

fn expense(category: &str, amount_cents: i64, tax: Option<&str>, country: Option<&str>) -> Command {
    Command::AddExpense {
        id: None,
        vendor: "Vendor".into(),
        category: category.into(),
        amount_cents,
        date: None,
        deductible: None,
        notes: None,
        tax: tax.map(str::to_string),
        vendor_country: country.map(str::to_string),
    }
}

fn company() -> Result<Command, String> {
    command(
        "set_company_details",
        json!({"street": "Beispielgasse 1", "postcode": "1010", "city": "Wien", "country": "at",
               "uid": "ATU 12345678", "legal_form": "Einzelunternehmen"}),
    )
}

fn address(client: &str, country: &str, uid: Option<&str>) -> Command {
    Command::SetClientAddress {
        id: client.into(),
        street: "Musterweg 2".into(),
        postcode: "1040".into(),
        city: "Wien".into(),
        country: country.into(),
        uid: uid.map(str::to_string),
    }
}

#[test]
fn an_invoice_is_issued_and_paid_with_smbcraft_commands_only() -> Result<(), String> {
    let mut f = fresh()?;
    let e = &mut f.engine;
    let draft = ok(e, invoice("cli_tuw", 150_000, None, false))?;
    let id = draft["invoice"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let send = || Command::SendInvoice { id: id.clone() };

    // Nothing about the company is known yet: the refusal names the command.
    let why = refused(e, send())?;
    assert!(why.contains("set_company_details"), "{why}");
    assert!(!why.contains("Store error"), "{why}");
    let before = ok(e, Command::CompanyDetails)?;
    assert_eq!(before["can_issue_invoices"], false, "{before}");

    let after = ok(e, company()?)?;
    assert_eq!(after["can_issue_invoices"], true, "{after}");
    assert_eq!(after["company"]["uid"], "ATU12345678");
    assert_eq!(after["company"]["country"], "AT");
    // The name came from the workspace; a later call changes only what it names.
    assert_eq!(after["company"]["name"], e.ws.title.as_str());
    let iban = ok(
        e,
        command(
            "set_company_details",
            json!({"iban": "AT61 1904 3002 3457 3201"}),
        )?,
    )?;
    assert_eq!(iban["company"]["street"], "Beispielgasse 1", "{iban}");
    assert_eq!(iban["company"]["iban"], "AT611904300234573201");

    // Above the small-invoice limit the client's address is needed too.
    let why = refused(e, send())?;
    assert!(why.contains("set_client_address"), "{why}");
    let incomplete = Command::SetClientAddress {
        id: "cli_tuw".into(),
        street: "Musterweg 2".into(),
        postcode: String::new(),
        city: "Wien".into(),
        country: "AT".into(),
        uid: None,
    };
    refused(e, incomplete)?;
    refused(e, address("cli_nobody", "AT", None))?;
    ok(e, address("cli_tuw", "at", None))?;

    // The draft was made before the address was known: sending picks it up.
    let sent = ok(e, send())?;
    assert_eq!(sent["invoice"]["status"], "Sent", "{sent}");
    assert_eq!(e.compute_summary().outstanding_cents, 150_000);
    let paid = ok(e, Command::MarkInvoicePaid { id: id.clone() })?;
    assert_eq!(paid["invoice"]["status"], "Paid", "{paid}");
    let s = e.compute_summary();
    assert_eq!((s.paid_revenue_cents, s.outstanding_cents), (150_000, 0));
    Ok(())
}

#[test]
fn an_invoice_carries_the_tax_treatment_it_names() -> Result<(), String> {
    let mut f = fresh()?;
    let e = &mut f.engine;
    let figures = |v: &Value| {
        let i = &v["invoice"];
        (
            i["net_cents"].as_i64().unwrap_or(-1),
            i["tax_cents"].as_i64().unwrap_or(-1),
            i["amount_cents"].as_i64().unwrap_or(-1),
        )
    };
    // Default: the amount is what the client pays, 20 % included.
    assert_eq!(
        figures(&ok(e, invoice("cli_tuw", 144_000, None, false))?),
        (120_000, 24_000, 144_000)
    );
    // Net: the same invoice entered from the other side.
    assert_eq!(
        figures(&ok(e, invoice("cli_tuw", 120_000, None, true))?),
        (120_000, 24_000, 144_000)
    );
    assert_eq!(
        figures(&ok(e, invoice("cli_tuw", 11_000, Some("10"), false))?),
        (10_000, 1_000, 11_000)
    );
    refused(e, invoice("cli_tuw", 11_000, Some("7"), false))?;

    // A German business: no Austrian VAT, and not without its VAT id.
    let why = refused(
        e,
        invoice("cli_storytold", 120_000, Some("reverse_charge"), false),
    )?;
    assert!(why.contains("VAT id"), "{why}");
    ok(e, address("cli_storytold", "DE", Some("DE 123456789")))?;
    let rc = ok(
        e,
        invoice("cli_storytold", 120_000, Some("reverse_charge"), false),
    )?;
    assert_eq!(figures(&rc), (120_000, 0, 120_000), "{rc}");
    // BillCraft accepts it as an invoice: note, VAT id and address are there.
    ok(e, company()?)?;
    let id = rc["invoice"]["id"].as_str().unwrap_or_default().to_string();
    let sent = ok(e, Command::SendInvoice { id })?;
    assert_eq!(sent["invoice"]["status"], "Sent", "{sent}");

    // An exempt small business charges no VAT, and cannot be made to.
    ok(
        e,
        command("set_company_details", json!({"small_business": true}))?,
    )?;
    assert_eq!(
        figures(&ok(e, invoice("cli_tuw", 50_000, None, false))?),
        (50_000, 0, 50_000)
    );
    refused(e, invoice("cli_tuw", 50_000, Some("20"), false))?;

    // Without BillCraft there is one amount and no tax to name.
    let mut own = SmbEngine::new_with_demo();
    refused(&mut own, invoice("cli_tuw", 11_000, Some("10"), false))?;
    refused(&mut own, invoice("cli_tuw", 11_000, None, true))?;
    refused(&mut own, Command::CompanyDetails)?;
    ok(&mut own, invoice("cli_tuw", 11_000, None, false))?;
    Ok(())
}

#[test]
fn an_expense_gets_the_tax_key_of_its_category_and_vendor_country() -> Result<(), String> {
    let mut f = fresh()?;
    let e = &mut f.engine;
    let booked = |v: &Value| {
        (
            v["account"].as_i64().unwrap_or(-1),
            v["tax_key"].as_str().unwrap_or("none").to_string(),
            v["expense"]["amount_cents"].as_i64().unwrap_or(-1),
        )
    };
    // A train ticket: travel, 10 % input tax, not office supplies at 20 %.
    let ticket = ok(e, expense("Travel", 7_980, None, None))?;
    assert_eq!(booked(&ticket), (7340, "V10".into(), 7_255), "{ticket}");
    assert_eq!(ticket["category_matched"], true);
    // "Taxi" is travel, not "tax".
    assert_eq!(booked(&ok(e, expense("Taxi", 1_100, None, None))?).0, 7340);
    // The caller knows better: fuel on a trip is 20 %.
    assert_eq!(
        booked(&ok(e, expense("Travel", 6_000, Some("20"), None))?),
        (7340, "V20".into(), 5_000)
    );

    // The same subscription from Austria and from the US.
    assert_eq!(
        booked(&ok(e, expense("Software", 2_400, None, None))?),
        (7650, "V20".into(), 2_000)
    );
    let us = ok(e, expense("Software", 2_400, None, Some("us")))?;
    assert_eq!(booked(&us), (7655, "RC20".into(), 2_400), "{us}");
    // A service from another EU country is reverse charge as well.
    assert_eq!(
        booked(&ok(e, expense("Legal advice", 50_000, None, Some("DE")))?),
        (7750, "RC20".into(), 50_000)
    );
    // Goods: intra-EU acquisition from the EU, import VAT from elsewhere.
    assert_eq!(
        booked(&ok(e, expense("Merchandise", 30_000, None, Some("DE")))?),
        (5000, "IGE20".into(), 30_000)
    );
    let import = ok(e, expense("Merchandise", 30_000, None, Some("CN")))?;
    assert_eq!(booked(&import), (5000, "none".into(), 30_000), "{import}");
    assert!(import["tax_why"]
        .as_str()
        .is_some_and(|w| w.contains("import VAT")));

    refused(e, expense("Software", 2_400, None, Some("Germany")))?;
    refused(e, expense("Software", 2_400, Some("19"), None))?;
    // Every draft is one BuchCraft can hold.
    let listed = ok(e, Command::ListExpenses)?;
    assert_eq!(listed["expenses"].as_array().map_or(0, Vec::len), 8);

    let mut own = SmbEngine::new_with_demo();
    refused(&mut own, expense("Software", 2_400, None, Some("US")))?;
    refused(&mut own, expense("Software", 2_400, Some("10"), None))?;
    ok(&mut own, expense("Software", 2_400, None, None))?;
    Ok(())
}

#[test]
fn a_bill_from_abroad_is_not_taxed_by_guessing() -> Result<(), String> {
    let mut f = fresh()?;
    let e = &mut f.engine;
    let key = |v: &Value| v["tax_key"].as_str().unwrap_or("none").to_string();
    // No keyword: goods or service is not known, so the caller has to say.
    let why = refused(e, expense("Marketing", 10_000, None, Some("IE")))?;
    assert!(why.contains("reverse_charge"), "{why}");
    let named = expense("Marketing", 10_000, Some("reverse_charge"), Some("IE"));
    assert_eq!(key(&ok(e, named)?), "RC20");
    // At home an unknown category still goes to 7600, and says so.
    let home = ok(e, expense("Marketing", 12_000, None, None))?;
    assert_eq!(
        (home["category_matched"].clone(), key(&home)),
        (json!(false), "V20".into())
    );
    // Taxed where they happen, or free of VAT: no reverse charge.
    for category in ["Hotel", "Office rent", "Bank fees", "Insurance", "Flight"] {
        let v = ok(e, expense(category, 20_000, None, Some("DE")))?;
        assert_eq!(key(&v), "none", "{category}: {v}");
    }
    assert_eq!(key(&ok(e, expense("Flight", 33_000, None, None))?), "none");
    Ok(())
}

#[test]
fn an_exempt_small_business_deducts_no_input_tax() -> Result<(), String> {
    let mut f = fresh()?;
    let e = &mut f.engine;
    let not_deductible = |tax: Option<&str>| {
        let mut cmd = expense("Software", 2_400, tax, Some("US"));
        if let Command::AddExpense { deductible, .. } = &mut cmd {
            *deductible = Some(false);
        }
        cmd
    };
    // A named tax is not dropped without a word.
    refused(e, not_deductible(Some("reverse_charge")))?;
    ok(e, not_deductible(None))?;

    ok(
        e,
        command("set_company_details", json!({"small_business": true}))?,
    )?;
    for country in [None, Some("US")] {
        let v = ok(e, expense("Software", 2_400, None, country))?;
        assert_eq!(v["tax_key"], Value::Null, "{v}");
        assert_eq!(v["expense"]["amount_cents"], 2_400, "{v}");
    }
    refused(e, expense("Software", 2_400, Some("20"), None))?;
    refused(
        e,
        expense("Software", 2_400, Some("reverse_charge"), Some("US")),
    )?;
    Ok(())
}

#[test]
fn a_corrected_client_address_reaches_the_draft() -> Result<(), String> {
    let mut f = fresh()?;
    let e = &mut f.engine;
    ok(e, company()?)?;
    ok(e, address("cli_tuw", "AT", None))?;
    // Above EUR 10,000 the invoice prints the client's VAT id.
    let draft = ok(e, invoice("cli_tuw", 1_500_000, None, false))?;
    let id = draft["invoice"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let why = refused(e, Command::SendInvoice { id: id.clone() })?;
    assert!(why.contains("set_client_address"), "{why}");
    let set = ok(e, address("cli_tuw", "AT", Some("ATU87654321")))?;
    assert_eq!(set["drafts_updated"], 1, "{set}");
    let sent = ok(e, Command::SendInvoice { id })?;
    assert_eq!(sent["invoice"]["status"], "Sent", "{sent}");

    // A German business charged Austrian VAT: BillCraft's warning is shown.
    ok(e, address("cli_storytold", "DE", Some("DE123456789")))?;
    let v = ok(e, invoice("cli_storytold", 120_000, None, false))?;
    let warned = v["warnings"].to_string();
    assert!(warned.contains("reverse charge"), "{warned}");
    Ok(())
}
