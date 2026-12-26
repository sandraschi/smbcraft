//! The company as a role may see it: what the server hands to a signed-in
//! window. A list the role may not view is not there at all, so nothing has
//! to be hidden on the other side.

use crate::auth::{Permission, Role};
use crate::model::{SmbWorkspace, TeamMember};
use crate::{shopbus, workflows, SmbEngine};

/// The workspace [`SmbEngine::workspace_view`] shows, cut down to what `role`
/// may view. The engine's own active role does not matter.
///
/// Every field is named here, so a new one does not compile until somebody
/// decides who may see it.
pub fn for_role(engine: &SmbEngine, role: Role) -> SmbWorkspace {
    let SmbWorkspace {
        title,
        clients,
        invoices,
        expenses,
        contracts,
        tasks,
        accounts,
        assets,
        members,
        wiki_pages,
        products,
        snapshots,
        workflows,
        mut workflow_runs,
        mut shop_imports,
        bill_reminders,
        mut time_entries,
        jurisdiction,
        currency,
        founding_checklist_done,
        shareholders,
        demo,
    } = engine.workspace_view().into_owned();

    if !role.has(Permission::ViewWorkflows) {
        workflow_runs.clear();
    }
    workflow_runs.retain(|run| workflows::covers(role, run.workflow.run_as));
    shop_imports.retain(|record| shopbus::may_see_record(role, record));
    for entry in &mut time_entries {
        entry.invoice_id = invoice_number(role, &entry.invoice_id);
    }

    SmbWorkspace {
        title,
        clients: only(role, Permission::ViewClients, clients),
        invoices: only(role, Permission::ViewInvoices, invoices),
        expenses: only(role, Permission::ViewExpenses, expenses),
        contracts: only(role, Permission::ViewContracts, contracts),
        tasks: only(role, Permission::ViewTasks, tasks),
        accounts: only(role, Permission::ViewAccounts, accounts),
        assets: only(role, Permission::ViewAssets, assets),
        members: if role.has(Permission::ViewTeam) {
            members
        } else {
            members.into_iter().map(name_only).collect()
        },
        wiki_pages: only(role, Permission::ViewWiki, wiki_pages),
        products: only(role, Permission::ViewCatalog, products),
        snapshots: only(role, Permission::ManageSnapshots, snapshots),
        workflows: only(role, Permission::ViewWorkflows, workflows),
        workflow_runs,
        shop_imports,
        bill_reminders: only(role, Permission::ViewInvoices, bill_reminders),
        time_entries: only(role, Permission::ViewTime, time_entries),
        jurisdiction,
        currency,
        founding_checklist_done,
        shareholders: only(role, Permission::ViewTeam, shareholders),
        demo,
    }
}

/// The invoice some time was billed on. BillCraft's number for it holds the
/// client's name, so other roles only learn that there is one.
pub(crate) fn invoice_number(role: Role, invoice_id: &str) -> String {
    if invoice_id.is_empty() || role.has(Permission::ViewInvoices) {
        invoice_id.to_string()
    } else {
        "invoice".into()
    }
}

fn only<T>(role: Role, needs: Permission, list: Vec<T>) -> Vec<T> {
    if role.has(needs) {
        list
    } else {
        Vec::new()
    }
}

