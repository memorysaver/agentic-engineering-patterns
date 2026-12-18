//! 5.1: native CI provenance (#111). AEP asks GitHub (`gh api`) or GitLab
//! (`glab api`) whether one exact commit passed, records the identity of the
//! run and job, and asks again on `aep evidence verify` and at release.
//! These tests replace `gh` and `glab` with scripts that answer from files,
//! so nothing reaches the network.
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const REPO: &str = "example-org/example-app";
const GITLAB_PROJECT: &str = "example-org%2Fexample-app";

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().into()
}
fn write(root: &Path, path: &str, content: &str) -> PathBuf {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, content).unwrap();
    path
}

/// A project whose only check asks CI, plus the fake `gh` and `glab`.
struct Fixture {
    dir: tempfile::TempDir,
    fakes: tempfile::TempDir,
}
impl Fixture {
    fn root(&self) -> &Path {
        self.dir.path()
    }
    fn run(&self, args: &[&str]) -> (Value, i32) {
        let path = format!(
            "{}:{}",
            self.fakes.path().join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = Command::new(env!("CARGO_BIN_EXE_aep"))
            .env("PATH", path)
            .env("FAKE_DIR", self.fakes.path().join("answers"))
            .env("FAKE_LOG", self.fakes.path().join("calls.log"))
            .arg("--json")
            .arg("--root")
            .arg(self.root())
            .args(args)
            .output()
            .unwrap();
        let result: Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|_| panic!("invalid JSON: {:?}", out));
        (result, out.status.code().unwrap())
    }
    fn call(&self, args: &[&str], code: i32) -> Value {
        let (result, actual) = self.run(args);
        assert_eq!(actual, code, "{args:?}: {result}");
        result["data"].clone()
    }
    fn record(&self, kind: &str, value: Value) {
        let file = tempfile::NamedTempFile::new().unwrap();
        fs::write(file.path(), value.to_string()).unwrap();
        self.call(&[kind, "new", "--file", file.path().to_str().unwrap()], 0);
    }
    /// Make `tool api <endpoint>` answer with `body`.
    fn answer(&self, tool: &str, endpoint: &str, body: Value) {
        let key: String = endpoint
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        write(
            &self.fakes.path().join("answers").join(tool),
            &key,
            &body.to_string(),
        );
    }
    fn calls(&self) -> String {
        fs::read_to_string(self.fakes.path().join("calls.log")).unwrap_or_default()
    }
    fn set_policy(&self, edit: impl Fn(&mut aep_core::Config)) {
        let path = self.root().join(".aep/config.toml");
        let mut config: aep_core::Config =
            toml::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        edit(&mut config);
        fs::write(path, toml::to_string_pretty(&config).unwrap()).unwrap();
    }
    /// Verify S and return its one evidence record.
    fn verify(&self, code: i32) -> Value {
        let data = self.call(&["verify", "run", "--story", "S"], code);
        data["check_results"][0].clone()
    }
}

const FAKE: &str = r#"#!/bin/sh
tool=$(basename "$0")
echo "$tool $*" >> "$FAKE_LOG"
for last; do :; done
key=$(printf '%s' "$last" | tr -c 'A-Za-z0-9' '_')
file="$FAKE_DIR/$tool/$key"
if [ -f "$file" ]; then cat "$file"; else echo "HTTP 404: Not Found ($last)" >&2; exit 1; fi
"#;

fn ci_check(provenance: aep_core::Provenance) -> aep_core::Check {
    aep_core::Check {
        id: "ci".into(),
        environment: "ci".into(),
        rules: vec![],
        command: vec![],
        cwd: ".".into(),
        timeout_seconds: 5,
        paths: vec![],
        env: vec![],
        required: true,
        provenance: Some(provenance),
    }
}
fn github_policy() -> aep_core::Provenance {
    aep_core::Provenance {
        provider: "github".into(),
        host: None,
        repository: REPO.into(),
        workflow: Some(".github/workflows/ci.yml".into()),
        config: None,
        job: "test".into(),
        events: vec!["push".into()],
        protect: vec![],
        verifier: vec![],
    }
}
fn gitlab_policy() -> aep_core::Provenance {
    aep_core::Provenance {
        provider: "gitlab".into(),
        host: Some("gitlab.example.com".into()),
        repository: REPO.into(),
        workflow: None,
        config: None,
        job: "test".into(),
        events: vec!["push".into()],
        protect: vec![],
        verifier: vec![],
    }
}
const BDD: &str = "## ADDED Requirements\n### Requirement: Result\nThe system SHALL write a result.\n#### Scenario: success\n- **GIVEN** an input\n- **WHEN** work completes\n- **THEN** a result exists\n";

