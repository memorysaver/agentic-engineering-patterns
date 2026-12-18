//! Native CI provenance (#111): AEP asks the CI service itself whether one exact
//! commit passed, and keeps an identity anyone can ask about again later.
//!
//! GitHub and GitLab are reached through the user's own `gh api` and `glab api`,
//! so AEP gains no network client or token handling of its own. A project
//! verifier (`provider = "command"`) covers other services at a lower assurance.
use crate::workflow::execute_limited;
use aep_core::{Error, Provenance, Result, digest, path_overlap};
use aep_store::{Store, git};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// API answers can list a hundred runs or jobs; keep far more than a check log.
const API_OUTPUT_LIMIT: usize = 8 << 20;

/// The candidate a provenance check is about.
pub struct Candidate<'a> {
    pub story: &'a str,
    pub attempt: &'a str,
    pub check: &'a str,
    pub head: &'a str,
    pub base: &'a str,
    pub fingerprint: &'a str,
}

/// What the CI service said: `pass`, `fail` or `blocked`, with the identity
/// to record and, unless it passed, the reason.
#[derive(Debug)]
pub struct Observation {
    pub status: &'static str,
    pub provenance: Option<Value>,
    pub reason: Option<String>,
}
impl Observation {
    fn blocked(reason: impl Into<String>) -> Self {
        Self {
            status: "blocked",
            provenance: None,
            reason: Some(reason.into()),
        }
    }
    fn fail(reason: impl Into<String>) -> Self {
        Self {
            status: "fail",
            provenance: None,
            reason: Some(reason.into()),
        }
    }
}

pub fn observe(s: &Store, policy: &Provenance, c: &Candidate, seconds: u64) -> Observation {
    match observe_inner(s, policy, c, seconds) {
        Ok(o) => o,
        Err(e) => Observation::blocked(e.to_string()),
    }
}

fn observe_inner(s: &Store, p: &Provenance, c: &Candidate, seconds: u64) -> Result<Observation> {
    // The policy is the integration base's; the candidate must not change what judges it.
    let protected = protected_paths(s, p, c.base)?;
    let changed = changed_paths(s, c.base, c.head)?;
    let touched: Vec<String> = changed
        .iter()
        .filter(|path| protected.iter().any(|rule| rule.covers(path)))
        .cloned()
        .collect();
    if !touched.is_empty() {
        return Ok(Observation::fail(format!(
            "The candidate changes CI configuration that judges it: {}",
            touched.join(", ")
        )));
    }
    let mut observed = match p.provider.as_str() {
        "github" => github(s, p, c, seconds)?,
        "gitlab" => gitlab(s, p, c, seconds)?,
        "command" => verifier(s, p, c, seconds)?,
        other => return Err(Error::input(format!("Unknown provenance provider {other}"))),
    };
    if let Some(record) = observed.provenance.as_mut() {
        let attested = attestation(record);
        let obj = record.as_object_mut().expect("provenance is an object");
        obj.insert("attestation_digest".into(), json!(attested));
        obj.insert("policy".into(), json!(p));
        obj.insert(
            "protected".into(),
            json!(protected.iter().map(|r| r.text.clone()).collect::<Vec<_>>()),
        );
    }
    Ok(observed)
}