/// Timesheets and assignments show names to roles without team rights. The
/// member's own role is not known to them; Viewer stands in for it, because
/// the field's default is CEO.
fn name_only(member: TeamMember) -> TeamMember {
    TeamMember {
        id: member.id,
        name: member.name,
        active: member.active,
        role: String::new(),
        hourly_rate_cents: 0,
        cost_rate_cents: 0,
        email: String::new(),
        department: String::new(),
        start_date: String::new(),
        rbac_role: Role::Viewer,
        onboarding_steps: Vec::new(),
        notes: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BillReminder, ShareholderGrant};
    use crate::shopbus::ImportRecord;
    use crate::{dispatch, Command, SmbError};
    use serde_json::{json, Value};

    const RATE: i64 = 7_771_317;
    const COST_RATE: i64 = 5_557_173;

    /// The demo company with something in every list.
    fn full_company() -> Result<SmbEngine, SmbError> {
        let mut e = SmbEngine::new_with_demo();
        let workflow = serde_json::from_value(json!({
            "name": "Ask once", "run_as": "ceo", "trigger": { "kind": "manual" },
            "steps": [{ "kind": "ai", "prompt": "Say hi", "into": "hi" }]
        }))
        .map_err(|e| SmbError::Serialization(e.to_string()))?;
        let saved = dispatch(&mut e, Command::SaveWorkflow { workflow });
        let id = saved["data"]["workflow"]["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let run = dispatch(&mut e, Command::RunWorkflow { id, dry_run: false });
        assert_eq!(run["ok"], true, "{run}");
        let mut for_stockroom = e.ws.workflow_runs[0].clone();
        for_stockroom.id = "run_stockroom".into();
        for_stockroom.workflow.run_as = Role::Stockroom;
        e.ws.workflow_runs.push(for_stockroom);

        for inbox in ["billcraft", "stockcraft"] {
            e.ws.shop_imports.push(ImportRecord {
                id: format!("evt_{inbox}"),
                inbox: inbox.into(),
                kind: "test".into(),
                source: "smbcraft".into(),
                outcome: "applied".into(),
                note: String::new(),
                at: "2026-12-26T10:00:00Z".into(),
            });
        }
        e.ws.bill_reminders.push(BillReminder {
            invoice_id: "inv_1".into(),
            count: 1,
            last: "2026-12-01".into(),
        });
        e.ws.shareholders.push(ShareholderGrant {
            id: "sh_1".into(),
            name: "Founder".into(),
            role: "Founder".into(),
            shares: 100,
            vesting_months: 48,
            cliff_months: 12,
            start_date: "2026-01-01".into(),
            paid_in_cents: 100,
            eighty_three_b_filed: false,
        });
        for m in &mut e.ws.members {
            m.hourly_rate_cents = RATE;
            m.cost_rate_cents = COST_RATE;
            m.email = "private@example.test".into();
            m.notes = "private note".into();
        }
        Ok(e)
    }

    fn as_json(ws: &SmbWorkspace) -> Result<Value, SmbError> {
        serde_json::to_value(ws).map_err(|e| SmbError::Serialization(e.to_string()))
    }

    #[test]
    fn no_role_receives_a_list_it_may_not_view() -> Result<(), SmbError> {
        let lists = [
            ("clients", Permission::ViewClients),
            ("invoices", Permission::ViewInvoices),
            ("expenses", Permission::ViewExpenses),
            ("contracts", Permission::ViewContracts),
            ("tasks", Permission::ViewTasks),
            ("accounts", Permission::ViewAccounts),
            ("assets", Permission::ViewAssets),
            ("wiki_pages", Permission::ViewWiki),
            ("products", Permission::ViewCatalog),
            ("snapshots", Permission::ManageSnapshots),
            ("workflows", Permission::ViewWorkflows),
            ("bill_reminders", Permission::ViewInvoices),
            ("time_entries", Permission::ViewTime),
            ("shareholders", Permission::ViewTeam),
        ];
        // Covered by the tests below.
        let partly = ["members", "workflow_runs", "shop_imports"];
        let e = full_company()?;
        let full = as_json(&e.ws)?;
        for (name, value) in full.as_object().into_iter().flatten() {
            if value.is_array() && name != "founding_checklist_done" {
                assert!(
                    partly.contains(&name.as_str()) || lists.iter().any(|(l, _)| l == name),
                    "{name}: say here who may view it"
                );
                assert_ne!(value, &json!([]), "{name} is empty, so it proves nothing");
            }
        }
        for role in Role::all() {
            let seen = as_json(&for_role(&e, *role))?;
            for (name, needs) in lists {
                let expect = if role.has(needs) {
                    full[name].clone()
                } else {
                    json!([])
                };
                assert_eq!(seen[name], expect, "{} and {name}", role.label());
            }
        }
        Ok(())
    }

    #[test]
    fn a_role_without_team_rights_receives_no_hourly_rate() -> Result<(), SmbError> {
        let e = full_company()?;
        for role in Role::all() {
            let view = for_role(&e, *role);
            let text = as_json(&view)?.to_string();
            for private in [
                RATE.to_string(),
                COST_RATE.to_string(),
                "private@example.test".into(),
                "private note".into(),
            ] {
                assert_eq!(
                    text.contains(&private),
                    role.has(Permission::ViewTeam),
                    "{} and {private}",
                    role.label()
                );
            }
            let names = |ws: &SmbWorkspace| -> Vec<(String, String, bool)> {
                ws.members
                    .iter()
                    .map(|m| (m.id.clone(), m.name.clone(), m.active))
                    .collect()
            };
            assert_eq!(names(&view), names(&e.ws), "timesheets still show names");
        }
        Ok(())
    }

    #[test]
    fn runs_and_bus_records_follow_what_they_are_about() -> Result<(), SmbError> {
        let e = full_company()?;
        let seen = |role: Role| -> (Vec<String>, Vec<String>) {
            let ws = for_role(&e, role);
            (
                ws.workflow_runs.iter().map(|r| r.id.clone()).collect(),
                ws.shop_imports.iter().map(|r| r.id.clone()).collect(),
            )
        };
        let (runs, records) = seen(Role::Stockroom);
        assert_eq!(runs, ["run_stockroom"], "not the CEO's run");
        assert_eq!(records, ["evt_stockcraft"]);
        let (runs, records) = seen(Role::TaxAdviser);
        assert!(runs.is_empty());
        assert_eq!(records, ["evt_billcraft"]);
        Ok(())
    }

    #[test]
    fn the_ceo_view_equals_the_workspace_view() -> Result<(), SmbError> {
        let mut e = full_company()?;
        e.set_role(Role::Viewer);
        assert_eq!(for_role(&e, Role::Ceo), *e.workspace_view());
        Ok(())
    }
}
