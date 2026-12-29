//! 5.0.3 record lifecycle: derived roadmap progress, cancelling work that was
//! never delivered, attempts that end after integration, and per-kind help.
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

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
fn run(root: &Path, args: &[&str]) -> (Value, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_aep"))
        .arg("--json")
        .arg("--root")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    let result: Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("invalid JSON: {:?}", out));
    (result, out.status.code().unwrap())
}
fn call(root: &Path, args: &[&str], code: i32) -> Value {
    let (result, actual) = run(root, args);
    assert_eq!(actual, code, "{args:?}: {result}");
    result["data"].clone()
}
/// The error message of a refused call.
fn refused(root: &Path, args: &[&str], code: i32) -> String {
    let (result, actual) = run(root, args);
    assert_eq!(actual, code, "{args:?}: {result}");
    result["diagnostics"][0]["message"]
        .as_str()
        .unwrap()
        .to_string()
}
fn human(root: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_aep"))
        .arg("--root")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}
fn write(root: &Path, path: &str, content: &str) -> PathBuf {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, content).unwrap();
    path
}
fn record(root: &Path, kind: &str, value: Value) {
    let file = tempfile::NamedTempFile::new().unwrap();
    fs::write(file.path(), value.to_string()).unwrap();
    call(
        root,
        &[kind, "new", "--file", file.path().to_str().unwrap()],
        0,
    );
}
fn setup() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.email", "fixture@example.invalid"]);
    git(root, &["config", "user.name", "Fixture"]);
    write(root, "README.md", "Fixture\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    call(root, &["init"], 0);
    let config = root.join(".aep/config.toml");
    let mut settings: aep_core::Config =
        toml::from_str(&fs::read_to_string(&config).unwrap()).unwrap();
    settings.checks.push(aep_core::Check {
        id: "test".into(),
        environment: "local".into(),
        rules: vec![],
        command: vec!["sh".into(), "-c".into(), "test -f src/result.txt".into()],
        cwd: ".".into(),
        timeout_seconds: 5,
        paths: vec![],
        env: vec![],
        required: true,
        provenance: None,
    });
    fs::write(config, toml::to_string_pretty(&settings).unwrap()).unwrap();
    d
}
const BDD: &str = "## ADDED Requirements\n### Requirement: Result\nThe system SHALL write a result.\n#### Scenario: success\n- **GIVEN** an input\n- **WHEN** work completes\n- **THEN** a result exists\n";
/// Accepted change C, layer L, story S in L, and a started attempt with a commit.
fn prepared(root: &Path) -> String {
    prepared_with(root, |_| {})
}
/// `prepared`, running `extra` before the design is committed.
fn prepared_with(root: &Path, extra: impl Fn(&Path)) -> String {
    let delta = "project-ledger/changes/C/specs/result/spec.md";
    write(root, delta, BDD);
    record(
        root,
        "change",
        json!({"kind":"change","id":"C","title":"Result contract","description":"Create a result file.","data":{"specs":[{"capability":"result","path":delta,"baseline":null}]}}),
    );
    call(root, &["change", "accept", "C", "--by", "designer"], 0);
    record(
        root,
        "layer",
        json!({"kind":"layer","id":"L","title":"Layer"}),
    );
    record(
        root,
        "story",
        json!({"kind":"story","id":"S","title":"Implement result","change":"C","layer":"L","paths":["src"]}),
    );
    extra(root);
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "accepted design"]);
    let data = call(
        root,
        &[
            "dispatch", "start", "--story", "S", "--base", "HEAD", "--owner", "builder",
        ],
        0,
    );
    let id: String = data["attempt"]["record"]["id"].as_str().unwrap().into();
    // The worktree is created when work starts (#116).
    let created = call(
        root,
        &[
            "worktree",
            "create",
            "--attempt",
            data["attempt"]["record"]["id"].as_str().unwrap(),
        ],
        0,
    );
    let path = PathBuf::from(created["worktree"].as_str().unwrap());
    write(&path, "src/result.txt", "result\n");
    git(&path, &["add", "."]);
    git(&path, &["commit", "-qm", "implement result"]);
    id
}
fn integrate(root: &Path) {
    call(root, &["verify", "run", "--story", "S"], 0);
    let request = call(root, &["review", "request", "--story", "S"], 0);
    let file = tempfile::NamedTempFile::new().unwrap();
    fs::write(file.path(), request["request"]["response"].to_string()).unwrap();
    call(
        root,
        &["review", "record", "--file", file.path().to_str().unwrap()],
        0,
    );
    call(root, &["deliver", "merge", "--story", "S", "--local"], 0);
}
fn state(root: &Path, roadmap: &str) -> String {
    let status = call(root, &["status"], 0);
    status["roadmap"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == roadmap)
        .unwrap_or_else(|| panic!("{roadmap} missing from status: {status}"))["progress"]["state"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn early_directions_pass_the_project_check_and_read_as_not_broken_into_work() {
    let d = setup();
    let root = d.path();
    record(
        root,
        "roadmap",
        json!({"kind":"roadmap","id":"RM-early","title":"An early direction","description":"Not planned in detail yet."}),
    );
    record(
        root,
        "layer",
        json!({"kind":"layer","id":"L-empty","title":"Empty"}),
    );
    record(
        root,
        "roadmap",
        json!({"kind":"roadmap","id":"RM-sketched","title":"A sketched direction","description":"One part named.","refs":["L-empty"]}),
    );
    // An early direction is normal: the project-wide check stays green.
    assert_eq!(call(root, &["check"], 0)["pass"], true);
    assert_eq!(call(root, &["roadmap", "check"], 0)["pass"], true);
    assert_eq!(state(root, "RM-early"), "not_broken_into_work");
    assert_eq!(state(root, "RM-sketched"), "not_broken_into_work");
    let view = human(root, &["status"]);
    assert!(view.contains("Roadmap:"), "{view}");
    assert!(view.contains("not broken into work yet"), "{view}");
    assert!(!view.contains("Issues:"), "{view}");
    // The roadmap's own check names the parts without work and fails.
    let message = refused(root, &["roadmap", "check", "RM-sketched"], 1);
    assert!(message.contains("L-empty"), "{message}");
    let (result, _) = run(root, &["roadmap", "check", "RM-early"]);
    assert_eq!(result["diagnostics"][0]["code"], "no_work_linked");
    assert_eq!(result["diagnostics"][0]["record"], "RM-early");
    // Other kinds keep a project-wide check without an ID.
    assert!(refused(root, &["story", "check", "RM-early"], 2).contains("takes no ID"));
}

#[test]
fn roadmap_progress_is_derived_from_linked_stories_and_never_stored() {
    let d = setup();
    let root = d.path();
    let attempt = prepared_with(root, |root| {
        record(
            root,
            "layer",
            json!({"kind":"layer","id":"L-next","title":"Next"}),
        );
        record(
            root,
            "roadmap",
            json!({"kind":"roadmap","id":"RM-1","title":"Results","description":"Users get a result.","refs":["L"]}),
        );
        record(
            root,
            "roadmap",
            json!({"kind":"roadmap","id":"RM-2","title":"Results and more","description":"More.","refs":["L","L-next"]}),
        );
        call(root, &["roadmap", "accept", "RM-1", "--by", "owner"], 0);
    });
    assert_eq!(state(root, "RM-1"), "in_progress");
    let context = call(root, &["context", "RM-1"], 0);
    assert_eq!(context["progress"]["in_progress"], 1);
    assert!(context["progress"]["parts"][0]["stories"] == json!(["S"]));
    assert!(human(root, &["context", "L"]).contains("Progress: in progress"));

    integrate(root);
    assert_eq!(state(root, "RM-1"), "delivered");
    let checked = call(root, &["roadmap", "check", "RM-1"], 0);
    assert_eq!(checked["pass"], true);
    assert_eq!(checked["stories"][0]["id"], "S");
    // A referenced part with no work keeps the direction from reading delivered.
    assert_eq!(state(root, "RM-2"), "in_progress");
    call(root, &["roadmap", "check", "RM-2"], 1);
    // Progress is read, not stored: the roadmap record keeps its own status.
    let stored = fs::read_to_string(root.join("project-roadmap/plans/RM-1.md")).unwrap();
    assert!(stored.contains("status: accepted"), "{stored}");
    assert!(!stored.contains("delivered"), "{stored}");
    assert!(!attempt.is_empty());
}

#[test]
fn cancel_withdraws_undelivered_work_without_stranding_what_depends_on_it() {
    let d = setup();
    let root = d.path();
    // A replaced accepted change whose spec baseline no longer matches fails
    // the project check until it is cancelled (#44).
    let delta = "project-ledger/changes/C-old/specs/result/spec.md";
    write(root, delta, BDD);
    record(
        root,
        "change",
        json!({"kind":"change","id":"C-old","title":"Old contract","description":"Replaced.","data":{"specs":[{"capability":"result","path":delta,"baseline":null}]}}),
    );
    call(root, &["change", "accept", "C-old", "--by", "designer"], 0);
    record(
        root,
        "layer",
        json!({"kind":"layer","id":"L-old","title":"Old plan"}),
    );
    record(
        root,
        "story",
        json!({"kind":"story","id":"S-1","title":"First","change":"C-old","layer":"L-old","paths":["a"]}),
    );
    record(
        root,
        "story",
        json!({"kind":"story","id":"S-2","title":"Second","change":"C-old","layer":"L-old","paths":["b"],"depends_on":["S-1"]}),
    );
    record(
        root,
        "decision",
        json!({"kind":"decision","id":"D-replan","title":"Replan"}),
    );

    // Containers and contracts go last; dependents must be repointed first.
    assert!(refused(root, &["change", "cancel", "C-old", "--by", "owner"], 3).contains("S-1, S-2"));
    assert!(refused(root, &["layer", "cancel", "L-old", "--by", "owner"], 3).contains("S-1, S-2"));
    let message = refused(root, &["story", "cancel", "S-1", "--by", "owner"], 3);
    assert!(message.starts_with("S-2 depend on S-1"), "{message}");
    assert!(
        refused(
            root,
            &[
                "story",
                "cancel",
                "S-2",
                "--by",
                "owner",
                "--replaced-by",
                "S-2"
            ],
            2
        )
        .contains("itself")
    );

    call(
        root,
        &[
            "--note",
            "Replanned",
            "story",
            "cancel",
            "S-2",
            "--by",
            "owner",
            "--replaced-by",
            "D-replan",
        ],
        0,
    );
    call(root, &["story", "cancel", "S-1", "--by", "owner"], 0);
    let s2 = call(root, &["story", "show", "S-2"], 0)["record"].clone();
    assert_eq!(s2["status"], "cancelled");
    assert_eq!(s2["data"]["cancelled_by"], "owner");
    assert_eq!(s2["data"]["replaced_by"], "D-replan");
    assert_eq!(
        s2["refs"],
        json!([]),
        "the replacement never becomes a member"
    );
    let context = call(root, &["context", "S-2"], 0);
    assert!(
        context["records"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["record"]["id"] == "D-replan")
    );
    assert!(!human(root, &["status"]).contains("S-2  [pending]"));

    // Before cancelling, the stale baseline fails the project check.
    write(root, "project-roadmap/specs/result/spec.md", BDD);
    assert_eq!(call(root, &["check"], 1)["pass"], false);
    call(root, &["change", "cancel", "C-old", "--by", "owner"], 0);
    call(root, &["layer", "cancel", "L-old", "--by", "owner"], 0);
    assert_eq!(call(root, &["check"], 0)["pass"], true);
    assert!(
        refused(root, &["change", "cancel", "C-old", "--by", "owner"], 3).contains("is cancelled")
    );

    // Reopen is the undo for a story, but a cancelled change or layer is final.
    let message = refused(root, &["story", "reopen", "S-1"], 3);
    assert!(
        message.contains("cancelled C-old") || message.contains("cancelled L-old"),
        "{message}"
    );
    assert!(message.contains("create a new story"), "{message}");

    // Cancelled is the only new value, and every stored record still parses
    // with the shared record schema (unknown fields are refused there).
    for dir in ["project-ledger/stories", "project-ledger/layers"] {
        for entry in fs::read_dir(root.join(dir)).unwrap() {
            let text = fs::read_to_string(entry.unwrap().path()).unwrap();
            let r: aep_core::Record = serde_yaml_ng::from_str(&text).unwrap();
            assert_eq!(r.status, "cancelled");
        }
    }
}

#[test]
fn a_cancelled_sibling_does_not_hold_back_publication_and_reopen_clears_cancellation() {
    let d = setup();
    let root = d.path();
    prepared(root);
    integrate(root);
    record(
        root,
        "story",
        json!({"kind":"story","id":"S-extra","title":"Dropped follow-up","change":"C","paths":["extra"]}),
    );
    call(root, &["--dry-run", "spec", "publish", "--change", "C"], 3);
    call(root, &["story", "cancel", "S-extra", "--by", "owner"], 0);
    call(root, &["spec", "publish", "--change", "C"], 0);
    call(root, &["change", "close", "C"], 0);
    assert_eq!(call(root, &["check"], 0)["pass"], true);

    let reopened = call(root, &["story", "reopen", "S-extra"], 0);
    assert!(reopened["records"] == json!(["S-extra"]));
    let story = call(root, &["story", "show", "S-extra"], 0)["record"].clone();
    assert_eq!(story["status"], "pending");
    assert!(story["data"].get("cancelled_by").is_none());
    // Integrated and in-flight stories cannot be cancelled.
    assert!(refused(root, &["story", "cancel", "S", "--by", "owner"], 3).contains("is integrated"));
}

#[test]
fn ending_a_stale_attempt_keeps_integrated_work_and_frees_its_slot() {
    let d = setup();
    let root = d.path();
    let attempt = prepared(root);
    // A started story cannot be cancelled while its attempt is active.
    assert!(refused(root, &["story", "cancel", "S", "--by", "owner"], 3).contains(&attempt));
    integrate(root);
    // Simulate the #45 case: the attempt was left in review after integration.
    let path = root.join(format!("project-ledger/attempts/{attempt}.yaml"));
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("status: done"), "{text}");
    fs::write(&path, text.replace("status: done", "status: review")).unwrap();

    let config = root.join(".aep/config.toml");
    let mut settings: aep_core::Config =
        toml::from_str(&fs::read_to_string(&config).unwrap()).unwrap();
    settings.policy.max_parallel = 1;
    fs::write(&config, toml::to_string_pretty(&settings).unwrap()).unwrap();
    for id in ["S-2", "S-3"] {
        record(
            root,
            "story",
            json!({"kind":"story","id":id,"title":id,"change":"C","paths":[id]}),
        );
    }
    let ready = |id: &str| {
        call(root, &["status"], 0)["stories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == id)
            .unwrap()["readiness"]
            .clone()
    };
    // The stale attempt does not hold the only slot.
    assert_eq!(ready("S-2")["ready"], true, "{}", ready("S-2"));

    // Cancelling the stale attempt keeps the story integrated.
    call(root, &["attempt", "recover", &attempt, "--cancel"], 0);
    assert_eq!(
        call(root, &["story", "show", "S"], 0)["record"]["status"],
        "integrated"
    );

    // A full project names the attempts holding the slots.
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "more work"]);
    let started = call(
        root,
        &[
            "dispatch", "start", "--story", "S-2", "--base", "HEAD", "--owner", "builder",
        ],
        0,
    );
    let holder = started["attempt"]["record"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let reasons = ready("S-3")["reasons"].to_string();
    assert!(
        reasons.contains(&format!(
            "Project attempt capacity reached (1 of 1: {holder})"
        )),
        "{reasons}"
    );
}

#[test]
fn each_kind_lists_only_the_operations_it_supports() {
    let d = setup();
    let root = d.path();
    let roadmap = human(root, &["roadmap", "--help"]);
    for missing in [
        "close",
        "promote",
        "adopt",
        "retire",
        "evaluate",
        "reopen",
        "reconcile",
        "cancel",
    ] {
        assert!(
            !roadmap
                .lines()
                .any(|l| l.trim_start().starts_with(&format!("{missing} "))),
            "roadmap help lists {missing}:\n{roadmap}"
        );
    }
    assert!(roadmap.contains("agreed direction"));
    let lesson = human(root, &["lesson", "--help"]);
    assert!(
        !lesson
            .lines()
            .any(|l| l.trim_start().starts_with("accept ")),
        "{lesson}"
    );
    let story = human(root, &["story", "--help"]);
    assert!(
        story.lines().any(|l| l.trim_start().starts_with("cancel ")),
        "{story}"
    );
    assert!(human(root, &["decision", "supersede", "--help"]).contains("successor decision"));
    assert!(human(root, &["decision", "accept", "--help"]).contains("Person accepting"));
    assert!(human(root, &["--help"]).contains("runbook"));

    record(
        root,
        "roadmap",
        json!({"kind":"roadmap","id":"RM-1","title":"Direction"}),
    );
    let message = refused(root, &["roadmap", "close", "RM-1"], 2);
    assert!(
        message.contains("aep roadmap does not support close; it supports: new"),
        "{message}"
    );
    let message = refused(root, &["verify", "plan", "--story", "RM-1"], 2);
    assert!(
        message.starts_with("RM-1 is a roadmap, not a story"),
        "{message}"
    );
    assert!(message.contains("aep roadmap check RM-1"), "{message}");
    assert!(
        refused(root, &["decision", "show", "RM-1"], 2).contains("is a roadmap, not a decision")
    );
}

#[test]
fn cancel_sees_containers_that_reach_a_story_through_refs() {
    let d = setup();
    let root = d.path();
    record(
        root,
        "story",
        json!({"kind":"story","id":"S1","title":"In a release","paths":["a"]}),
    );
    record(
        root,
        "layer",
        json!({"kind":"layer","id":"L","title":"Layer"}),
    );
    record(
        root,
        "story",
        json!({"kind":"story","id":"S3","title":"In a layer","paths":["c"],"layer":"L"}),
    );
    record(
        root,
        "wave",
        json!({"kind":"wave","id":"W","title":"Wave","refs":["L"]}),
    );
    record(
        root,
        "release",
        json!({"kind":"release","id":"R","title":"Release","refs":["S1"]}),
    );
    record(
        root,
        "story",
        json!({"kind":"story","id":"S2","title":"After the release","paths":["b"],"depends_on":["R"]}),
    );
    record(
        root,
        "story",
        json!({"kind":"story","id":"S4","title":"After the wave","paths":["d"],"depends_on":["W"]}),
    );
    let message = refused(root, &["story", "cancel", "S1", "--by", "owner"], 3);
    assert!(
        message.starts_with("S2 depend on S1 (directly or through R)"),
        "{message}"
    );
    let message = refused(root, &["story", "cancel", "S3", "--by", "owner"], 3);
    assert!(message.contains("S4") && message.contains("W"), "{message}");
}

#[test]
fn promotion_and_gates_skip_cancelled_stories() {
    let d = setup();
    let root = d.path();
    let mut config: aep_core::Config =
        toml::from_str(&fs::read_to_string(root.join(".aep/config.toml")).unwrap()).unwrap();
    let mut stage = config.checks[0].clone();
    stage.id = "stage".into();
    stage.environment = "staging-fixture".into();
    stage.required = false;
    config.checks.push(stage);
    fs::write(
        root.join(".aep/config.toml"),
        toml::to_string_pretty(&config).unwrap(),
    )
    .unwrap();
    prepared(root);
    integrate(root);
    record(
        root,
        "story",
        json!({"kind":"story","id":"S-dropped","title":"Dropped","change":"C","paths":["x"]}),
    );
    call(root, &["story", "cancel", "S-dropped", "--by", "owner"], 0);
    record(
        root,
        "gate",
        json!({"kind":"gate","id":"G-only-dropped","title":"Only dropped","refs":["S-dropped"]}),
    );
    let gate = call(root, &["gate", "evaluate", "G-only-dropped"], 3);
    assert!(
        gate.to_string()
            .contains("Every story in the gate's scope is cancelled"),
        "{gate}"
    );
    record(
        root,
        "gate",
        json!({"kind":"gate","id":"GR","title":"Staging gate","refs":["S","S-dropped"],"required_checks":["stage"],"data":{"environment":"staging-fixture"}}),
    );
    record(
        root,
        "release",
        json!({"kind":"release","id":"R","title":"Release","refs":["S","S-dropped"],"required_gates":["GR"]}),
    );
    call(
        root,
        &["verify", "run", "--story", "S", "--check", "stage"],
        0,
    );
    call(root, &["gate", "evaluate", "GR"], 0);
    call(
        root,
        &[
            "release",
            "promote",
            "R",
            "--environment",
            "staging-fixture",
            "--by",
            "maintainer",
        ],
        0,
    );
    assert_eq!(
        call(root, &["story", "show", "S"], 0)["record"]["status"],
        "released"
    );
    assert_eq!(
        call(root, &["story", "show", "S-dropped"], 0)["record"]["status"],
        "cancelled"
    );
}

#[test]
fn changelog_drafts_notes_from_integrated_stories_since_the_last_release_tag() {
    let d = setup();
    let root = d.path();
    git(root, &["tag", "-a", "v0.1.0", "-m", "first"]);
    prepared(root);
    integrate(root);
    record(
        root,
        "story",
        json!({"kind":"story","id":"S-later","title":"Not done yet","change":"C","paths":["later"]}),
    );
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "records"]);
    git(root, &["tag", "archive/snapshot"]);

    let index = || fs::read(root.join(".git/index")).unwrap();
    let before = (index(), git(root, &["status", "--porcelain"]));
    let notes = call(root, &["changelog"], 0);
    assert_eq!(
        before,
        (index(), git(root, &["status", "--porcelain"])),
        "changelog writes nothing"
    );
    assert_eq!(
        notes["range"]["since"], "v0.1.0",
        "other tags are skipped: {notes}"
    );
    assert_eq!(notes["groups"].as_array().unwrap().len(), 1, "{notes}");
    assert_eq!(notes["groups"][0]["change"], "C");
    assert_eq!(notes["groups"][0]["title"], "Result contract");
    let stories = notes["groups"][0]["stories"].as_array().unwrap();
    assert_eq!(stories.len(), 1, "pending stories are not entries: {notes}");
    assert_eq!(stories[0]["id"], "S");
    let view = human(root, &["changelog"]);
    assert!(view.contains("### Result contract"), "{view}");
    assert!(view.contains("- Implement result (S, "), "{view}");

    // A release tag at HEAD leaves nothing new, and says so.
    git(root, &["tag", "-a", "v0.2.0", "-m", "second"]);
    let notes = call(root, &["changelog"], 0);
    assert_eq!(notes["range"]["tag_is_head"], true);
    assert!(notes["groups"].as_array().unwrap().is_empty());
    assert!(human(root, &["changelog"]).contains("(HEAD)"));

    // An explicit start, a change filter, and reopened work.
    let notes = call(
        root,
        &["changelog", "--since", "v0.1.0", "--change", "C"],
        0,
    );
    assert_eq!(notes["groups"][0]["stories"][0]["id"], "S");
    call(root, &["story", "reopen", "S"], 0);
    let notes = call(root, &["changelog", "--since", "v0.1.0"], 0);
    assert!(notes["groups"].as_array().unwrap().is_empty(), "{notes}");
    assert_eq!(notes["excluded"][0]["id"], "S");
    assert_eq!(notes["excluded"][0]["reason"], "reopened after integration");
    assert!(refused(root, &["changelog", "--since", "no-such-ref"], 2).contains("not a commit"));
}

