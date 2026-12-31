//! HireCraft's tool table: one list and one dispatcher for the MCP server,
//! the window's command palette and the chat dock.
//!
//! Before 2026-12-24 the MCP server answered two of the nine tools it
//! advertised, without argument schemas. Every tool here runs the same store
//! and service code as the CLI.

use crate::{CandidateStage, HireService};
use craft_biz::mcp::tool;
use serde_json::{json, Value};

/// Tools that change nothing.
pub const READ_ONLY: &[&str] = &["hire_stats", "req_list", "candidate_get", "candidate_list"];

const STAGES: &str = "applied, screening, interview, offer, rejected";

pub fn tools() -> Vec<Value> {
    let s = |d: &str| json!({"type": "string", "description": d});
    let i = |d: &str| json!({"type": "integer", "description": d});
    vec![
        tool(
            "hire_stats",
            "Recruiting funnel totals: open requisitions, candidates, interviewing, offers, hired",
            json!({}),
            &[],
        ),
        tool(
            "req_create",
            "Open a job requisition",
            json!({
                "id": s("Requisition id, e.g. REQ-7"),
                "title": s("Job title"),
                "department": s("Department"),
                "headcount": i("Positions to fill (default 1)"),
                "salary_min_eur": i("Lower end of the yearly salary band, EUR"),
                "salary_max_eur": i("Upper end of the yearly salary band, EUR"),
            }),
            &["id", "title", "department"],
        ),
        tool("req_list", "List the job requisitions", json!({}), &[]),
        tool(
            "candidate_create",
            "Add a candidate to a requisition (stage: applied)",
            json!({
                "id": s("Candidate id, e.g. CAND-12"),
                "req_id": s("Requisition id"),
                "name": s("Full name"),
                "email": s("E-mail address"),
                "notes": s("Free notes"),
            }),
            &["id", "req_id", "name", "email"],
        ),
        tool(
            "candidate_get",
            "One candidate with stage, offered salary and notes",
            json!({"id": s("Candidate id")}),
            &["id"],
        ),
        tool(
            "candidate_list",
            "List candidates, optionally of one stage",
            json!({"stage": s("applied, screening, interview, offer, hired or rejected")}),
            &[],
        ),
        tool(
            "candidate_advance",
            "Move a candidate to another stage. Hiring is candidate_hire (it needs the salary).",
            json!({"id": s("Candidate id"), "stage": s(STAGES)}),
            &["id", "stage"],
        ),
        tool(
            "candidate_hire",
            "Hire a candidate at a yearly salary and tell ContractCraft, TeamCraft and AssetCraft (candidate.hired)",
            json!({"id": s("Candidate id"), "salary_eur": i("Agreed yearly salary, EUR")}),
            &["id", "salary_eur"],
        ),
        tool(
            "scorecard_add",
            "Add an interviewer's scorecard (scores 1 to 5)",
            json!({
                "candidate_id": s("Candidate id"),
                "interviewer": s("Who interviewed"),
                "technical": i("Technical score, 1 to 5"),
                "culture": i("Culture score, 1 to 5"),
                "recommendation": s("strong_hire, hire, no_hire or strong_no_hire"),
                "notes": s("Notes"),
            }),
            &["candidate_id", "interviewer", "technical", "culture", "recommendation"],
        ),
    ]
    .into_iter()
    .map(|mut t| {
        let name = t["name"].as_str().unwrap_or_default().to_string();
        if READ_ONLY.contains(&name.as_str()) {
            t["annotations"] = json!({ "readOnlyHint": true });
        }
        t
    })
    .collect()
}

fn text<'a>(a: &'a Value, key: &str) -> Result<&'a str, String> {
    a.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("missing argument {key:?}"))
}

fn int(a: &Value, key: &str) -> Result<i64, String> {
    a.get(key)
        .and_then(Value::as_i64)
        .ok_or_else(|| format!("missing whole-number argument {key:?}"))
}

fn stage(raw: &str) -> Result<CandidateStage, String> {
    CandidateStage::from_str_opt(&raw.trim().to_lowercase())
        .ok_or_else(|| format!("unknown stage {raw:?} (expected: {STAGES}, hired)"))
}

fn to_json<T: serde::Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

