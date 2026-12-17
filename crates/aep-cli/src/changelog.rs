//! `aep changelog`: draft release notes from integrated stories. Read-only:
//! it reads records and local Git (never fetches) and writes nothing.
use crate::commands::Outcome;
use aep_core::{Kind, Record, Result, scope_stories};
use aep_store::{Snapshot, Store, git};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub struct Options<'a> {
    pub since: Option<&'a str>,
    pub release: Option<&'a str>,
    pub change: Option<&'a str>,
    pub tag_match: &'a str,
}

fn is_ancestor(root: &std::path::Path, commit: &str, of: &str) -> bool {
    git(root, &["merge-base", "--is-ancestor", commit, of]).is_ok()
}
fn has_commit(root: &std::path::Path, commit: &str) -> bool {
    git(root, &["cat-file", "-e", &format!("{commit}^{{commit}}")]).is_ok()
}

pub fn run(s: &Store, snap: &Snapshot, o: &Options) -> Result<Outcome> {
    let root = &s.root;
    // The range start: an explicit ref, else the latest matching tag.
    let (start, range) = match o.since {
        Some(r) => {
            let commit = git(root, &["rev-parse", "--verify", &format!("{r}^{{commit}}")])
                .map_err(|_| {
                    aep_core::Error::input(format!("{r} is not a commit in this repository"))
                })?;
            (Some(commit), json!({"since": r, "source": "--since"}))
        }
        None => match git(
            root,
            &[
                "describe",
                "--tags",
                "--abbrev=0",
                "--match",
                o.tag_match,
                "HEAD",
            ],
        ) {
            Ok(tag) => {
                let commit = git(root, &["rev-parse", &format!("{tag}^{{commit}}")])?;
                let at_head = git(root, &["rev-parse", "HEAD"]).is_ok_and(|h| h == commit);
                (
                    Some(commit),
                    json!({"since": tag, "source": "latest tag", "tag_is_head": at_head}),
                )
            }
            Err(_) => (
                None,
                json!({"since": null, "source": format!("no tag matching {}", o.tag_match)}),
            ),
        },
    };
    let scope: Option<BTreeSet<String>> = match (o.release, o.change) {
        (None, None) => None,
        (release, change) => {
            let mut sets = vec![];
            for (id, kind) in [(release, Kind::Release), (change, Kind::Change)] {
                if let Some(id) = id {
                    crate::commands::subject(snap, id, kind)?;
                    sets.push(scope_stories(&[id.to_string()], &snap.records));
                }
            }
            sets.into_iter()
                .reduce(|a, b| a.intersection(&b).cloned().collect())
        }
    };
    let receipt = |id: &str| snap.get(id).ok().filter(|r| r.kind == Kind::Delivery);

    // Each story yields at most one candidate: its current receipt, or for a
    // reopened story the receipt it was integrated with before.
    let mut entries: Vec<(&Record, &Record)> = vec![];
    let mut excluded = vec![];
    for story in snap
        .records
        .iter()
        .filter(|r| r.kind == Kind::Story && r.status != "cancelled")
    {
        if scope.as_ref().is_some_and(|ids| !ids.contains(&story.id)) {
            continue;
        }
        let integrated = ["integrated", "released"].contains(&story.status.as_str());
        let current = story.text("delivery").and_then(receipt);
        let (delivery, reopened) = match (integrated, current) {
            (true, Some(d)) => (d, false),
            (false, _) => match story
                .refs
                .iter()
                .filter_map(|id| receipt(id))
                // `reopen` appends, so the last one is the latest integration.
                .rfind(|d| d.status == "integrated")
            {
                Some(d) => (d, true),
                None => continue,
            },
            (true, None) => continue,
        };
        let Some(head) = delivery.text("integration_head") else {
            continue;
        };
        if !has_commit(root, head) {
            excluded.push(json!({"id":story.id,"title":story.title,"reason":"commit unknown locally; fetch it","commit":head}));
            continue;
        }
        if start.as_deref().is_some_and(|s| is_ancestor(root, head, s)) {
            continue;
        }
        if !is_ancestor(root, head, "HEAD") {
            excluded.push(json!({"id":story.id,"title":story.title,"reason":"on another branch","commit":head}));
            continue;
        }
        if reopened {
            excluded.push(json!({"id":story.id,"title":story.title,"reason":"reopened after integration","commit":head}));
            continue;
        }
        entries.push((story, delivery));
    }

    // Order by Git history, oldest first, then by story ID.
    let spec = start
        .as_ref()
        .map_or("HEAD".to_string(), |s| format!("{s}..HEAD"));
    let position: BTreeMap<String, usize> =
        git(root, &["rev-list", "--topo-order", "--reverse", &spec])
            .unwrap_or_default()
            .lines()
            .enumerate()
            .map(|(i, c)| (c.to_string(), i))
            .collect();
    let full = |d: &Record| {
        let head = d.text("integration_head").unwrap_or("");
        git(root, &["rev-parse", head]).unwrap_or_else(|_| head.to_string())
    };
    let mut keyed: Vec<(usize, &Record, &Record, String)> = entries
        .into_iter()
        .map(|(story, d)| {
            let commit = full(d);
            (
                position.get(&commit).copied().unwrap_or(usize::MAX),
                story,
                d,
                commit,
            )
        })
        .collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.id.cmp(&b.1.id)));

    let mut groups: Vec<(Option<String>, Vec<Value>)> = vec![];
    for (_, story, d, commit) in keyed {
        let change = group_of(story, snap);
        let mut notes = vec![];
        match d.data.get("tree_verified").and_then(Value::as_bool) {
            Some(true) => {}
            Some(false) => notes.push("integrated tree not verified"),
            None => notes.push("tree unknown"),
        }
        if d.text("claim_origin") == Some("outside_aep") {
            notes.push("integrated outside AEP");
        } else if d.text("evidence_class") == Some("attributed_git_inspection") {
            notes.push("imported integration");
        }
        let also: Vec<&str> = story
            .change_ids()
            .into_iter()
            .filter(|c| Some(*c) != change.as_deref())
            .collect();
        let entry = json!({"id":story.id,"title":story.title,"status":story.status,
            "commit":commit.get(..12).unwrap_or(&commit),"integrated_at":d.created_at,
            "notes":notes,"also_changes":also});
        match groups.iter_mut().find(|(c, _)| *c == change) {
            Some((_, list)) => list.push(entry),
            None => groups.push((change, vec![entry])),
        }
    }
    let groups: Vec<Value> = groups
        .into_iter()
        .map(|(change, stories)| {
            let title = change
                .as_deref()
                .and_then(|c| snap.get(c).ok())
                .map(|c| c.title.clone())
                .unwrap_or_else(|| "Other work".into());
            json!({"change":change,"title":title,"stories":stories})
        })
        .collect();
    Ok(Outcome::ok(
        json!({"range":range,"groups":groups,"excluded":excluded}),
    ))
}

/// The one group a story is listed under: its `change`, else the lowest of its
/// `changes`, else a change whose refs reach it, else none ("Other work").
fn group_of(story: &Record, snap: &Snapshot) -> Option<String> {
    if let Some(c) = &story.change {
        return Some(c.clone());
    }
    if let Some(c) = story.changes.iter().min() {
        return Some(c.clone());
    }
    snap.records
        .iter()
        .filter(|c| c.kind == Kind::Change && c.status != "cancelled")
        .find(|c| scope_stories(std::slice::from_ref(&c.id), &snap.records).contains(&story.id))
        .map(|c| c.id.clone())
}