/// Rewrite one `data` field of S's delivery receipt, as an older or damaged
/// project would hold it.
fn set_receipt(root: &Path, field: &str, value: &str) {
    let id = call(root, &["story", "show", "S"], 0)["record"]["data"]["delivery"]
        .as_str()
        .unwrap()
        .to_string();
    let path = root.join(format!("project-ledger/deliveries/{id}.yaml"));
    let text = fs::read_to_string(&path).unwrap();
    let mut out = vec![];
    let mut done = false;
    for line in text.lines() {
        if line.starts_with(&format!("  {field}:")) {
            out.push(format!("  {field}: {value}"));
            done = true;
        } else {
            out.push(line.to_string());
        }
    }
    assert!(done, "{field} missing from {text}");
    fs::write(&path, out.join("\n") + "\n").unwrap();
}

#[test]
fn changelog_accounts_for_every_integrated_story() {
    let d = setup();
    let root = d.path();
    git(root, &["tag", "-a", "v0.1.0", "-m", "first"]);
    prepared(root);
    integrate(root);
    record(
        root,
        "story",
        json!({"kind":"story","id":"S-dropped","title":"Dropped","change":"C","paths":["x"]}),
    );
    call(root, &["story", "cancel", "S-dropped", "--by", "owner"], 0);
    let entry = |notes: &Value| notes["groups"][0]["stories"][0].clone();

    set_receipt(root, "tree_verified", "false");
    let notes = call(root, &["changelog"], 0);
    assert_eq!(
        notes["groups"][0]["stories"].as_array().unwrap().len(),
        1,
        "cancelled work is not an entry: {notes}"
    );
    assert_eq!(
        entry(&notes)["notes"],
        json!(["integrated tree not verified"])
    );
    assert!(entry(&notes)["integrated_at"].is_string(), "{notes}");

    let head = git(root, &["rev-parse", "HEAD"]);
    git(root, &["switch", "-qc", "side"]);
    write(root, "side.txt", "side\n");
    git(root, &["add", "side.txt"]);
    git(root, &["commit", "-qm", "side"]);
    let side = git(root, &["rev-parse", "HEAD"]);
    git(root, &["switch", "-q", "main"]);
    set_receipt(root, "integration_head", &side);
    let notes = call(root, &["changelog"], 0);
    assert!(notes["groups"].as_array().unwrap().is_empty(), "{notes}");
    assert_eq!(notes["excluded"][0]["reason"], "on another branch");
    set_receipt(
        root,
        "integration_head",
        "deadbeefdeadbeefdeadbeefdeadbeefdeadbeef",
    );
    assert_eq!(
        call(root, &["changelog"], 0)["excluded"][0]["reason"],
        "commit unknown locally; fetch it"
    );
    set_receipt(root, "integration_head", &head);

    assert!(refused(root, &["changelog", "--release", "NOPE"], 2).contains("NOPE"));
    assert!(refused(root, &["changelog", "--release", "C"], 2).contains("not a release"));
}

