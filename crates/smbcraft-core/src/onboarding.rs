//! Import SetupCraft onboarding packages and drain `company.onboarded` events
//! from the shared craft-biz / SMB file bus into the SMBCraft workspace and
//! SQLite database.

use crate::auth::Role;
use crate::error::SmbError;
use crate::model::{
    default_onboarding_steps, Account, Asset, TaskItem, TaskPriority, TeamMember, WikiPage,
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

    /// Drain pending `company.onboarded` events from `<bus_root>/smbcraft/inbox/`
    /// into this workspace, moving processed events atomically into `done/`.
    pub fn drain_setupcraft_inbox(
        &mut self,
        bus_root: Option<&Path>,
    ) -> Result<Vec<OnboardingImportReport>, SmbError> {
        let root = bus_root
            .map(Path::to_path_buf)
            .unwrap_or_else(shopbus::default_root);
        let inbox = root.join("smbcraft").join("inbox");
        let done = root.join("smbcraft").join("done");
        let events = shopbus::pending(&root, "smbcraft")?;
        let mut reports = Vec::new();
        for ev in events {
            if ev.kind != "company.onboarded" {
                continue;
            }
            let report = self.import_setupcraft_payload(&ev.payload)?;
            fs::create_dir_all(&done).map_err(|e| SmbError::Io(format!("create done dir: {e}")))?;
            let src = inbox.join(format!("{}.json", ev.id));
            let dst = done.join(format!("{}.json", ev.id));
            if src.exists() {
                fs::rename(&src, &dst)
                    .map_err(|e| SmbError::Io(format!("ack event {}: {e}", ev.id)))?;
            }
            reports.push(report);
        }
        Ok(reports)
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