/// Asks the CI service again about recorded evidence. Read-only: the answer
/// says whether the service still stands behind the identity on record.
pub fn reverify(s: &Store, evidence: &aep_core::Record, base: &str) -> Result<Value> {
    let recorded = evidence
        .data
        .get("provenance")
        .and_then(Value::as_object)
        .ok_or_else(|| Error::input(format!("{} carries no CI provenance", evidence.id)))?;
    let policy: Provenance = serde_json::from_value(
        recorded
            .get("policy")
            .cloned()
            .ok_or_else(|| Error::input("Recorded provenance has no policy"))?,
    )
    .map_err(|e| Error::input(format!("Recorded provenance policy is unreadable: {e}")))?;
    let text = |key: &str| evidence.text(key).unwrap_or_default().to_string();
    let (story, attempt) = (
        evidence.refs.first().cloned().unwrap_or_default(),
        evidence.refs.get(1).cloned().unwrap_or_default(),
    );
    let (check, head, fingerprint) = (text("check_id"), text("head"), text("fingerprint"));
    let candidate = Candidate {
        story: &story,
        attempt: &attempt,
        check: &check,
        head: &head,
        base,
        fingerprint: &fingerprint,
    };
    let seconds = 300;
    let current = observe(s, &policy, &candidate, seconds);
    let mut differences = vec![];
    if current.status != "pass" {
        differences.push(format!(
            "CI now reports {}{}",
            current.status,
            current
                .reason
                .as_deref()
                .map(|r| format!(": {r}"))
                .unwrap_or_default()
        ));
    }
    if let Some(now) = current.provenance.as_ref() {
        for key in [
            "run_id",
            "run_attempt",
            "job_id",
            "head_sha",
            "attestation_digest",
        ] {
            let (was, is) = (recorded.get(key), now.get(key));
            if was != is {
                differences.push(format!(
                    "{key} was {} and is now {}",
                    was.unwrap_or(&Value::Null),
                    is.unwrap_or(&Value::Null)
                ));
            }
        }
    }
    let verified = differences.is_empty() && evidence.status == "pass";
    Ok(json!({
        "evidence": evidence.id,
        "status": if verified { "verified" } else { "changed" },
        "differences": differences,
        "current": current.provenance,
    }))
}

// ---------------------------------------------------------------- integrity

struct Protected {
    text: String,
    glob: bool,
}
impl Protected {
    fn covers(&self, path: &str) -> bool {
        if self.glob {
            glob_match(&self.text, path)
        } else {
            path_overlap(&self.text, path)
        }
    }
}
fn exact(text: &str) -> Protected {
    Protected {
        text: text.into(),
        glob: false,
    }
}

fn protected_paths(s: &Store, p: &Provenance, base: &str) -> Result<Vec<Protected>> {
    let mut out = vec![];
    match p.provider.as_str() {
        "github" => {
            out.push(exact(".github/workflows/"));
            out.push(exact(".github/actions/"));
            if let Some(w) = &p.workflow {
                out.push(exact(w));
            }
        }
        "gitlab" => {
            let config = p.gitlab_config();
            out.push(exact(config));
            for include in gitlab_local_includes(s, base, config)? {
                let glob = include.contains('*');
                out.push(Protected {
                    text: include,
                    glob,
                });
            }
        }
        _ => {}
    }
    out.extend(p.protect.iter().map(|path| exact(path)));
    Ok(out)
}

fn changed_paths(s: &Store, base: &str, head: &str) -> Result<Vec<String>> {
    if base.is_empty() {
        return Err(Error::blocked(
            "The attempt has no base, so changes to CI configuration cannot be checked",
        ));
    }
    // Without --no-renames a renamed CI file would show only its new name.
    Ok(git(
        &s.root,
        &[
            "-c",
            "core.quotePath=false",
            "diff",
            "--no-renames",
            "--name-only",
            base,
            head,
            "--",
        ],
    )?
    .lines()
    .map(str::to_string)
    .collect())
}