#[test]
fn changelog_follows_the_latest_integration_of_a_story_reopened_twice() {
    let d = setup();
    let root = d.path();
    prepared(root);
    integrate(root);
    git(
        root,
        &["tag", "-a", "v0.2.0", "-m", "after the first integration"],
    );
    call(root, &["story", "reopen", "S"], 0);
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "reopened"]);
    let data = call(
        root,
        &[
            "dispatch", "start", "--story", "S", "--base", "HEAD", "--owner", "builder",
        ],
        0,
    );
    // The worktree is created when work starts (#116).
    let created = call(
        root,
        &[
            "worktree",
            "create",
            "--attempt",
            data["attempt"]["record"]["id"].as_str().unwrap(),
        ],
        0,
    );
    let path = PathBuf::from(created["worktree"].as_str().unwrap());
    write(&path, "src/result.txt", "result, again\n");
    git(&path, &["add", "."]);
    git(&path, &["commit", "-qm", "implement result again"]);
    integrate(root);
    assert_eq!(
        call(root, &["changelog"], 0)["groups"][0]["stories"][0]["id"],
        "S"
    );
    call(root, &["story", "reopen", "S"], 0);
    let notes = call(root, &["changelog"], 0);
    assert_eq!(notes["excluded"][0]["id"], "S", "{notes}");
    assert_eq!(notes["excluded"][0]["reason"], "reopened after integration");
}

