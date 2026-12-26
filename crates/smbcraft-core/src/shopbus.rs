//! Watches the craft-biz file bus that the embedded crafts share, and sends
//! SMBCraft's own events on it.
//!
//! This is a small reimplementation of the bus protocol in
//! `craft-biz/src/bus.rs` (kept compatible by the tests below), so SMBCraft
//! needs no dependency outside storytold/craft-libs:
//!
//! ```text
//! <root>/<app>/inbox/<id>.json    waiting events
//! <root>/<app>/done/<id>.json     acknowledged
//! <root>/<app>/failed/<id>.json   rejected, with "error" added
//! ```
//!
//! The embedded crafts drain their own inboxes: BillCraft books ShopCraft
//! orders and approved time, StockCraft moves stock for shop sales and
//! returns, TaskCraft files task requests. SMBCraft never takes events out of
//! their inboxes; it watches what they did:
//!
//! - [`SmbEngine::bus_status`]: waiting, applied and rejected events per
//!   craft, with the reasons of recent rejections.
//! - `bus_watch`: records each event a craft applied or rejected since the
//!   last watch and starts the workflows listening for the kinds that were
//!   applied. Events older than [`FRESH_HOURS`] are recorded without starting
//!   any, so a first watch does not replay history.
//! - [`emit`]: SMBCraft's own events, written as craft-biz `Bus::emit` does
//!   (`task.requested` to TaskCraft, `timesheet.approved` to BillCraft).

use crate::auth::{Permission, Role};
use crate::{SmbEngine, SmbError};
use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Largest event file read, as in craft-biz.
pub const MAX_EVENT_BYTES: u64 = 256 * 1024;
/// The crafts whose bus folders SMBCraft watches, and the permission needed
/// to see their events.
pub const WATCHED: &[(&str, Permission)] = &[
    ("billcraft", Permission::ViewInvoices),
    ("stockcraft", Permission::ViewCatalog),
    ("taskcraft", Permission::ViewTasks),
    ("dealcraft", Permission::ViewClients),
    ("contractcraft", Permission::ViewContracts),
];

/// Whether `role` may see a record of the bus history.
pub(crate) fn may_see_record(role: Role, record: &ImportRecord) -> bool {
    may_see_events(role, &record.inbox)
}