/// Accepted change C, layer L and story S, with `check` as the only check.
fn project(check: aep_core::Check) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let fakes = tempfile::tempdir().unwrap();
    for tool in ["gh", "glab"] {
        let path = write(fakes.path(), &format!("bin/{tool}"), FAKE);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    let f = Fixture { dir, fakes };
    let root = f.root();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.email", "fixture@example.invalid"]);
    git(root, &["config", "user.name", "Fixture"]);
    write(root, "README.md", "Fixture\n");
    write(root, ".github/workflows/ci.yml", "name: ci\n");
    write(
        root,
        ".gitlab-ci.yml",
        "include:\n  - local: ci/*.yml\n  - /ci/shared/build.yml\n  - remote: https://example.com/remote.yml\ntest:\n  script: [make test]\n",
    );
    write(root, "ci/lint.yml", "lint:\n  script: [make lint]\n");
    write(
        root,
        "ci/shared/build.yml",
        "include:\n  - local: ci/nested/deep.yml\n",
    );
    write(root, "ci/nested/deep.yml", "deep:\n  script: [true]\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    f.call(&["init"], 0);
    f.set_policy(|c| c.checks.push(check.clone()));
    let delta = "project-ledger/changes/C/specs/result/spec.md";
    write(root, delta, BDD);
    f.record(
        "change",
        json!({"kind":"change","id":"C","title":"Result contract","description":"Create a result file.","data":{"specs":[{"capability":"result","path":delta,"baseline":null}]}}),
    );
    f.call(&["change", "accept", "C", "--by", "designer"], 0);
    f.record("layer", json!({"kind":"layer","id":"L","title":"Layer"}));
    f.record(
        "story",
        json!({"kind":"story","id":"S","title":"Implement result","change":"C","layer":"L","paths":["src",".github",".gitlab-ci.yml","ci"]}),
    );
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "accepted design"]);
    f
}
/// Start S and commit `files` as the candidate; returns its head.
fn candidate(f: &Fixture, files: &[(&str, &str)]) -> String {
    let data = f.call(
        &[
            "dispatch", "start", "--story", "S", "--base", "HEAD", "--owner", "builder",
        ],
        0,
    );
    let id = data["attempt"]["record"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let created = f.call(&["worktree", "create", "--attempt", &id], 0);
    let path = PathBuf::from(created["worktree"].as_str().unwrap());
    for (file, content) in files {
        write(&path, file, content);
    }
    git(&path, &["add", "."]);
    git(&path, &["commit", "-qm", "implement result"]);
    git(&path, &["rev-parse", "HEAD"])
}
const RESULT: (&str, &str) = ("src/result.txt", "result\n");

fn github_runs(f: &Fixture, head: &str, runs: Value) {
    f.answer(
        "gh",
        &format!("repos/{REPO}/actions/workflows/ci.yml/runs?head_sha={head}&per_page=100"),
        json!({ "workflow_runs": runs }),
    );
}
fn github_run(id: u64, attempt: u64, head: &str) -> Value {
    json!({"id":id,"run_attempt":attempt,"head_sha":head,"event":"push","path":".github/workflows/ci.yml","status":"completed","html_url":format!("https://github.com/{REPO}/actions/runs/{id}")})
}
fn github_jobs(f: &Fixture, run: u64, attempt: u64, jobs: Value) {
    f.answer(
        "gh",
        &format!("repos/{REPO}/actions/runs/{run}/attempts/{attempt}/jobs?per_page=100"),
        json!({ "jobs": jobs }),
    );
}
fn github_job(id: u64, status: &str, conclusion: Value) -> Value {
    json!({"id":id,"name":"test","status":status,"conclusion":conclusion,"completed_at":"2026-12-18T00:00:00Z","html_url":format!("https://github.com/{REPO}/actions/runs/1/job/{id}")})
}
fn gitlab_setup(f: &Fixture, config_path: &str) {
    f.answer(
        "glab",
        &format!("projects/{GITLAB_PROJECT}"),
        json!({"id":1,"path_with_namespace":REPO,"ci_config_path":config_path}),
    );
}
fn gitlab_pipelines(f: &Fixture, head: &str, pipelines: Value) {
    f.answer(
        "glab",
        &format!(
            "projects/{GITLAB_PROJECT}/pipelines?sha={head}&per_page=100&order_by=id&sort=desc"
        ),
        pipelines,
    );
}
fn gitlab_jobs(f: &Fixture, pipeline: u64, jobs: Value) {
    f.answer(
        "glab",
        &format!(
            "projects/{GITLAB_PROJECT}/pipelines/{pipeline}/jobs?include_retried=true&per_page=100"
        ),
        jobs,
    );
}

#[test]
fn github_success_records_the_run_and_still_verifies_later() {
    let f = project(ci_check(github_policy()));
    let head = candidate(&f, &[RESULT]);
    github_runs(&f, &head, json!([github_run(10, 1, &head)]));
    github_jobs(
        &f,
        10,
        1,
        json!([github_job(100, "completed", json!("success"))]),
    );

    let evidence = f.verify(0);
    assert_eq!(evidence["status"], "pass", "{evidence}");
    let p = &evidence["data"]["provenance"];
    assert_eq!(p["provider"], "github");
    assert_eq!(p["host"], "github.com");
    assert_eq!(p["repository"], REPO);
    assert_eq!(p["run_id"], 10);
    assert_eq!(p["run_attempt"], 1);
    assert_eq!(p["job_id"], 100);
    assert_eq!(p["head_sha"], head.as_str());
    assert_eq!(p["assurance"], "provider-api");
    assert_eq!(p["policy"]["workflow"], ".github/workflows/ci.yml");
    assert!(p["workflow_blob"].as_str().is_some(), "{p}");
    assert!(p["attestation_digest"].as_str().is_some(), "{p}");
    assert!(evidence["data"].get("command").is_none(), "{evidence}");
    assert!(
        f.calls().contains(&format!(
            "gh api repos/{REPO}/actions/workflows/ci.yml/runs?head_sha={head}&per_page=100"
        )),
        "{}",
        f.calls()
    );

    let id = evidence["id"].as_str().unwrap();
    let again = f.call(&["evidence", "verify", id], 0);
    assert_eq!(again["status"], "verified", "{again}");

    // A later run on the same commit failed: the earlier green no longer stands.
    github_runs(
        &f,
        &head,
        json!([github_run(10, 1, &head), github_run(11, 1, &head)]),
    );
    github_jobs(
        &f,
        11,
        1,
        json!([github_job(110, "completed", json!("failure"))]),
    );
    let changed = f.call(&["evidence", "verify", id], 1);
    assert_eq!(changed["status"], "changed", "{changed}");
    assert!(
        changed["differences"].to_string().contains("run_id"),
        "{changed}"
    );
    let evidence = f.verify(1);
    assert_eq!(evidence["status"], "fail", "{evidence}");
}

#[test]
fn github_counts_only_the_latest_attempt_and_the_exact_commit() {
    let f = project(ci_check(github_policy()));
    let head = candidate(&f, &[RESULT]);
    // Attempt 1 passed, the rerun failed.
    github_runs(&f, &head, json!([github_run(10, 2, &head)]));
    github_jobs(
        &f,
        10,
        1,
        json!([github_job(100, "completed", json!("success"))]),
    );
    github_jobs(
        &f,
        10,
        2,
        json!([github_job(101, "completed", json!("failure"))]),
    );
    let evidence = f.verify(1);
    assert_eq!(evidence["status"], "fail", "{evidence}");
    assert_eq!(evidence["data"]["provenance"]["run_attempt"], 2);

    // A run for another commit with the same tree does not count.
    let mut other = github_run(12, 1, &head);
    other["head_sha"] = json!("0000000000000000000000000000000000000000");
    github_runs(&f, &head, json!([other]));
    let evidence = f.verify(1);
    assert_eq!(evidence["status"], "blocked", "{evidence}");
    assert!(
        evidence["data"]["provenance_error"]
            .as_str()
            .unwrap()
            .contains("No run"),
        "{evidence}"
    );

    // A run started by another event does not count either.
    let mut pr = github_run(13, 1, &head);
    pr["event"] = json!("pull_request");
    github_runs(&f, &head, json!([pr]));
    assert_eq!(f.verify(1)["status"], "blocked");

    // A job still running blocks rather than fails.
    github_runs(&f, &head, json!([github_run(14, 1, &head)]));
    github_jobs(
        &f,
        14,
        1,
        json!([github_job(140, "in_progress", Value::Null)]),
    );
    assert_eq!(f.verify(1)["status"], "blocked");

    // A service error blocks.
    github_runs(&f, &head, json!([github_run(15, 1, &head)]));
    let evidence = f.verify(1);
    assert_eq!(evidence["status"], "blocked", "{evidence}");
    assert!(
        evidence["data"]["provenance_error"]
            .as_str()
            .unwrap()
            .contains("HTTP 404"),
        "{evidence}"
    );
}

#[test]
fn a_candidate_cannot_change_the_workflow_that_judges_it() {
    let f = project(ci_check(github_policy()));
    let head = candidate(
        &f,
        &[RESULT, (".github/workflows/ci.yml", "name: ci\non: push\n")],
    );
    github_runs(&f, &head, json!([github_run(10, 1, &head)]));
    github_jobs(
        &f,
        10,
        1,
        json!([github_job(100, "completed", json!("success"))]),
    );
    let evidence = f.verify(1);
    assert_eq!(evidence["status"], "fail", "{evidence}");
    assert!(
        evidence["data"]["provenance_error"]
            .as_str()
            .unwrap()
            .contains(".github/workflows/ci.yml"),
        "{evidence}"
    );
    assert!(f.calls().is_empty(), "CI was asked: {}", f.calls());
}

#[test]
fn copied_or_edited_evidence_fails_verification() {
    let f = project(ci_check(github_policy()));
    let head = candidate(&f, &[RESULT]);
    github_runs(&f, &head, json!([github_run(10, 1, &head)]));
    github_jobs(
        &f,
        10,
        1,
        json!([github_job(100, "completed", json!("success"))]),
    );
    let evidence = f.verify(0);
    let id = evidence["id"].as_str().unwrap();
    let file = f.root().join(format!("project-ledger/evidence/{id}.yaml"));
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("job_id: 100"), "{text}");
    fs::write(&file, text.replace("job_id: 100", "job_id: 999")).unwrap();
    let changed = f.call(&["evidence", "verify", id], 1);
    assert_eq!(changed["status"], "changed", "{changed}");
    assert!(
        changed["differences"].to_string().contains("job_id"),
        "{changed}"
    );
}