#[test]
fn roadmap_update_names_missing_or_mismatched_preserved_fields() {
    let dir = setup();
    let root = dir.path();

    record(
        root,
        "roadmap",
        json!({
            "kind": "roadmap",
            "id": "RM-41",
            "title": "Original roadmap",
            "status": "draft",
            "description": "Initial scope"
        }),
    );

    let shown = call(root, &["roadmap", "show", "RM-41"], 0);
    let rev = shown["revision"].as_str().unwrap().to_string();

    // Partial update omitting created_at must name created_at as missing
    let partial = tempfile::NamedTempFile::new().unwrap();
    fs::write(
        partial.path(),
        json!({
            "kind": "roadmap",
            "id": "RM-41",
            "title": "Updated roadmap",
            "status": "draft",
            "description": "Updated scope"
        })
        .to_string(),
    )
    .unwrap();
    let msg = refused(
        root,
        &[
            "roadmap",
            "update",
            "RM-41",
            "--file",
            partial.path().to_str().unwrap(),
            "--expect",
            &rev,
            "--dry-run",
        ],
        2,
    );
    assert!(
        msg.contains("created_at") && msg.contains("missing"),
        "expected error to name missing created_at, got: {msg}"
    );

    // Update changing status while keeping created_at must name status
    let mut changed_record = shown["record"].clone();
    changed_record["status"] = json!("accepted");
    let changed = tempfile::NamedTempFile::new().unwrap();
    fs::write(changed.path(), changed_record.to_string()).unwrap();
    let msg2 = refused(
        root,
        &[
            "roadmap",
            "update",
            "RM-41",
            "--file",
            changed.path().to_str().unwrap(),
            "--expect",
            &rev,
            "--dry-run",
        ],
        2,
    );
    assert!(
        msg2.contains("status"),
        "expected error to name mismatched status, got: {msg2}"
    );
}