/// Whether `role` may see the events for a craft. One not in [`WATCHED`] is
/// for the CEO.
pub(crate) fn may_see_events(role: Role, craft: &str) -> bool {
    let watched = WATCHED.iter().find(|(app, _)| *app == craft);
    role.has(watched.map_or(Permission::AdminReset, |(_, needs)| *needs))
}
/// The source name SMBCraft's own events carry.
pub const SOURCE: &str = "smbcraft";
/// Watched and sent events remembered (to skip duplicates and show history).
pub const MAX_RECORDS: usize = 1000;
/// Applied events younger than this start workflows when first seen.
pub const FRESH_HOURS: i64 = 24;
/// Events recorded per craft and folder in one watch.
pub const MAX_SCAN: usize = 500;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusEvent {
    pub id: String,
    pub kind: String,
    pub source: String,
    pub target: String,
    pub created: String,
    pub payload: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportRecord {
    pub id: String,
    /// The craft whose bus folder the event was in.
    pub inbox: String,
    pub kind: String,
    pub source: String,
    /// applied, rejected or sent
    pub outcome: String,
    pub note: String,
    pub at: String,
}

/// `CRAFT_BIZ_BUS`, else `%LOCALAPPDATA%\craft-biz\bus`, else `./craft-biz-bus`
/// (the same order as craft-biz).
pub fn default_root() -> PathBuf {
    if let Ok(p) = std::env::var("CRAFT_BIZ_BUS") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    if let Ok(p) = std::env::var("LOCALAPPDATA") {
        if !p.trim().is_empty() {
            return Path::new(&p).join("craft-biz").join("bus");
        }
    }
    PathBuf::from("craft-biz-bus")
}

fn valid_id(s: &str) -> bool {
    s.len() == 36 && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// App names and event kinds as craft-biz accepts them: lower-case ASCII,
/// digits, `-`, `.`, `_`, 1 to 64 characters, no leading dot.
fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && !s.starts_with('.')
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-._".contains(&b))
}

fn io(e: impl std::fmt::Display) -> SmbError {
    SmbError::Io(e.to_string())
}

fn write_atomic(dir: &Path, id: &str, bytes: &[u8]) -> Result<(), SmbError> {
    let tmp = dir.join(format!(".{id}.tmp"));
    fs::write(&tmp, bytes).map_err(io)?;
    fs::rename(&tmp, dir.join(format!("{id}.json"))).map_err(io)
}

fn read_event(path: &Path) -> Option<BusEvent> {
    let name = path.file_name()?.to_str()?;
    fs::metadata(path)
        .ok()
        .filter(|m| m.len() <= MAX_EVENT_BYTES)
        .and_then(|_| fs::read(path).ok())
        .and_then(|b| serde_json::from_slice::<BusEvent>(&b).ok())
        .filter(|ev| valid_id(&ev.id) && format!("{}.json", ev.id) == name)
}

/// Readable events in one of an app's folders (`inbox`, `done`, `failed`),
/// oldest first. Unreadable files are skipped and left where they are.
pub fn events_in(root: &Path, app: &str, folder: &str) -> Result<Vec<BusEvent>, SmbError> {
    let dir = root.join(app).join(folder);
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out: Vec<BusEvent> = fs::read_dir(&dir)
        .map_err(io)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with(".json") && !n.starts_with('.'))
        })
        .filter_map(|p| read_event(&p))
        .collect();
    out.sort_by(|a, b| a.created.cmp(&b.created).then_with(|| a.id.cmp(&b.id)));
    Ok(out)
}

/// Waiting events of one app's inbox, oldest first.
pub fn pending(root: &Path, app: &str) -> Result<Vec<BusEvent>, SmbError> {
    events_in(root, app, "inbox")
}

fn count_json(root: &Path, app: &str, folder: &str) -> usize {
    fs::read_dir(root.join(app).join(folder))
        .map(|d| {
            d.filter_map(Result::ok)
                .filter(|e| {
                    e.file_name()
                        .to_str()
                        .is_some_and(|n| n.ends_with(".json") && !n.starts_with('.'))
                })
                .count()
        })
        .unwrap_or(0)
}

/// Send an event from SMBCraft to `target`'s inbox, as craft-biz `Bus::emit`
/// does: a fresh uuid, pretty JSON, written atomically.
pub fn emit(root: &Path, target: &str, kind: &str, payload: Value) -> Result<BusEvent, SmbError> {
    if !valid_name(target) || !valid_name(kind) {
        return Err(SmbError::Validation(format!(
            "'{target}' / '{kind}' is not a valid bus app and event kind"
        )));
    }
    let ev = BusEvent {
        id: uuid::Uuid::new_v4().to_string(),
        kind: kind.into(),
        source: SOURCE.into(),
        target: target.into(),
        created: Utc::now().to_rfc3339(),
        payload,
        error: None,
    };
    let dir = root.join(target).join("inbox");
    fs::create_dir_all(&dir).map_err(io)?;
    let bytes = serde_json::to_vec_pretty(&ev).map_err(io)?;
    write_atomic(&dir, &ev.id, &bytes)?;
    Ok(ev)
}

fn fresh(created: &str, now: DateTime<Utc>) -> bool {
    DateTime::parse_from_rfc3339(created)
        .map(|t| now.signed_duration_since(t.with_timezone(&Utc)).num_hours() < FRESH_HOURS)
        .unwrap_or(false)
}