#[test]
fn changing_the_policy_invalidates_earlier_evidence() {
    let f = project(ci_check(github_policy()));
    let head = candidate(&f, &[RESULT]);
    github_runs(&f, &head, json!([github_run(10, 1, &head)]));
    github_jobs(
        &f,
        10,
        1,
        json!([github_job(100, "completed", json!("success"))]),
    );
    let before = f.call(&["verify", "plan", "--story", "S"], 0)["fingerprint"].clone();
    f.verify(0);
    f.set_policy(|c| {
        c.checks[0].provenance.as_mut().unwrap().job = "build".into();
    });
    let after = f.call(&["verify", "plan", "--story", "S"], 0)["fingerprint"].clone();
    assert_ne!(before, after);
}

#[test]
fn environments_can_require_provenance() {
    let mut plain = ci_check(github_policy());
    plain.provenance = None;
    plain.command = vec!["sh".into(), "-c".into(), "true".into()];
    let f = project(plain);
    f.set_policy(|c| c.policy.require_provenance_for = vec!["ci".into()]);
    git(f.root(), &["commit", "-qam", "require provenance for ci"]);
    let check = f.call(&["check"], 0);
    assert!(
        check["diagnostics"]
            .to_string()
            .contains("provenance_unavailable"),
        "{check}"
    );
    candidate(&f, &[RESULT]);
    assert_eq!(f.verify(0)["status"], "pass");
    f.record(
        "gate",
        json!({"kind":"gate","id":"G","title":"CI gate","refs":["S"],"data":{"environment":"ci"}}),
    );
    let gate = f.call(&["gate", "evaluate", "G"], 3);
    assert!(
        gate.to_string()
            .contains("Check ci passed without CI provenance"),
        "{gate}"
    );
}

