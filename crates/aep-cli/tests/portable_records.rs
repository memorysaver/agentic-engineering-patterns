//! 5.1: attempt records carry no machine-local path (#115). A worktree is the
//! checkout that has the attempt's branch; paths written by 5.0.x still resolve
//! and are removed only by `aep attempt clear-paths`. Worktrees are created when
//! work needs them, not when work is claimed or reconciled (#116).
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
/// The error message of a refused call, which must change nothing.
fn refused(root: &Path, args: &[&str], code: i32) -> String {
    let before = git(root, &["status", "--porcelain"]);
    let (result, actual) = run(root, args);
    assert_eq!(actual, code, "{args:?}: {result}");
    assert_eq!(result["side_effects"], false, "{args:?}: {result}");
    assert_eq!(git(root, &["status", "--porcelain"]), before, "{args:?}");
    result["diagnostics"][0]["message"]
        .as_str()
        .unwrap()
        .to_string()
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
const BDD: &str = "## ADDED Requirements\n### Requirement: Result\nThe system SHALL write a result.\n#### Scenario: success\n- **GIVEN** an input\n- **WHEN** work completes\n- **THEN** a result exists\n";

/// A project with one accepted change, layer and story per name; story S-x
/// owns `src/x.txt`. The check passes when `src` exists.
fn project(names: &[&str], check: &str) -> tempfile::TempDir {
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
        command: vec!["sh".into(), "-c".into(), check.into()],
        cwd: ".".into(),
        timeout_seconds: 5,
        paths: vec![],
        env: vec![],
        required: true,
        provenance: None,
    });
    settings.policy.max_parallel = 4;
    fs::write(config, toml::to_string_pretty(&settings).unwrap()).unwrap();
    for name in names {
        let delta = format!("project-ledger/changes/C-{name}/specs/result-{name}/spec.md");
        write(root, &delta, BDD);
        record(
            root,
            "change",
            json!({"kind":"change","id":format!("C-{name}"),"title":"Result","description":"Write a result.","data":{"specs":[{"capability":format!("result-{name}"),"path":delta,"baseline":null}]}}),
        );
        call(
            root,
            &["change", "accept", &format!("C-{name}"), "--by", "designer"],
            0,
        );
        record(
            root,
            "layer",
            json!({"kind":"layer","id":format!("L-{name}"),"title":"Layer"}),
        );
        record(
            root,
            "story",
            json!({"kind":"story","id":format!("S-{name}"),"title":"Implement","change":format!("C-{name}"),"layer":format!("L-{name}"),"paths":[format!("src/{name}.txt")]}),
        );
    }
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "contracts"]);
    d
}

