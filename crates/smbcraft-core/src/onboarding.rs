//! Import SetupCraft onboarding packages and drain SetupCraft's events
//! (`company.onboarded` from the wizard, `company.founding` from the founding
//! desk) from the shared craft-biz / SMB file bus into the SMBCraft workspace
//! and SQLite database.

use crate::auth::Role;
use crate::error::SmbError;
use crate::founding::{bootstrap_company, find_form, FounderMode};
use crate::model::{
    default_onboarding_steps, Account, Asset, CurrencyCode, Jurisdiction, ShareholderGrant,
    TaskItem, TaskPriority, TeamMember, WikiPage,
};
use crate::{shopbus, SmbEngine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingImportReport {
    pub company_name: String,
    pub fingerprint: String,
    pub members_added: usize,
    pub tasks_added: usize,
    pub assets_added: usize,
    pub accounts_added: usize,
    pub wiki_pages_added: usize,
}

/// What one `company.founding` event from SetupCraft's founding desk changed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundingImportReport {
    pub company_name: String,
    pub country: String,
    pub form_id: String,
    pub tasks_added: usize,
    pub wiki_pages_added: usize,
    pub checklist_done: usize,
    pub shareholders: usize,
    pub grant_tasks_added: usize,
}

/// Everything one drain of SMBCraft's inbox imported from SetupCraft.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupcraftDrain {
    pub onboarded: Vec<OnboardingImportReport>,
    pub founding: Vec<FoundingImportReport>,
}

/// The SetupCraft event kinds SMBCraft imports.
pub const SETUPCRAFT_KINDS: [&str; 2] = ["company.onboarded", "company.founding"];