#[test]
fn a_project_verifier_answers_in_fixed_fields_at_lower_assurance() {
    let mut policy = github_policy();
    policy.provider = "command".into();
    policy.repository = String::new();
    policy.workflow = None;
    policy.job = String::new();
    policy.events = vec![];
    policy.verifier = vec!["sh".into(), "ci/verify.sh".into()];
    let f = project(ci_check(policy));
    let verifier = |body: &str| {
        write(f.root(), "ci/verify.sh", body);
        git(f.root(), &["add", "ci/verify.sh"]);
        git(f.root(), &["commit", "-qm", "verifier"]);
    };
    verifier(
        r#"printf '{"provider":"example-ci","repository":"example-org/example-app","run_id":"7","head_sha":"%s","conclusion":"success"}' "$AEP_HEAD""#,
    );
    let head = candidate(&f, &[RESULT]);
    let evidence = f.verify(0);
    assert_eq!(evidence["status"], "pass", "{evidence}");
    assert_eq!(
        evidence["data"]["provenance"]["assurance"],
        "project-verifier"
    );
    assert_eq!(evidence["data"]["provenance"]["head_sha"], head.as_str());

    // The verifier runs from the integration checkout and must name this head.
    verifier(
        r#"printf '{"provider":"example-ci","repository":"example-org/example-app","run_id":"7","head_sha":"other","conclusion":"success"}'"#,
    );
    assert_eq!(f.verify(1)["status"], "fail");
    verifier(
        r#"printf '{"provider":"example-ci","repository":"example-org/example-app","run_id":"7","head_sha":"%s","conclusion":"success","trusted":true}' "$AEP_HEAD""#,
    );
    let evidence = f.verify(1);
    assert_eq!(evidence["status"], "blocked", "{evidence}");
    assert!(
        evidence["data"]["provenance_error"]
            .as_str()
            .unwrap()
            .contains("trusted"),
        "{evidence}"
    );
}

