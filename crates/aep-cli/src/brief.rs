//! `aep brief`: one read-only view for an agent returning to a project. It is
//! assembled from AEP records, readiness and the local Git state; it writes
//! nothing and decides nothing.
use crate::commands::{Outcome, check, roadmap_progress};
use aep_core::{Kind, Record, Result, readiness};
use aep_store::{Snapshot, Store, git};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub fn run(s: &Store, snap: &Snapshot) -> Result<Outcome> {
    let stories: Vec<&Record> = snap
        .records
        .iter()
        .filter(|r| r.kind == Kind::Story)
        .collect();
    let mut by_status: BTreeMap<&str, usize> = BTreeMap::new();
    for r in &stories {
        *by_status.entry(r.status.as_str()).or_default() += 1;
    }
    // The same result `aep check` gives, counted rather than repeated.
    let errors = check(s, snap)?.diagnostics.len();
    // --no-optional-locks: reading the status must not refresh .git/index.
    let dirty = git(
        &s.root,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain",
            "--untracked-files=all",
        ],
    )
    .ok()
    .map(|out| out.lines().filter(|l| !l.trim().is_empty()).count());
    let where_ = json!({
        "branch": git(&s.root, &["rev-parse", "--abbrev-ref", "HEAD"]).ok(),
        "head": git(&s.root, &["rev-parse", "--short", "HEAD"]).ok(),
        "uncommitted_files": dirty,
        "stories": by_status,
        "roadmap": roadmap_progress(snap),
        "check": {"pass": errors == 0, "errors": errors},
    });

    // Drafts with content are waiting for someone to accept them.
    let awaiting: Vec<Value> = snap
        .records
        .iter()
        .filter(|r| {
            matches!(r.kind, Kind::Decision | Kind::Change | Kind::Roadmap)
                && ["draft", "pending"].contains(&r.status.as_str())
                && !r.description.trim().is_empty()
        })
        .map(|r| json!({"id":r.id,"kind":r.kind,"title":r.title,"status":r.status,"command":format!("aep {} accept {} --by <person>", r.kind.name(), r.id)}))
        .chain(
            snap.records
                .iter()
                .filter(|r| r.kind == Kind::Gate && r.status == "fail")
                .map(|r| json!({"id":r.id,"kind":r.kind,"title":r.title,"status":r.status,"command":format!("aep gate evaluate {}", r.id)})),
        )
        .collect();

    let next = next_step(s, snap, &stories);
    let decisions = recent_decisions(snap, 5);
    Ok(Outcome::ok(json!({
        "where": where_,
        "awaiting_acceptance": awaiting,
        "next": next,
        "recent_decisions": decisions,
    })))
}

/// The single most useful next step, in order: resume an active attempt, start
/// a ready story, publish or close integrated work, or name what blocks.
fn next_step(s: &Store, snap: &Snapshot, stories: &[&Record]) -> Value {
    if let Some(a) = aep_core::active_attempts(&snap.records).first() {
        let story = a.refs.first().cloned().unwrap_or_default();
        return json!({"step":"resume","story":story,"attempt":a.id,"attempt_status":a.status,"worktree":crate::workflow::locate_worktree(s, a).ok().flatten(),
            "detail":format!("Resume {story} in its attempt {} ({})", a.id, a.status),
            "command":format!("aep context {story}")});
    }
    let mut blocked = vec![];
    for story in stories
        .iter()
        .filter(|r| ["pending", "ready"].contains(&r.status.as_str()))
    {
        let ready = readiness(story, &snap.records, &s.config);
        if ready.ready {
            return json!({"step":"dispatch","story":story.id,"title":story.title,
                "detail":format!("{} is ready to start", story.id),
                "command":format!("aep dispatch start --story {} --base HEAD --owner <you>", story.id)});
        }
        blocked.push(json!({"story":story.id,"reasons":ready.reasons}));
    }
    for change in snap.records.iter().filter(|r| {
        r.kind == Kind::Change && ["accepted", "published"].contains(&r.status.as_str())
    }) {
        let linked: Vec<_> = stories
            .iter()
            .filter(|r| r.change_ids().contains(&change.id.as_str()) && r.status != "cancelled")
            .collect();
        if !linked.is_empty()
            && linked
                .iter()
                .all(|r| ["integrated", "released"].contains(&r.status.as_str()))
        {
            let (step, command) = if change.status == "accepted" {
                (
                    "publish",
                    format!("aep spec publish --change {}", change.id),
                )
            } else {
                ("close", format!("aep change close {}", change.id))
            };
            return json!({"step":step,"change":change.id,
                "detail":format!("Every story of {} is integrated", change.id),"command":command});
        }
    }
    if blocked.is_empty() {
        return json!({"step":"none","detail":"No open stories; plan the next work from the roadmap","command":"aep roadmap list"});
    }
    blocked.truncate(3);
    json!({"step":"blocked","detail":"No story is ready; resolve the first blocker","blocked":blocked,"command":"aep status"})
}

/// Decisions accepted or superseded most recently, with the note recorded on
/// the event that changed them (when one was given).
fn recent_decisions(snap: &Snapshot, limit: usize) -> Vec<Value> {
    let mut found: Vec<(String, Value)> = vec![];
    for d in snap.records.iter().filter(|r| {
        r.kind == Kind::Decision && ["accepted", "superseded"].contains(&r.status.as_str())
    }) {
        let event = snap
            .records
            .iter()
            .filter(|e| {
                e.kind == Kind::Event
                    && e.data
                        .get("transitions")
                        .and_then(Value::as_array)
                        .is_some_and(|ts| {
                            ts.iter().any(|t| {
                                t["id"] == d.id.as_str()
                                    && ["accepted", "superseded"]
                                        .contains(&t["to"].as_str().unwrap_or(""))
                                    && t["from"] != t["to"]
                            })
                        })
            })
            .max_by(|a, b| a.text("recorded_at").cmp(&b.text("recorded_at")));
        let when = event
            .and_then(|e| e.text("recorded_at"))
            .or(d.updated_at.as_deref())
            .unwrap_or("")
            .to_string();
        let note = event
            .map(|e| e.description.clone())
            .filter(|n| !n.trim().is_empty());
        found.push((
            when.clone(),
            json!({"id":d.id,"title":d.title,"status":d.status,"at":when,"accepted_by":d.text("accepted_by"),"superseded_by":d.text("superseded_by"),"note":note}),
        ));
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().take(limit).map(|(_, v)| v).collect()
}