/// Local includes named by the GitLab configuration at `base`, followed
/// through included files. Remote, template, project and component includes
/// live outside the repository and are not checked.
fn gitlab_local_includes(s: &Store, base: &str, config: &str) -> Result<Vec<String>> {
    let mut found = BTreeSet::new();
    let mut queue = vec![config.to_string()];
    let mut seen = BTreeSet::new();
    let mut files: Option<Vec<String>> = None;
    while let Some(path) = queue.pop() {
        if !seen.insert(path.clone()) || seen.len() > 64 {
            continue;
        }
        let spec = format!("{base}:{path}");
        let Ok(text) = git(&s.root, &["show", &spec]) else {
            if path == config {
                return Err(Error::blocked(format!(
                    "GitLab configuration {config} does not exist at the attempt base"
                )));
            }
            continue;
        };
        let yaml: serde_yaml_ng::Value = serde_yaml_ng::from_str(&text).map_err(|e| {
            Error::blocked(format!("GitLab configuration {path} is unreadable: {e}"))
        })?;
        for include in local_includes(&yaml) {
            if include.contains('*') {
                let all = match &files {
                    Some(f) => f,
                    None => files.insert(
                        git(&s.root, &["ls-tree", "-r", "--name-only", base])?
                            .lines()
                            .map(str::to_string)
                            .collect(),
                    ),
                };
                queue.extend(all.iter().filter(|f| glob_match(&include, f)).cloned());
            } else {
                queue.push(include.clone());
            }
            found.insert(include);
        }
    }
    Ok(found.into_iter().collect())
}

fn local_includes(yaml: &serde_yaml_ng::Value) -> Vec<String> {
    use serde_yaml_ng::Value as Y;
    let Some(include) = yaml.get("include") else {
        return vec![];
    };
    let entries: Vec<&Y> = match include {
        Y::Sequence(items) => items.iter().collect(),
        other => vec![other],
    };
    entries
        .into_iter()
        .filter_map(|entry| match entry {
            Y::String(path) if !path.starts_with("http://") && !path.starts_with("https://") => {
                Some(path.clone())
            }
            Y::Mapping(_) => entry.get("local").and_then(Y::as_str).map(str::to_string),
            _ => None,
        })
        .map(|path| path.trim_start_matches('/').to_string())
        .collect()
}

/// GitLab's include globs: `*` stays within a directory, `**` crosses them.
fn glob_match(pattern: &str, path: &str) -> bool {
    fn go(p: &[u8], s: &[u8]) -> bool {
        match p {
            [] => s.is_empty(),
            [b'*', b'*', rest @ ..] => (0..=s.len()).any(|i| go(rest, &s[i..])),
            [b'*', rest @ ..] => (0..=s.len())
                .take_while(|&i| i == 0 || s[i - 1] != b'/')
                .any(|i| go(rest, &s[i..])),
            [c, rest @ ..] => s.first() == Some(c) && go(rest, &s[1..]),
        }
    }
    go(
        pattern.trim_start_matches('/').as_bytes(),
        path.trim_start_matches('/').as_bytes(),
    )
}

// ---------------------------------------------------------------- services

fn api(s: &Store, tool: &str, host: Option<&str>, path: &str, seconds: u64) -> Result<Value> {
    let mut argv = vec![tool.to_string(), "api".into()];
    if let Some(host) = host {
        argv.extend(["--hostname".into(), host.into()]);
    }
    argv.push(path.into());
    let result = execute_limited(&argv, &s.root, seconds, &[], API_OUTPUT_LIMIT)
        .map_err(|e| Error::blocked(format!("Cannot run `{tool} api`: {e}")))?;
    if result.code != Some(0) || result.timed_out || result.cancelled || result.truncated {
        let why = result.stderr.trim();
        let why: String = why.chars().take(400).collect();
        return Err(Error::blocked(format!(
            "`{tool} api {path}` did not answer{}",
            if why.is_empty() {
                String::new()
            } else {
                format!(": {why}")
            }
        )));
    }
    serde_json::from_str(&result.stdout)
        .map_err(|e| Error::blocked(format!("`{tool} api {path}` returned unreadable JSON: {e}")))
}

fn accepted(events: &[String], event: Option<&str>) -> bool {
    events.is_empty() || event.is_some_and(|e| events.iter().any(|x| x == e))
}