#[test]
fn gitlab_takes_the_latest_retry_on_a_self_managed_host() {
    let f = project(ci_check(gitlab_policy()));
    let head = candidate(&f, &[RESULT]);
    gitlab_setup(&f, "");
    gitlab_pipelines(
        &f,
        &head,
        json!([
            {"id":7,"sha":head,"source":"push","web_url":"https://gitlab.example.com/example-org/example-app/-/pipelines/7"},
            {"id":6,"sha":head,"source":"merge_request_event"}
        ]),
    );
    gitlab_jobs(
        &f,
        7,
        json!([
            {"id":70,"name":"test","status":"failed"},
            {"id":71,"name":"test","status":"success","finished_at":"2026-12-18T00:00:00Z"},
            {"id":72,"name":"lint","status":"failed"}
        ]),
    );
    let evidence = f.verify(0);
    assert_eq!(evidence["status"], "pass", "{evidence}");
    let p = &evidence["data"]["provenance"];
    assert_eq!(p["provider"], "gitlab");
    assert_eq!(p["host"], "gitlab.example.com");
    assert_eq!(p["run_id"], 7);
    assert_eq!(p["job_id"], 71);
    assert_eq!(p["workflow"], ".gitlab-ci.yml");
    assert_eq!(p["event"], "push");
    assert!(
        f.calls().contains(&format!(
            "glab api --hostname gitlab.example.com projects/{GITLAB_PROJECT}"
        )),
        "{}",
        f.calls()
    );
    let id = evidence["id"].as_str().unwrap();
    assert_eq!(f.call(&["evidence", "verify", id], 0)["status"], "verified");

    // A later retry failed; allow_failure does not make it a pass.
    gitlab_jobs(
        &f,
        7,
        json!([
            {"id":71,"name":"test","status":"success"},
            {"id":73,"name":"test","status":"failed","allow_failure":true}
        ]),
    );
    assert_eq!(f.verify(1)["status"], "fail");
    assert_eq!(f.call(&["evidence", "verify", id], 1)["status"], "changed");

    // Pending pipelines block; a project built from another file blocks.
    gitlab_jobs(&f, 7, json!([{"id":74,"name":"test","status":"pending"}]));
    assert_eq!(f.verify(1)["status"], "blocked");
    gitlab_setup(&f, "ci/other.yml");
    let evidence = f.verify(1);
    assert!(
        evidence["data"]["provenance_error"]
            .as_str()
            .unwrap()
            .contains("ci/other.yml"),
        "{evidence}"
    );
}