fn attempt_file(root: &Path, id: &str) -> PathBuf {
    root.join(format!("project-ledger/attempts/{id}.yaml"))
}
/// Dispatch S-name in a worktree outside the repository; returns the attempt ID
/// and the worktree.
fn dispatch(root: &Path, scratch: &Path, name: &str) -> (String, PathBuf) {
    let worktree = scratch.join(format!("worker-{name}"));
    let base = git(root, &["rev-parse", "HEAD"]);
    let data = call(
        root,
        &[
            "dispatch",
            "start",
            "--story",
            &format!("S-{name}"),
            "--base",
            &base,
            "--owner",
            name,
            "--worktree",
            worktree.to_str().unwrap(),
        ],
        0,
    );
    let id = data["attempt"]["record"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    (id, worktree)
}
fn local_path_warnings(root: &Path) -> Vec<Value> {
    let data = call(root, &["check"], 0);
    assert_eq!(data["pass"], true, "{data}");
    data["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["code"] == "local_path")
        .cloned()
        .collect()
}

#[test]
fn attempts_record_no_local_path_and_find_their_worktree_by_branch() {
    let d = project(&["a"], "test -d src");
    let root = d.path();
    let scratch = tempfile::tempdir().unwrap();
    let (id, worktree) = dispatch(root, scratch.path(), "a");

    let text = fs::read_to_string(attempt_file(root, &id)).unwrap();
    assert!(!text.contains("worktree:"), "{text}");
    assert!(!text.contains("store:"), "{text}");
    assert!(!text.contains(scratch.path().to_str().unwrap()), "{text}");
    assert!(!text.contains(root.to_str().unwrap()), "{text}");
    assert!(local_path_warnings(root).is_empty());

    // The checkout moves; the branch still identifies it.
    let moved = scratch.path().join("moved");
    git(
        root,
        &[
            "worktree",
            "move",
            worktree.to_str().unwrap(),
            moved.to_str().unwrap(),
        ],
    );
    let inspect = call(root, &["worktree", "inspect", "--attempt", &id], 0);
    assert_eq!(
        PathBuf::from(inspect["worktree"].as_str().unwrap()),
        fs::canonicalize(&moved).unwrap()
    );
    write(&moved, "src/a.txt", "a\n");
    git(&moved, &["add", "."]);
    git(&moved, &["commit", "-qm", "implement a"]);
    call(root, &["verify", "run", "--story", "S-a"], 0);
}

#[test]
fn legacy_local_paths_still_resolve_and_are_cleared_on_request() {
    let d = project(&["a"], "test -d src");
    let root = d.path();
    let scratch = tempfile::tempdir().unwrap();
    let (id, worktree) = dispatch(root, scratch.path(), "a");

    // An attempt as 5.0.x wrote it, and a hand-typed path in a story.
    let file = attempt_file(root, &id);
    let mut attempt: serde_yaml_ng::Value =
        serde_yaml_ng::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    attempt["data"]["worktree"] = worktree.to_str().unwrap().into();
    attempt["data"]["store"] = root.to_str().unwrap().into();
    fs::write(&file, serde_yaml_ng::to_string(&attempt).unwrap()).unwrap();
    let story = root.join("project-ledger/stories/S-a.yaml");
    let text = fs::read_to_string(&story)
        .unwrap()
        .replace("description: ''", "description: See /Users/alice/notes.md");
    fs::write(&story, text).unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "records from 5.0.x"]);

    call(root, &["worktree", "inspect", "--attempt", &id], 0);
    let warnings = local_path_warnings(root);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    let attempt_warning = warnings
        .iter()
        .find(|w| w["record"] == id.as_str())
        .unwrap();
    let message = attempt_warning["message"].as_str().unwrap();
    assert!(message.contains("store, worktree"), "{message}");
    assert!(message.contains("aep attempt clear-paths"), "{message}");
    let story_warning = warnings.iter().find(|w| w["record"] == "S-a").unwrap();
    assert!(
        story_warning["message"]
            .as_str()
            .unwrap()
            .contains("description"),
        "{story_warning}"
    );

    // A dry run names what would change and writes nothing.
    let before = fs::read_to_string(&file).unwrap();
    let plan = call(root, &["--dry-run", "attempt", "clear-paths"], 0);
    assert_eq!(plan["cleared"][0]["attempt"], id.as_str(), "{plan}");
    assert_eq!(plan["cleared"][0]["removed"], json!(["worktree", "store"]));
    assert_eq!(fs::read_to_string(&file).unwrap(), before);

    call(root, &["attempt", "clear-paths"], 0);
    let after = fs::read_to_string(&file).unwrap();
    assert!(
        !after.contains("worktree:") && !after.contains("store:"),
        "{after}"
    );
    let warnings = local_path_warnings(root);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0]["record"], "S-a");
    call(root, &["worktree", "inspect", "--attempt", &id], 0);
    let again = call(root, &["attempt", "clear-paths"], 0);
    assert_eq!(again["unchanged"], true, "{again}");
}

/// The upgrade documented in docs/workflow/aep-v5-migration.md ("5.0 to
/// 5.1"): a project pinned to 5.0.x refuses 5.1 writes until its pin line
/// changes, after which `clear-paths` runs without any other step.
#[test]
fn upgrading_a_5_0_project_takes_the_pin_line_then_clear_paths() {
    let d = project(&["a"], "test -d src");
    let root = d.path();
    let scratch = tempfile::tempdir().unwrap();
    let (id, worktree) = dispatch(root, scratch.path(), "a");
    let file = attempt_file(root, &id);
    let mut attempt: serde_yaml_ng::Value =
        serde_yaml_ng::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    attempt["data"]["worktree"] = worktree.to_str().unwrap().into();
    attempt["data"]["store"] = root.to_str().unwrap().into();
    fs::write(&file, serde_yaml_ng::to_string(&attempt).unwrap()).unwrap();
    let config = root.join(".aep/config.toml");
    let current = fs::read_to_string(&config).unwrap();
    let pin = format!("cli_version = \"{}\"", aep_core::VERSION);
    assert!(current.contains(&pin), "{current}");
    fs::write(&config, current.replace(&pin, "cli_version = \"5.0.5\"")).unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "a 5.0.5 project"]);

    let message = refused(root, &["attempt", "clear-paths"], 4);
    assert!(message.contains("Project pins CLI 5.0.5"), "{message}");

    // Step 2: change the one line; nothing else needs to be committed first.
    let pinned = fs::read_to_string(&config).unwrap();
    fs::write(&config, pinned.replace("cli_version = \"5.0.5\"", &pin)).unwrap();
    let plan = call(root, &["attempt", "clear-paths", "--dry-run"], 0);
    assert_eq!(plan["cleared"][0]["removed"], json!(["worktree", "store"]));
    call(root, &["attempt", "clear-paths"], 0);
    let after = fs::read_to_string(&file).unwrap();
    assert!(
        !after.contains("worktree:") && !after.contains("store:"),
        "{after}"
    );
    call(root, &["worktree", "inspect", "--attempt", &id], 0);
}