impl SmbEngine {
    fn bus_record(&mut self, ev: &BusEvent, app: &str, outcome: &str, note: String) {
        self.ws.shop_imports.push(ImportRecord {
            id: ev.id.clone(),
            inbox: app.into(),
            kind: ev.kind.clone(),
            source: ev.source.clone(),
            outcome: outcome.into(),
            note,
            at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
        });
        let excess = self.ws.shop_imports.len().saturating_sub(MAX_RECORDS);
        self.ws.shop_imports.drain(..excess);
    }

    /// Waiting, applied and rejected events per watched craft, the reasons of
    /// recent rejections, and the recent history.
    pub fn bus_status(&self, root: &Path) -> Value {
        let crafts: Vec<Value> = WATCHED
            .iter()
            .map(|(app, perm)| {
                if !self.role().has(*perm) {
                    return json!({ "craft": app, "can_view": false, "recent_rejections": [] });
                }
                let mut failed = events_in(root, app, "failed").unwrap_or_default();
                failed.reverse();
                let recent_failed: Vec<Value> = failed
                    .into_iter()
                    .take(5)
                    .map(|e| json!({ "id": e.id, "kind": e.kind, "source": e.source, "created": e.created, "error": e.error }))
                    .collect();
                json!({
                    "craft": app,
                    "can_view": true,
                    "waiting": count_json(root, app, "inbox"),
                    "applied": count_json(root, app, "done"),
                    "rejected": count_json(root, app, "failed"),
                    "recent_rejections": recent_failed,
                })
            })
            .collect();
        let recent: Vec<&ImportRecord> = self
            .ws
            .shop_imports
            .iter()
            .rev()
            .filter(|r| may_see_record(self.role(), r))
            .take(50)
            .collect();
        json!({
            "root": root.display().to_string(),
            "linked": self.craft_links().is_some(),
            "crafts": crafts,
            "recent": recent,
        })
    }

    /// Record what the watched crafts applied or rejected since the last
    /// watch and start the workflows listening for the applied kinds. A dry
    /// run reports and records nothing. Inboxes are never touched.
    pub(crate) fn bus_watch(&mut self, root: &Path, dry_run: bool) -> Result<Value, SmbError> {
        let seen: HashSet<String> = self.ws.shop_imports.iter().map(|r| r.id.clone()).collect();
        let now = Utc::now();
        let mut report = Vec::new();
        let mut skipped = Vec::new();
        let mut flows: Vec<(String, Value)> = Vec::new();
        let mut found: Vec<(BusEvent, &str, &str, String)> = Vec::new();
        for (app, perm) in WATCHED {
            if !self.role().has(*perm) {
                skipped.push(*app);
                continue;
            }
            for (folder, outcome) in [("done", "applied"), ("failed", "rejected")] {
                let new: Vec<BusEvent> = events_in(root, app, folder)?
                    .into_iter()
                    .filter(|e| !seen.contains(&e.id))
                    .take(MAX_SCAN)
                    .collect();
                for ev in new {
                    let note = match (outcome, ev.error.as_deref()) {
                        ("rejected", Some(reason)) => reason.to_string(),
                        ("rejected", None) => "rejected without a reason".into(),
                        _ if fresh(&ev.created, now) => {
                            let mut payload = ev.payload.clone();
                            if let Some(o) = payload.as_object_mut() {
                                o.insert("source".into(), json!(ev.source));
                                o.insert("event_id".into(), json!(ev.id));
                                o.insert("craft".into(), json!(app));
                            }
                            flows.push((ev.kind.clone(), payload));
                            format!("applied by {app}")
                        }
                        _ => format!("applied by {app} (older than {FRESH_HOURS} h, no workflows)"),
                    };
                    found.push((ev, app, outcome, note));
                }
            }
        }
        for (ev, app, outcome, note) in &found {
            report.push(json!({
                "id": ev.id, "craft": app, "kind": ev.kind, "source": ev.source,
                "outcome": outcome, "note": note,
            }));
        }
        let mut runs = Vec::new();
        if !dry_run {
            for (ev, app, outcome, note) in found {
                self.bus_record(&ev, app, outcome, note);
            }
            for (kind, payload) in flows {
                for r in self.workflow_event(&kind, payload) {
                    runs.push(self.run_brief(&r));
                }
            }
        }
        Ok(json!({
            "root": root.display().to_string(),
            "dry_run": dry_run,
            "events": report,
            "skipped_crafts": skipped,
            "workflow_runs": runs,
        }))
    }