#[test]
fn gitlab_protects_the_configuration_and_its_local_includes() {
    for (file, protected) in [
        (".gitlab-ci.yml", true),
        ("ci/lint.yml", true),
        // A new file matching an include glob would be pulled into the pipeline.
        ("ci/added.yml", true),
        ("ci/shared/build.yml", true),
        // Included from an included file.
        ("ci/nested/deep.yml", true),
        ("ci/notes.txt", false),
    ] {
        let f = project(ci_check(gitlab_policy()));
        let head = candidate(&f, &[RESULT, (file, "changed: true\n")]);
        gitlab_setup(&f, "");
        gitlab_pipelines(&f, &head, json!([{"id":7,"sha":head,"source":"push"}]));
        gitlab_jobs(&f, 7, json!([{"id":71,"name":"test","status":"success"}]));
        let evidence = f.verify(if protected { 1 } else { 0 });
        if protected {
            assert_eq!(evidence["status"], "fail", "{file}: {evidence}");
            assert!(
                evidence["data"]["provenance_error"]
                    .as_str()
                    .unwrap()
                    .contains(file),
                "{file}: {evidence}"
            );
        } else {
            assert_eq!(evidence["status"], "pass", "{file}: {evidence}");
        }
    }
}

#[test]
fn release_promotion_asks_ci_again() {
    let f = project(ci_check(github_policy()));
    let head = candidate(&f, &[RESULT]);
    github_runs(&f, &head, json!([github_run(10, 1, &head)]));
    github_jobs(
        &f,
        10,
        1,
        json!([github_job(100, "completed", json!("success"))]),
    );
    f.verify(0);
    let request = f.call(&["review", "request", "--story", "S"], 0);
    let file = tempfile::NamedTempFile::new().unwrap();
    fs::write(file.path(), request["request"]["response"].to_string()).unwrap();
    f.call(
        &["review", "record", "--file", file.path().to_str().unwrap()],
        0,
    );
    f.call(&["deliver", "merge", "--story", "S", "--local"], 0);
    f.record(
        "gate",
        json!({"kind":"gate","id":"G","title":"CI gate","refs":["S"],"data":{"environment":"ci"}}),
    );
    f.record(
        "release",
        json!({"kind":"release","id":"R","title":"Release","refs":["S"],"required_gates":["G"]}),
    );
    f.call(&["gate", "evaluate", "G"], 0);
    let promote = [
        "release",
        "promote",
        "R",
        "--environment",
        "ci",
        "--by",
        "maintainer",
    ];

    // CI has since reported a failing rerun of the same commit.
    github_runs(&f, &head, json!([github_run(10, 2, &head)]));
    github_jobs(
        &f,
        10,
        2,
        json!([github_job(101, "completed", json!("failure"))]),
    );
    let (result, code) = f.run(&promote);
    assert_eq!(code, 3, "{result}");
    assert!(
        result.to_string().contains("CI no longer confirms"),
        "{result}"
    );

    github_runs(&f, &head, json!([github_run(10, 1, &head)]));
    f.call(&promote, 0);
    assert_eq!(
        f.call(&["story", "show", "S"], 0)["record"]["status"],
        "released"
    );
}

#[test]
fn provenance_policy_is_validated() {
    let f = project(ci_check(github_policy()));
    f.set_policy(|c| {
        let p = c.checks[0].provenance.as_mut().unwrap();
        p.workflow = Some("ci.yml".into());
        p.host = Some("https://github.example.com".into());
    });
    let (result, _) = f.run(&["check"]);
    let text = result.to_string();
    assert!(
        text.contains("workflow must be a file under .github/workflows/"),
        "{text}"
    );
    assert!(text.contains("host must be a bare host name"), "{text}");
}