#[test]
fn a_missing_worktree_names_the_branch_to_check_out() {
    let d = project(&["a"], "test -d src");
    let root = d.path();
    let scratch = tempfile::tempdir().unwrap();
    let (id, worktree) = dispatch(root, scratch.path(), "a");
    git(
        root,
        &["worktree", "remove", "--force", worktree.to_str().unwrap()],
    );
    let message = refused(root, &["worktree", "inspect", "--attempt", &id], 3);
    assert!(message.contains(&format!("aep/S-a-{id}")), "{message}");
    assert!(message.contains("aep worktree create"), "{message}");
}

fn has_branch(root: &Path, branch: &str) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ])
        .output()
        .unwrap()
        .status
        .success()
}
fn worktree_count(root: &Path) -> usize {
    git(root, &["worktree", "list", "--porcelain"])
        .lines()
        .filter(|l| l.starts_with("worktree "))
        .count()
}

#[test]
fn a_claim_creates_its_worktree_only_when_work_starts() {
    let d = project(&["a"], "test -d src");
    let root = d.path();
    let start = [
        "dispatch", "start", "--story", "S-a", "--base", "HEAD", "--owner", "builder",
    ];

    // A claim that is cancelled before work starts leaves no worktree or branch.
    let claimed = call(root, &start, 0);
    assert!(claimed["worktree"].is_null(), "{claimed}");
    let id = claimed["attempt"]["record"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let branch = claimed["branch"].as_str().unwrap().to_string();
    assert!(
        claimed["next"]
            .as_str()
            .unwrap()
            .contains("aep worktree create")
    );
    assert_eq!(worktree_count(root), 1);
    assert!(!has_branch(root, &branch));
    call(
        root,
        &["attempt", "record", &id, "--status", "cancelled"],
        0,
    );
    assert_eq!(worktree_count(root), 1);
    assert!(!has_branch(root, &branch));
    let message = refused(root, &["worktree", "create", "--attempt", &id], 3);
    assert!(message.contains("cancelled"), "{message}");

    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "cancel the claim"]);

    // Starting work creates it once, at the recorded base.
    let claimed = call(root, &start, 0);
    let id = claimed["attempt"]["record"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let plan = call(
        root,
        &["--dry-run", "worktree", "create", "--attempt", &id],
        0,
    );
    assert_eq!(plan["created"], true, "{plan}");
    assert_eq!(worktree_count(root), 1);
    let created = call(root, &["worktree", "create", "--attempt", &id], 0);
    assert_eq!(created["created"], true, "{created}");
    let path = PathBuf::from(created["worktree"].as_str().unwrap());
    assert!(path.ends_with(format!(".aep/worktrees/{id}")), "{created}");
    assert_eq!(created["launch_request"]["cwd"], created["worktree"]);
    assert_eq!(
        git(&path, &["rev-parse", "HEAD"]),
        git(root, &["rev-parse", "HEAD"])
    );
    let again = call(root, &["worktree", "create", "--attempt", &id], 0);
    assert_eq!(again["created"], false, "{again}");
    assert_eq!(again["worktree"], created["worktree"]);
    call(root, &["attempt", "record", &id, "--status", "running"], 0);
    assert_eq!(worktree_count(root), 2);

    // Another clone of the work checks out the existing branch, never a fresh one.
    write(&path, "src/a.txt", "a\n");
    git(&path, &["add", "."]);
    git(&path, &["commit", "-qm", "implement a"]);
    let head = git(&path, &["rev-parse", "HEAD"]);
    git(root, &["worktree", "remove", path.to_str().unwrap()]);
    let scratch = tempfile::tempdir().unwrap();
    let elsewhere = scratch.path().join("elsewhere");
    call(
        root,
        &[
            "worktree",
            "create",
            "--attempt",
            &id,
            "--path",
            elsewhere.to_str().unwrap(),
        ],
        0,
    );
    assert_eq!(git(&elsewhere, &["rev-parse", "HEAD"]), head);
    call(root, &["verify", "run", "--story", "S-a"], 0);
}

#[test]
fn reconciling_creates_no_worktree_until_verification_needs_one() {
    let d = project(&["a"], "test -d src");
    let root = d.path();
    write(root, "src/a.txt", "a\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "a, outside AEP"]);
    let commit = git(root, &["rev-parse", "HEAD"]);
    call(
        root,
        &[
            "story",
            "reconcile",
            "S-a",
            "--commit",
            &commit,
            "--by",
            "owner",
            "--outside-aep",
        ],
        0,
    );
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "reconcile"]);
    assert_eq!(worktree_count(root), 1);
    let branches = git(root, &["branch", "--list", "aep/import-*"]);
    assert!(branches.is_empty(), "{branches}");

    call(root, &["verify", "run", "--story", "S-a"], 0);
    assert_eq!(worktree_count(root), 2);
    let branches = git(root, &["branch", "--list", "aep/import-*"]);
    assert!(!branches.is_empty());
}