impl SmbEngine {
    /// Idempotently import a `setupcraft` `company.onboarded` JSON payload into
    /// this workspace. Existing rows with matching IDs are not duplicated.
    pub fn import_setupcraft_payload(
        &mut self,
        payload: &Value,
    ) -> Result<OnboardingImportReport, SmbError> {
        let mut report = OnboardingImportReport {
            fingerprint: payload
                .get("fingerprint")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            ..OnboardingImportReport::default()
        };

        if let Some(name) = payload
            .get("company")
            .and_then(|c| c.get("name"))
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
        {
            if self.ws.demo {
                self.snapshot_for_undo();
                self.ws.drop_demo_records();
            }
            self.ws.title = name.to_string();
            report.company_name = name.to_string();
        }

        // 1. Team members (teamcraft/employees.json)
        let emp_rows = payload.get("employees").and_then(|v| {
            v.as_array()
                .or_else(|| v.get("employees").and_then(Value::as_array))
        });
        if let Some(rows) = emp_rows {
            for (idx, row) in rows.iter().enumerate() {
                let code = row
                    .get("code")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(String::from)
                    .unwrap_or_else(|| format!("emp-{}", idx + 1));
                let id = format!("onb-{code}");
                if self.ws.members.iter().any(|m| m.id == id) {
                    continue;
                }
                let name = row
                    .get("legal_name")
                    .or_else(|| row.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or("Unnamed")
                    .to_string();
                let role = row
                    .get("position")
                    .and_then(Value::as_str)
                    .unwrap_or("Staff")
                    .to_string();
                let email = row
                    .get("email")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let department = row
                    .get("department")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let start_date = row
                    .get("hire_date")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let notes = row
                    .get("work_text")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();

                let rbac_role = if role.to_ascii_lowercase().contains("ceo")
                    || code.eq_ignore_ascii_case("ceo")
                {
                    Role::Ceo
                } else {
                    Role::Ops
                };
                self.ws.members.push(TeamMember {
                    id,
                    name,
                    role,
                    hourly_rate_cents: 0,
                    cost_rate_cents: 0,
                    active: true,
                    email,
                    department,
                    start_date,
                    rbac_role,
                    onboarding_steps: default_onboarding_steps(false),
                    notes,
                });
                report.members_added += 1;
            }
        }

        // 2. Tasks (taskcraft/tasks.json)
        if let Some(tasks_obj) = payload.get("tasks") {
            let project = tasks_obj
                .get("project")
                .and_then(Value::as_str)
                .unwrap_or("Onboarding")
                .to_string();
            if let Some(items) = tasks_obj.get("tasks").and_then(Value::as_array) {
                for (idx, item) in items.iter().enumerate() {
                    let raw_id = item
                        .get("id")
                        .and_then(Value::as_str)
                        .map(String::from)
                        .unwrap_or_else(|| format!("task-{}", idx + 1));
                    let id = format!("onb-{raw_id}");
                    if self.ws.tasks.iter().any(|t| t.id == id) {
                        continue;
                    }
                    let title = item
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or("Onboarding task")
                        .to_string();
                    self.ws.tasks.push(TaskItem {
                        id,
                        title,
                        project: project.clone(),
                        priority: TaskPriority::High,
                        done: false,
                    });
                    report.tasks_added += 1;
                }
            }
        }

        // 3. Asset / workstation (assetcraft/machine.json)
        if let Some(machine) = payload.get("machine").filter(|v| v.is_object()) {
            let tag = machine
                .get("tag")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("workstation");
            let id = format!("onb-{tag}");
            if !self.ws.assets.iter().any(|a| a.id == id) {
                let name = machine
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Workstation")
                    .to_string();
                let serial = machine
                    .get("serial")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let holder = machine
                    .get("holder_code")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                self.ws.assets.push(Asset {
                    id,
                    name,
                    category: "Workstation".into(),
                    serial,
                    value_cents: 0,
                    assigned_to: holder,
                });
                report.assets_added += 1;
            }
        }

        // 4. Opening bank / capital account (buchcraft/opening.json)
        if let Some(opening) = payload.get("opening").filter(|v| v.is_object()) {
            let id = "onb-capital".to_string();
            if !self.ws.accounts.iter().any(|a| a.id == id) {
                let balance_cents = opening
                    .get("paid_cents")
                    .and_then(Value::as_i64)
                    .or_else(|| {
                        opening
                            .get("lines")
                            .and_then(Value::as_array)
                            .and_then(|lines| lines.first())
                            .and_then(|l| l.get("debit_cents").or_else(|| l.get("amount_cents")))
                            .and_then(Value::as_i64)
                    })
                    .unwrap_or(0);
                let institution = payload
                    .get("seller")
                    .and_then(|s| s.get("iban"))
                    .and_then(Value::as_str)
                    .unwrap_or("Operating Bank")
                    .to_string();
                self.ws.accounts.push(Account {
                    id,
                    name: "Stammkapital / Operating".into(),
                    institution,
                    currency: self.ws.currency.code().into(),
                    balance_cents,
                });
                report.accounts_added += 1;
            }
        }

        // 5. Handbook wiki page (wikicraft/handbook.md)
        if let Some(body) = payload
            .get("handbook")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
        {
            let id = "onb-handbook".to_string();
            if !self.ws.wiki_pages.iter().any(|w| w.id == id) {
                let title = if report.company_name.is_empty() {
                    "Company Handbook".into()
                } else {
                    format!("{} Handbook", report.company_name)
                };
                self.ws.wiki_pages.push(WikiPage {
                    id,
                    title,
                    category: "Onboarding".into(),
                    body: body.to_string(),
                });
                report.wiki_pages_added += 1;
            }
        }

        Ok(report)
    }

    /// Read a SetupCraft package directory written by `setupcraft apply` /
    /// `demo-write` and import it into this workspace.
    pub fn import_setupcraft_dir(
        &mut self,
        dir: &Path,
    ) -> Result<OnboardingImportReport, SmbError> {
        let read_json = |rel: &str| -> Value {
            fs::read_to_string(dir.join(rel))
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .unwrap_or(Value::Null)
        };
        let dossier = read_json("dossier.json");
        let fp = fs::read_to_string(dir.join("fingerprint.txt"))
            .unwrap_or_default()
            .trim()
            .to_string();
        let handbook = fs::read_to_string(dir.join("wikicraft/handbook.md")).unwrap_or_default();

        let payload = json!({
            "fingerprint": fp,
            "package_dir": dir.to_string_lossy(),
            "company": dossier.get("company").cloned().unwrap_or(Value::Null),
            "opening": read_json("buchcraft/opening.json"),
            "employees": read_json("teamcraft/employees.json"),
            "seller": read_json("billcraft/seller.json"),
            "tasks": read_json("taskcraft/tasks.json"),
            "machine": read_json("assetcraft/machine.json"),
            "handbook": handbook,
        });
        self.import_setupcraft_payload(&payload)
    }

    /// Import one `company.founding` payload from SetupCraft's founding desk:
    /// jurisdiction, currency and legal form through [`bootstrap_company`]
    /// (founding tasks, playbook, account), then the desk's checklist ticks,
    /// its cap table and one task per queued grant application. Running it
    /// again with the same payload adds nothing.
    pub fn import_founding_payload(
        &mut self,
        payload: &Value,
    ) -> Result<FoundingImportReport, SmbError> {
        let field = |k: &str| {
            payload
                .get(k)
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string()
        };
        let name = field("company_name");
        let country = Jurisdiction::from_str_loose(&field("country")).ok_or_else(|| {
            SmbError::Validation(format!(
                "company.founding: unknown country '{}'",
                field("country")
            ))
        })?;
        let mode = FounderMode::from_str_loose(&field("mode")).ok_or_else(|| {
            SmbError::Validation(format!(
                "company.founding: unknown mode '{}'",
                field("mode")
            ))
        })?;
        let currency = CurrencyCode::from_str_loose(&field("currency"));
        let form_id = field("form_id");
        let form = find_form(&form_id).ok_or_else(|| {
            SmbError::Validation(format!("company.founding: unknown legal form '{form_id}'"))
        })?;
        let shareholders: Vec<ShareholderGrant> = match payload.get("shareholders") {
            Some(v) if !v.is_null() => serde_json::from_value(v.clone()).map_err(|e| {
                SmbError::Validation(format!("company.founding: shareholders: {e}"))
            })?,
            _ => Vec::new(),
        };

        let boot = bootstrap_company(self, &name, country, mode, form.id, currency, false)
            .map_err(SmbError::Validation)?;
        let mut report = FoundingImportReport {
            company_name: boot.company_name,
            country: country.code().into(),
            form_id: form.id.into(),
            tasks_added: boot.tasks_created,
            wiki_pages_added: boot.wiki_pages_created,
            ..FoundingImportReport::default()
        };

        // The desk is where the cap table is kept; it replaces SMBCraft's.
        if !shareholders.is_empty() {
            self.ws.shareholders = shareholders;
        }
        report.shareholders = self.ws.shareholders.len();

        let ticked: Vec<String> = payload
            .get("checklist_done")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|id| form.steps.iter().any(|st| st.id == *id))
            .map(str::to_string)
            .collect();
        for id in &ticked {
            if !self.ws.founding_checklist_done.contains(id) {
                self.ws.founding_checklist_done.push(id.clone());
            }
            let task_id = format!("fnd_{id}");
            if let Some(t) = self.ws.tasks.iter_mut().find(|t| t.id == task_id) {
                t.done = true;
            }
        }
        report.checklist_done = ticked.len();

        for g in payload
            .get("grant_applications")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(gid) = g.get("id").and_then(Value::as_str) else {
                continue;
            };
            let task_id = format!("fnd_grant_{gid}");
            if self.ws.tasks.iter().any(|t| t.id == task_id) {
                continue;
            }
            let gname = g.get("name").and_then(Value::as_str).unwrap_or(gid);
            let agency = g.get("agency").and_then(Value::as_str).unwrap_or("");
            self.ws.tasks.push(TaskItem {
                id: task_id,
                title: format!("Prepare non-dilutive grant application: {gname} ({agency})"),
                project: "Grants & Funding".into(),
                priority: TaskPriority::High,
                done: false,
            });
            report.grant_tasks_added += 1;
        }
        Ok(report)
    }

    /// Drain pending `company.onboarded` events from `<bus_root>/smbcraft/inbox/`
    /// into this workspace, moving processed events atomically into `done/`.
    /// `company.founding` events are drained too; see [`Self::drain_setupcraft`].
    pub fn drain_setupcraft_inbox(
        &mut self,
        bus_root: Option<&Path>,
    ) -> Result<Vec<OnboardingImportReport>, SmbError> {
        Ok(self.drain_setupcraft(bus_root)?.onboarded)
    }

    /// Import every waiting SetupCraft event (`company.onboarded`,
    /// `company.founding`) in arrival order and acknowledge it into `done/`.
    /// Events of other crafts stay in the inbox. A bad event stops the drain
    /// with its error and stays waiting, so it can be fixed and retried.
    pub fn drain_setupcraft(
        &mut self,
        bus_root: Option<&Path>,
    ) -> Result<SetupcraftDrain, SmbError> {
        let root = bus_root
            .map(Path::to_path_buf)
            .unwrap_or_else(shopbus::default_root);
        let inbox = root.join("smbcraft").join("inbox");
        let done = root.join("smbcraft").join("done");
        let events = shopbus::pending(&root, "smbcraft")?;
        let mut out = SetupcraftDrain::default();
        for ev in events {
            match ev.kind.as_str() {
                "company.onboarded" => out
                    .onboarded
                    .push(self.import_setupcraft_payload(&ev.payload)?),
                "company.founding" => out
                    .founding
                    .push(self.import_founding_payload(&ev.payload)?),
                _ => continue,
            }
            fs::create_dir_all(&done).map_err(|e| SmbError::Io(format!("create done dir: {e}")))?;
            let src = inbox.join(format!("{}.json", ev.id));
            let dst = done.join(format!("{}.json", ev.id));
            if src.exists() {
                fs::rename(&src, &dst)
                    .map_err(|e| SmbError::Io(format!("ack event {}: {e}", ev.id)))?;
            }
        }
        Ok(out)
    }

    /// How many SetupCraft events wait in SMBCraft's inbox.
    pub fn setupcraft_pending(bus_root: Option<&Path>) -> usize {
        let root = bus_root
            .map(Path::to_path_buf)
            .unwrap_or_else(shopbus::default_root);
        shopbus::pending(&root, "smbcraft")
            .map(|evs| {
                evs.iter()
                    .filter(|e| SETUPCRAFT_KINDS.contains(&e.kind.as_str()))
                    .count()
            })
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{load_from_db, save_to_db};

    fn sample_payload() -> Value {
        json!({
            "fingerprint": "fp-test-001",
            "company": {"name": "TestCraft GmbH", "city": "Wien"},
            "employees": [
                {"code": "ceo", "legal_name": "Alex Berger", "position": "CEO", "email": "alex@test.at", "department": "Exec", "hire_date": "2026-01-01", "work_text": "Founder"},
                {"code": "eng", "legal_name": "Sam Hofer", "position": "Engineer", "email": "sam@test.at", "department": "R&D", "hire_date": "2026-02-01", "work_text": "Rust"}
            ],
            "tasks": {
                "project": "Erste 30 Tage",
                "tasks": [
                    {"id": "sv-anmeldung", "title": "SV-Anmeldung vorbereiten"},
                    {"id": "uva-first", "title": "Erste UVA vorbereiten"}
                ]
            },
            "machine": {"tag": "ws-01", "name": "Goliath", "serial": "SN-4090", "holder_code": "ceo"},
            "opening": {"paid_cents": 1750000},
            "seller": {"iban": "AT611904300234573201"},
            "handbook": "# TestCraft GmbH Handbook\nWelcome."
        })
    }

    #[test]
    fn import_payload_is_idempotent_and_persists_to_sqlite() {
        let mut eng = SmbEngine::new_with_demo();
        eng.ws.members.clear();
        eng.ws.tasks.clear();
        eng.ws.assets.clear();
        eng.ws.accounts.clear();
        eng.ws.wiki_pages.clear();
        let p = sample_payload();
        let r1 = eng.import_setupcraft_payload(&p);
        assert!(r1.is_ok());
        if let Ok(rep) = r1 {
            assert_eq!(rep.company_name, "TestCraft GmbH");
            assert_eq!(rep.members_added, 2);
            assert_eq!(rep.tasks_added, 2);
            assert_eq!(rep.assets_added, 1);
            assert_eq!(rep.accounts_added, 1);
            assert_eq!(rep.wiki_pages_added, 1);
        }
        // Second import is a no-op (no duplicates).
        let r2 = eng.import_setupcraft_payload(&p);
        assert!(r2.is_ok());
        if let Ok(rep) = r2 {
            assert_eq!(rep.members_added, 0);
            assert_eq!(rep.tasks_added, 0);
            assert_eq!(rep.assets_added, 0);
            assert_eq!(rep.accounts_added, 0);
            assert_eq!(rep.wiki_pages_added, 0);
        }

        // Persist to SQLite and reload cleanly.
        let db_path = std::env::temp_dir().join(format!("smbcraft-onb-{}.db", std::process::id()));
        let _ = fs::remove_file(&db_path);
        assert!(save_to_db(&eng.ws, &db_path).is_ok());
        let loaded = load_from_db(&db_path);
        assert!(loaded.is_ok());
        if let Ok(Some(ws)) = loaded {
            assert_eq!(ws.title, "TestCraft GmbH");
            assert_eq!(ws.members.len(), 2);
            assert_eq!(ws.tasks.len(), 2);
            assert_eq!(ws.assets.len(), 1);
            assert_eq!(ws.accounts.len(), 1);
            assert_eq!(ws.wiki_pages.len(), 1);
        }
        let _ = fs::remove_file(&db_path);
    }

    fn founding_payload() -> Value {
        json!({
            "company_name": "Mockinger Labs (mock)",
            "country": "AT",
            "currency": "EUR",
            "mode": "mates",
            "form_id": "at_flexco",
            "checklist_done": ["at_flexco_name", "not_a_step"],
            "shareholders": [
                {"id": "sh-1", "name": "Hannes Mockinger (mock)", "role": "CEO", "shares": 6000,
                 "vesting_months": 48, "cliff_months": 12, "start_date": "2025-06-01",
                 "paid_in_cents": 1050000, "eighty_three_b_filed": false},
                {"id": "sh-2", "name": "Joe Mocky (mock)", "role": "CTO", "shares": 4000,
                 "vesting_months": 48, "cliff_months": 12, "start_date": "2026-03-01",
                 "paid_in_cents": 700000, "eighty_three_b_filed": false}
            ],
            "grant_applications": [{"id": "at_ffg_basis", "name": "FFG Basisprogramm", "agency": "FFG"}]
        })
    }

    #[test]
    fn founding_import_sets_company_cap_table_checklist_and_grants_once() {
        let mut eng = SmbEngine::new_with_demo();
        let step = crate::founding::find_form("at_flexco")
            .map(|f| f.steps[0].id)
            .unwrap_or("");
        let mut p = founding_payload();
        p["checklist_done"] = json!([step, "not_a_step"]);
        let r = eng.import_founding_payload(&p);
        assert!(r.is_ok(), "{r:?}");
        let r = r.unwrap_or_default();
        assert_eq!(r.form_id, "at_flexco");
        assert_eq!(r.shareholders, 2);
        assert_eq!(r.checklist_done, 1, "only steps of the form count");
        assert_eq!(r.grant_tasks_added, 1);
        assert_eq!(eng.ws.jurisdiction, Jurisdiction::Austria);
        assert!(eng.ws.title.starts_with("Mockinger Labs (mock)"));
        assert_eq!(eng.ws.shareholders[0].name, "Hannes Mockinger (mock)");
        assert!(eng.ws.founding_checklist_done.iter().any(|d| d == step));
        let done_task = eng.ws.tasks.iter().find(|t| t.id == format!("fnd_{step}"));
        assert!(done_task.map(|t| t.done).unwrap_or(false));
        let tasks = eng.ws.tasks.len();
        let again = eng.import_founding_payload(&p).unwrap_or_default();
        assert_eq!((again.tasks_added, again.grant_tasks_added), (0, 0));
        assert_eq!(eng.ws.tasks.len(), tasks, "second hand-over adds nothing");
        assert_eq!(eng.ws.founding_checklist_done.len(), 1);
    }

    #[test]
    fn founding_import_refuses_unknown_form_and_country() {
        let mut eng = SmbEngine::new_with_demo();
        let mut p = founding_payload();
        p["form_id"] = json!("xx_nope");
        assert!(eng.import_founding_payload(&p).is_err());
        let mut p = founding_payload();
        p["country"] = json!("FR");
        assert!(eng.import_founding_payload(&p).is_err());
    }

    #[test]
    fn drain_takes_both_setupcraft_kinds_and_leaves_others() {
        let bus_root =
            std::env::temp_dir().join(format!("smbcraft-fnd-bus-{}", std::process::id()));
        let _ = fs::remove_dir_all(&bus_root);
        let inbox = bus_root.join("smbcraft").join("inbox");
        assert!(fs::create_dir_all(&inbox).is_ok());
        for (id, kind, payload) in [
            (
                "01960000-0000-7000-8000-00000000f001",
                "company.founding",
                founding_payload(),
            ),
            (
                "01960000-0000-7000-8000-00000000f002",
                "shop.order",
                json!({}),
            ),
        ] {
            let ev = json!({"id": id, "kind": kind, "source": "setupcraft", "target": "smbcraft",
                            "created": "2026-12-16T12:00:00Z", "payload": payload});
            assert!(fs::write(inbox.join(format!("{id}.json")), ev.to_string()).is_ok());
        }
        assert_eq!(SmbEngine::setupcraft_pending(Some(&bus_root)), 1);
        let mut eng = SmbEngine::new_with_demo();
        let d = eng.drain_setupcraft(Some(&bus_root)).unwrap_or_default();
        assert_eq!((d.founding.len(), d.onboarded.len()), (1, 0));
        assert_eq!(SmbEngine::setupcraft_pending(Some(&bus_root)), 0);
        let left = shopbus::pending(&bus_root, "smbcraft").unwrap_or_default();
        assert_eq!(left.len(), 1, "other crafts' events stay");
        let _ = fs::remove_dir_all(&bus_root);
    }

    #[test]
    fn drain_setupcraft_inbox_imports_and_acks_event() {
        let bus_root =
            std::env::temp_dir().join(format!("smbcraft-onb-bus-{}", std::process::id()));
        let _ = fs::remove_dir_all(&bus_root);
        let inbox = bus_root.join("smbcraft").join("inbox");
        assert!(fs::create_dir_all(&inbox).is_ok());
        let ev_id = "01960000-0000-7000-8000-000000000001";
        let ev = json!({
            "id": ev_id,
            "kind": "company.onboarded",
            "source": "setupcraft",
            "target": "smbcraft",
            "created": "2026-12-08T12:00:00Z",
            "payload": sample_payload(),
        });
        assert!(fs::write(inbox.join(format!("{ev_id}.json")), ev.to_string()).is_ok());

        let mut eng = SmbEngine::new_with_demo();
        eng.ws.members.clear();
        let drained = eng.drain_setupcraft_inbox(Some(&bus_root));
        assert!(drained.is_ok());
        if let Ok(reports) = drained {
            assert_eq!(reports.len(), 1);
            assert_eq!(reports[0].members_added, 2);
        }
        let remaining = shopbus::pending(&bus_root, "smbcraft");
        assert!(remaining.is_ok());
        if let Ok(list) = remaining {
            assert!(list.is_empty());
        }
        assert!(bus_root
            .join("smbcraft")
            .join("done")
            .join(format!("{ev_id}.json"))
            .exists());
        let _ = fs::remove_dir_all(&bus_root);
    }
}