fn max_by_id<'a>(items: impl Iterator<Item = &'a Value>) -> Option<&'a Value> {
    items.max_by_key(|v| v.get("id").and_then(Value::as_u64).unwrap_or(0))
}

fn github(s: &Store, p: &Provenance, c: &Candidate, seconds: u64) -> Result<Observation> {
    let workflow = p.workflow.as_deref().unwrap_or_default();
    let file = workflow.rsplit('/').next().unwrap_or(workflow);
    let host = p.host.as_deref();
    let runs = api(
        s,
        "gh",
        host,
        &format!(
            "repos/{}/actions/workflows/{file}/runs?head_sha={}&per_page=100",
            p.repository, c.head
        ),
        seconds,
    )?;
    let empty = vec![];
    let runs = runs
        .get("workflow_runs")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    // Only the latest run of this workflow on this exact commit counts, so a
    // green run cannot outlive a later red one.
    let Some(run) = max_by_id(runs.iter().filter(|r| {
        r.get("head_sha").and_then(Value::as_str) == Some(c.head)
            && r.get("path")
                .and_then(Value::as_str)
                .map(|path| path.split('@').next().unwrap_or(path))
                == Some(workflow)
            && accepted(&p.events, r.get("event").and_then(Value::as_str))
    })) else {
        return Ok(Observation::blocked(format!(
            "No run of {workflow} on {} for {}",
            p.repository, c.head
        )));
    };
    let run_id = run.get("id").and_then(Value::as_u64).unwrap_or(0);
    let run_attempt = run.get("run_attempt").and_then(Value::as_u64).unwrap_or(1);
    let jobs = api(
        s,
        "gh",
        host,
        &format!(
            "repos/{}/actions/runs/{run_id}/attempts/{run_attempt}/jobs?per_page=100",
            p.repository
        ),
        seconds,
    )?;
    let jobs = jobs.get("jobs").and_then(Value::as_array).unwrap_or(&empty);
    let named: Vec<&Value> = jobs
        .iter()
        .filter(|j| j.get("name").and_then(Value::as_str) == Some(p.job.as_str()))
        .collect();
    let job = match named.as_slice() {
        [job] => *job,
        [] => {
            return Ok(Observation::blocked(format!(
                "Run {run_id} has no job named {}",
                p.job
            )));
        }
        _ => {
            return Ok(Observation::blocked(format!(
                "Run {run_id} has more than one job named {}; name one job exactly",
                p.job
            )));
        }
    };
    let status = job.get("status").and_then(Value::as_str).unwrap_or("");
    let conclusion = job.get("conclusion").and_then(Value::as_str).unwrap_or("");
    let verdict = if status != "completed" {
        "blocked"
    } else if conclusion == "success" {
        "pass"
    } else {
        "fail"
    };
    let record = json!({
        "provider": "github",
        "host": p.host.clone().unwrap_or_else(|| "github.com".into()),
        "repository": p.repository,
        "workflow": workflow,
        "workflow_blob": blob(s, c.head, workflow),
        "event": run.get("event"),
        "run_id": run_id,
        "run_attempt": run_attempt,
        "job": p.job,
        "job_id": job.get("id"),
        "head_sha": c.head,
        "conclusion": if status == "completed" { conclusion } else { status },
        "completed_at": job.get("completed_at"),
        "url": job.get("html_url").or_else(|| run.get("html_url")),
        "assurance": "provider-api",
    });
    Ok(Observation {
        status: verdict,
        reason: (verdict != "pass").then(|| {
            format!(
                "Job {} in run {run_id} is {}",
                p.job,
                if status == "completed" {
                    conclusion
                } else {
                    status
                }
            )
        }),
        provenance: Some(record),
    })
}