    /// Send one of SMBCraft's events and keep it in the history.
    pub(crate) fn bus_send(
        &mut self,
        root: &Path,
        target: &str,
        kind: &str,
        payload: Value,
    ) -> Result<BusEvent, SmbError> {
        let ev = emit(root, target, kind, payload)?;
        self.bus_record(&ev, target, "sent", format!("sent to {target}"));
        Ok(ev)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::Role;
    use crate::{dispatch, Command};
    use uuid::Uuid;

    struct TempBus(PathBuf);
    impl Drop for TempBus {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn bus() -> TempBus {
        TempBus(std::env::temp_dir().join(format!("smbcraft-bus-{}", Uuid::new_v4().simple())))
    }

    /// Put an event into `folder` of `target`, as craft-biz leaves it after
    /// `emit` (inbox), `ack` (done) or `reject` (failed, with "error").
    fn place(
        root: &Path,
        (target, folder): (&str, &str),
        source: &str,
        kind: &str,
        created: &str,
        payload: Value,
        error: Option<&str>,
    ) -> Result<String, String> {
        let id = Uuid::new_v4().to_string();
        let mut ev = json!({ "id": id, "kind": kind, "source": source, "target": target, "created": created, "payload": payload });
        if let Some(e) = error {
            ev["error"] = json!(e);
        }
        let dir = root.join(target).join(folder);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec_pretty(&ev).map_err(|e| e.to_string())?;
        write_atomic(&dir, &id, &bytes).map_err(|e| e.to_string())?;
        Ok(id)
    }

    fn watch(e: &mut SmbEngine, root: &Path, dry_run: bool) -> Value {
        dispatch(
            e,
            Command::WatchBus {
                root: Some(root.display().to_string()),
                dry_run,
            },
        )
    }

    fn listen(e: &mut SmbEngine, kind: &str) -> Result<(), String> {
        dispatch(
            e,
            Command::AddWorkflowFromTemplate {
                template: "low_stock_reorder".into(),
            },
        );
        let mut wf = e.ws.workflows.last().cloned().ok_or("no workflow")?;
        wf.trigger = crate::workflows::Trigger::Event { event: kind.into() };
        dispatch(e, Command::SaveWorkflow { workflow: wf });
        Ok(())
    }

    #[test]
    fn watch_records_what_the_crafts_did_and_never_touches_their_inboxes() -> Result<(), String> {
        let b = bus();
        let mut e = SmbEngine::new_with_demo();
        listen(&mut e, "order.paid")?;
        let now = Utc::now().to_rfc3339();
        let invoices_before = e.ws.invoices.clone();
        place(
            &b.0,
            ("billcraft", "inbox"),
            "webshopcraft",
            "order.paid",
            &now,
            json!({ "order_no": "W-9" }),
            None,
        )?;
        place(
            &b.0,
            ("billcraft", "done"),
            "webshopcraft",
            "order.paid",
            &now,
            json!({ "order_no": "W-1" }),
            None,
        )?;
        place(
            &b.0,
            ("billcraft", "done"),
            "webshopcraft",
            "order.paid",
            "2026-01-01T10:00:00+00:00",
            json!({ "order_no": "W-0" }),
            None,
        )?;
        place(
            &b.0,
            ("stockcraft", "failed"),
            "webshopcraft",
            "channel.sale_committed",
            &now,
            json!({}),
            Some("insufficient stock for MUG-01: have 0, sold 1"),
        )?;
        let res = watch(&mut e, &b.0, false);
        assert_eq!(res["ok"], true, "{res}");
        let runs = res["data"]["workflow_runs"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert_eq!(
            runs.len(),
            1,
            "only the fresh applied order starts workflows: {res}"
        );
        assert_eq!(runs[0]["started_by"], "event:order.paid");
        let mut outcomes: Vec<&str> = res["data"]["events"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["outcome"].as_str())
            .collect();
        outcomes.sort_unstable();
        assert_eq!(outcomes, vec!["applied", "applied", "rejected"]);
        assert!(e
            .ws
            .shop_imports
            .iter()
            .any(|r| r.outcome == "rejected" && r.note.contains("MUG-01")));
        assert_eq!(
            pending(&b.0, "billcraft").map_err(|e| e.to_string())?.len(),
            1
        );
        assert_eq!(
            e.ws.invoices, invoices_before,
            "SMBCraft books nothing itself"
        );

        // Seen events are not recorded or started twice.
        let again = watch(&mut e, &b.0, false);
        assert_eq!(again["data"]["events"], json!([]));
        assert_eq!(again["data"]["workflow_runs"], json!([]));

        let status = e.bus_status(&b.0);
        assert_eq!(status["crafts"][0]["waiting"], 1);
        assert_eq!(status["crafts"][0]["applied"], 2);
        assert_eq!(status["crafts"][1]["rejected"], 1);
        assert!(status["crafts"][1]["recent_rejections"][0]["error"]
            .as_str()
            .is_some_and(|r| r.contains("insufficient")));
        Ok(())
    }

    #[test]
    fn dry_runs_record_nothing_and_roles_limit_the_crafts_watched() -> Result<(), String> {
        let b = bus();
        let mut e = SmbEngine::new_with_demo();
        let now = Utc::now().to_rfc3339();
        place(
            &b.0,
            ("billcraft", "done"),
            "webshopcraft",
            "order.paid",
            &now,
            json!({}),
            None,
        )?;
        place(
            &b.0,
            ("stockcraft", "done"),
            "webshopcraft",
            "channel.sale_committed",
            &now,
            json!({}),
            None,
        )?;
        let dry = watch(&mut e, &b.0, true);
        assert_eq!(dry["data"]["events"].as_array().map(Vec::len), Some(2));
        assert!(e.ws.shop_imports.is_empty());

        e.set_role(Role::Stockroom);
        let res = watch(&mut e, &b.0, false);
        assert_eq!(
            res["data"]["skipped_crafts"],
            json!(["billcraft", "dealcraft", "contractcraft"])
        );
        assert_eq!(e.ws.shop_imports.len(), 1);
        assert_eq!(
            e.bus_status(&b.0)["crafts"][0]["recent_rejections"],
            json!([])
        );
        Ok(())
    }

    #[test]
    fn sent_events_match_craft_biz_files_and_are_not_watched_twice() -> Result<(), String> {
        let b = bus();
        let mut e = SmbEngine::new_with_demo();
        let ev = e
            .bus_send(
                &b.0,
                "taskcraft",
                "task.requested",
                json!({ "title": "Reorder MUG-01" }),
            )
            .map_err(|e| e.to_string())?;
        let path =
            b.0.join("taskcraft")
                .join("inbox")
                .join(format!("{}.json", ev.id));
        let raw: Value = serde_json::from_slice(&fs::read(&path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        assert_eq!(raw["source"], SOURCE);
        assert_eq!(raw["target"], "taskcraft");
        assert!(raw.get("error").is_none());
        assert!(DateTime::parse_from_rfc3339(raw["created"].as_str().unwrap_or_default()).is_ok());
        // TaskCraft applies it: the watch already knows it as sent.
        let done = b.0.join("taskcraft").join("done");
        fs::create_dir_all(&done).map_err(|e| e.to_string())?;
        fs::rename(&path, done.join(format!("{}.json", ev.id))).map_err(|e| e.to_string())?;
        let res = watch(&mut e, &b.0, false);
        assert_eq!(res["data"]["events"], json!([]));
        assert!(emit(&b.0, "Task Craft", "task.requested", json!({})).is_err());
        Ok(())
    }
}