/// Run one tool. An unknown tool or a bad argument is an error, never a
/// quiet success.
pub fn call(service: &HireService, name: &str, a: &Value) -> Result<Value, String> {
    let store = service.store();
    let name = craft_biz::mcp::normalize_tool_name(name);
    match name.as_str() {
        "hire_stats" => to_json(store.stats().map_err(|e| e.to_string())?),
        "req_create" => {
            let headcount = a.get("headcount").and_then(Value::as_u64).unwrap_or(1);
            let min = a.get("salary_min_eur").and_then(Value::as_i64).unwrap_or(0);
            let max = a.get("salary_max_eur").and_then(Value::as_i64).unwrap_or(0);
            if headcount == 0 {
                return Err("headcount must be at least 1".into());
            }
            if min < 0 || max < min {
                return Err("the salary band needs 0 <= salary_min_eur <= salary_max_eur".into());
            }
            to_json(
                store
                    .create_req(
                        text(a, "id")?,
                        text(a, "title")?,
                        text(a, "department")?,
                        headcount as usize,
                        min,
                        max,
                    )
                    .map_err(|e| e.to_string())?,
            )
        }
        "req_list" => to_json(store.list_reqs().map_err(|e| e.to_string())?),
        "candidate_create" => to_json(
            store
                .create_candidate(
                    text(a, "id")?,
                    text(a, "req_id")?,
                    text(a, "name")?,
                    text(a, "email")?,
                    a.get("notes").and_then(Value::as_str),
                )
                .map_err(|e| e.to_string())?,
        ),
        "candidate_get" => to_json(
            store
                .get_candidate(text(a, "id")?)
                .map_err(|e| e.to_string())?,
        ),
        "candidate_list" => {
            let st = match a.get("stage").and_then(Value::as_str).map(str::trim) {
                Some(raw) if !raw.is_empty() => Some(stage(raw)?),
                _ => None,
            };
            to_json(store.list_candidates(st).map_err(|e| e.to_string())?)
        }
        "candidate_advance" => {
            let id = text(a, "id")?;
            let st = stage(text(a, "stage")?)?;
            if st == CandidateStage::Hired {
                return Err("use candidate_hire to hire: it needs the agreed salary".into());
            }
            // Fails for an unknown id before anything is written.
            store.get_candidate(id).map_err(|e| e.to_string())?;
            store
                .update_candidate_stage(id, st, None)
                .map_err(|e| e.to_string())?;
            to_json(store.get_candidate(id).map_err(|e| e.to_string())?)
        }
        "candidate_hire" => {
            let salary = int(a, "salary_eur")?;
            if salary <= 0 {
                return Err("salary_eur must be above 0".into());
            }
            to_json(
                service
                    .hire_candidate(text(a, "id")?, salary)
                    .map_err(|e| e.to_string())?,
            )
        }
        "scorecard_add" => to_json(
            store
                .add_scorecard(
                    text(a, "candidate_id")?,
                    text(a, "interviewer")?,
                    int(a, "technical")? as i32,
                    int(a, "culture")? as i32,
                    text(a, "recommendation")?,
                    a.get("notes").and_then(Value::as_str).unwrap_or(""),
                )
                .map_err(|e| e.to_string())?,
        ),
        other => Err(format!("unknown tool {other:?}")),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::HireStore;

    fn service() -> HireService {
        HireService::new(HireStore::open_in_memory().unwrap(), None)
    }

    #[test]
    fn every_listed_tool_is_answered_and_unknown_ones_are_errors() {
        let s = service();
        for t in tools() {
            let name = t["name"].as_str().unwrap();
            // No arguments: readers answer, writers name the missing argument.
            match call(&s, name, &json!({})) {
                Ok(_) => assert!(READ_ONLY.contains(&name), "{name} wrote without arguments"),
                Err(e) => assert!(e.contains("missing"), "{name}: {e}"),
            }
        }
        assert!(call(&s, "hire_nope", &json!({})).is_err());
    }

    #[test]
    fn a_candidate_goes_from_requisition_to_hired() {
        let s = service();
        call(
            &s,
            "req_create",
            &json!({"id": "REQ-M", "title": "Mock Engineer", "department": "QA", "salary_min_eur": 50000, "salary_max_eur": 60000}),
        )
        .unwrap();
        call(
            &s,
            "candidate_create",
            &json!({"id": "CAND-M", "req_id": "REQ-M", "name": "Joe Mocky (mock)", "email": "joe@mock.invalid"}),
        )
        .unwrap();
        let v = call(
            &s,
            "candidate_advance",
            &json!({"id": "CAND-M", "stage": "Interview"}),
        )
        .unwrap();
        assert_eq!(v["stage"], "interview");
        assert!(call(
            &s,
            "candidate_advance",
            &json!({"id": "CAND-M", "stage": "hired"})
        )
        .is_err());
        assert!(call(
            &s,
            "candidate_advance",
            &json!({"id": "CAND-X", "stage": "offer"})
        )
        .is_err());
        assert!(call(
            &s,
            "scorecard_add",
            &json!({"candidate_id": "CAND-M", "interviewer": "Hannes Mockinger (mock)", "technical": 9, "culture": 4, "recommendation": "hire"}),
        )
        .is_err());
        let hired = call(
            &s,
            "candidate_hire",
            &json!({"id": "CAND-M", "salary_eur": 55000}),
        )
        .unwrap();
        assert_eq!(hired["stage"], "hired");
        let list = call(&s, "candidate_list", &json!({"stage": "hired"})).unwrap();
        assert_eq!(list.as_array().map(Vec::len), Some(1));
        assert_eq!(
            call(&s, "hire_stats", &json!({})).unwrap()["hired_count"],
            1
        );
    }
}