fn gitlab(s: &Store, p: &Provenance, c: &Candidate, seconds: u64) -> Result<Observation> {
    let project = p.repository.replace('/', "%2F");
    let config = p.gitlab_config();
    let host = p.host.as_deref();
    // The pipeline must have been built from the configuration this policy names.
    let settings = api(s, "glab", host, &format!("projects/{project}"), seconds)?;
    let used = settings
        .get("ci_config_path")
        .and_then(Value::as_str)
        .filter(|v| !v.is_empty())
        .unwrap_or(".gitlab-ci.yml");
    if used != config {
        return Ok(Observation::blocked(format!(
            "{} builds pipelines from {used}, not {config}",
            p.repository
        )));
    }
    let pipelines = api(
        s,
        "glab",
        host,
        &format!(
            "projects/{project}/pipelines?sha={}&per_page=100&order_by=id&sort=desc",
            c.head
        ),
        seconds,
    )?;
    let empty = vec![];
    let pipelines = pipelines.as_array().unwrap_or(&empty);
    let Some(pipeline) = max_by_id(pipelines.iter().filter(|r| {
        r.get("sha").and_then(Value::as_str) == Some(c.head)
            && accepted(&p.events, r.get("source").and_then(Value::as_str))
    })) else {
        return Ok(Observation::blocked(format!(
            "No pipeline on {} for {}",
            p.repository, c.head
        )));
    };
    let pipeline_id = pipeline.get("id").and_then(Value::as_u64).unwrap_or(0);
    let jobs = api(
        s,
        "glab",
        host,
        &format!(
            "projects/{project}/pipelines/{pipeline_id}/jobs?include_retried=true&per_page=100"
        ),
        seconds,
    )?;
    let jobs = jobs.as_array().unwrap_or(&empty);
    // A retry is a new job with the same name; the latest one decides.
    let Some(job) = max_by_id(
        jobs.iter()
            .filter(|j| j.get("name").and_then(Value::as_str) == Some(p.job.as_str())),
    ) else {
        return Ok(Observation::blocked(format!(
            "Pipeline {pipeline_id} has no job named {}",
            p.job
        )));
    };
    let status = job.get("status").and_then(Value::as_str).unwrap_or("");
    // allow_failure lets a pipeline pass; it never makes this job's failure a pass.
    let verdict = match status {
        "success" => "pass",
        "failed" | "canceled" | "skipped" => "fail",
        _ => "blocked",
    };
    let record = json!({
        "provider": "gitlab",
        "host": p.host.clone().unwrap_or_else(|| "gitlab.com".into()),
        "repository": p.repository,
        "workflow": config,
        "workflow_blob": blob(s, c.head, config),
        "event": pipeline.get("source"),
        "run_id": pipeline_id,
        "run_attempt": Value::Null,
        "job": p.job,
        "job_id": job.get("id"),
        "head_sha": c.head,
        "conclusion": status,
        "completed_at": job.get("finished_at"),
        "url": job.get("web_url").or_else(|| pipeline.get("web_url")),
        "assurance": "provider-api",
    });
    Ok(Observation {
        status: verdict,
        reason: (verdict != "pass")
            .then(|| format!("Job {} in pipeline {pipeline_id} is {status}", p.job)),
        provenance: Some(record),
    })
}

const VERIFIER_REQUIRED: [&str; 5] = ["provider", "repository", "run_id", "head_sha", "conclusion"];
const VERIFIER_OPTIONAL: [&str; 6] = [
    "run_attempt",
    "job",
    "job_id",
    "url",
    "completed_at",
    "event",
];

/// A project verifier for other CI services. It runs from the integration
/// checkout, never the candidate, and must print one JSON object with fixed keys.
fn verifier(s: &Store, p: &Provenance, c: &Candidate, seconds: u64) -> Result<Observation> {
    let env = [
        ("AEP_STORY", c.story),
        ("AEP_ATTEMPT", c.attempt),
        ("AEP_HEAD", c.head),
        ("AEP_FINGERPRINT", c.fingerprint),
        ("AEP_CHECK", c.check),
    ];
    let result = execute_limited(&p.verifier, &s.root, seconds, &env, 65536)?;
    if result.code != Some(0) || result.timed_out || result.cancelled {
        return Ok(Observation::blocked(format!(
            "The verifier did not answer: {}",
            result.stderr.trim().chars().take(400).collect::<String>()
        )));
    }
    let answer: Map<String, Value> = match serde_json::from_str(result.stdout.trim()) {
        Ok(Value::Object(map)) => map,
        _ => {
            return Ok(Observation::blocked(
                "The verifier must print exactly one JSON object",
            ));
        }
    };
    let unknown: Vec<&String> = answer
        .keys()
        .filter(|k| {
            !VERIFIER_REQUIRED.contains(&k.as_str()) && !VERIFIER_OPTIONAL.contains(&k.as_str())
        })
        .collect();
    let absent: Vec<&str> = VERIFIER_REQUIRED
        .iter()
        .copied()
        .filter(|k| answer.get(*k).is_none_or(Value::is_null))
        .collect();
    if !unknown.is_empty() || !absent.is_empty() {
        return Ok(Observation::blocked(format!(
            "The verifier's answer has unknown keys {unknown:?} or lacks {absent:?}"
        )));
    }
    if answer.get("head_sha").and_then(Value::as_str) != Some(c.head) {
        return Ok(Observation::fail(format!(
            "The verifier reported a different commit than {}",
            c.head
        )));
    }
    let conclusion = answer
        .get("conclusion")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let mut record = answer;
    record.insert("assurance".into(), json!("project-verifier"));
    let verdict = if conclusion == "success" {
        "pass"
    } else {
        "fail"
    };
    Ok(Observation {
        status: verdict,
        reason: (verdict != "pass").then(|| format!("The verifier reports {conclusion}")),
        provenance: Some(Value::Object(record)),
    })
}

fn blob(s: &Store, head: &str, path: &str) -> Value {
    git(&s.root, &["rev-parse", &format!("{head}:{path}")])
        .map(Value::String)
        .unwrap_or(Value::Null)
}

/// A digest over what the service answered, so a copied or edited record
/// stops matching when the service is asked again.
fn attestation(record: &Value) -> String {
    let pick = |k: &str| record.get(k).cloned().unwrap_or(Value::Null);
    let answered = json!({
        "provider": pick("provider"),
        "host": pick("host"),
        "repository": pick("repository"),
        "run_id": pick("run_id"),
        "run_attempt": pick("run_attempt"),
        "job_id": pick("job_id"),
        "head_sha": pick("head_sha"),
        "conclusion": pick("conclusion"),
        "completed_at": pick("completed_at"),
    });
    digest(serde_json::to_vec(&answered).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gitlab_globs_follow_directories() {
        assert!(glob_match("ci/*.yml", "ci/test.yml"));
        assert!(!glob_match("ci/*.yml", "ci/deep/test.yml"));
        assert!(glob_match("ci/**.yml", "ci/deep/test.yml"));
        assert!(glob_match("/ci/**/*.yml", "ci/a/b/test.yml"));
        assert!(!glob_match("ci/*.yml", "other/test.yml"));
    }

    #[test]
    fn local_includes_skip_remote_and_shared_templates() {
        let yaml: serde_yaml_ng::Value = serde_yaml_ng::from_str(
            "include:\n  - ci/a.yml\n  - local: /ci/b.yml\n  - remote: https://example.com/x.yml\n  - https://example.com/y.yml\n  - template: Auto-DevOps.gitlab-ci.yml\n  - project: example-org/shared\n    file: ci.yml\n",
        )
        .unwrap();
        assert_eq!(local_includes(&yaml), vec!["ci/a.yml", "ci/b.yml"]);
        let single: serde_yaml_ng::Value =
            serde_yaml_ng::from_str("include: 'ci/only.yml'\n").unwrap();
        assert_eq!(local_includes(&single), vec!["ci/only.yml"]);
    }
}
