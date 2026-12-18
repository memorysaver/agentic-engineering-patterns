//! 5.0.5: refreshing a rebased attempt's base (#112), recording a native story
//! that was integrated outside AEP (#110), and the candidate identity a check
//! command can read (#111).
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
/// Start S-name from the current HEAD in its own worktree, commit its file
/// and verify it. Returns the attempt ID and the worktree.
fn implement(root: &Path, scratch: &Path, name: &str) -> (String, PathBuf) {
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
    write(&worktree, &format!("src/{name}.txt"), &format!("{name}\n"));
    git(&worktree, &["add", "."]);
    git(&worktree, &["commit", "-qm", &format!("implement {name}")]);
    call(root, &["verify", "run", "--story", &format!("S-{name}")], 0);
    (id, worktree)
}
fn revision(root: &Path, attempt: &str) -> String {
    call(root, &["attempt", "status", attempt], 0)["revision"]
        .as_str()
        .unwrap()
        .to_string()
}
/// The refresh-base arguments for `attempt` onto the current tip of `target`.
fn refresh_args(root: &Path, attempt: &str, worktree: &Path, target: &str) -> Vec<String> {
    let onto = git(root, &["rev-parse", target]);
    vec![
        "attempt".into(),
        "refresh-base".into(),
        attempt.into(),
        "--target".into(),
        target.into(),
        "--onto".into(),
        onto,
        "--expect-head".into(),
        git(worktree, &["rev-parse", "HEAD"]),
        "--expect".into(),
        revision(root, attempt),
    ]
}
fn refresh(root: &Path, attempt: &str, worktree: &Path, target: &str, code: i32) -> Value {
    let args = refresh_args(root, attempt, worktree, target);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    call(root, &args, code)
}

#[test]
fn rebased_attempt_refreshes_its_base_and_delivers_after_fresh_verification() {
    let d = project(&["a", "b"], "test -d src");
    let root = d.path();
    let scratch = tempfile::tempdir().unwrap();
    let (_, _) = implement(root, scratch.path(), "a");
    let (b, worker) = implement(root, scratch.path(), "b");
    call(root, &["deliver", "merge", "--story", "S-a", "--local"], 0);

    // The stale candidate names the way forward instead of only "rebase".
    let plan = call(root, &["deliver", "plan", "--story", "S-b"], 0);
    assert_eq!(plan["local_merge"]["up_to_date"], false, "{plan}");
    let next = plan["local_merge"]["next_action"].as_str().unwrap();
    assert!(next.contains("aep attempt refresh-base"), "{next}");
    let message = refused(
        root,
        &["deliver", "merge", "--story", "S-b", "--local", "--dry-run"],
        3,
    );
    assert!(message.contains("aep attempt refresh-base"), "{message}");

    // After the rebase, the old base makes S-a's file look out of scope.
    git(&worker, &["rebase", "-q", "main"]);
    let message = refused(root, &["verify", "plan", "--story", "S-b"], 3);
    assert!(message.contains("src/a.txt"), "{message}");
    assert!(message.contains("aep attempt refresh-base"), "{message}");

    // A dry run reports the new scope and writes nothing.
    let mut args = refresh_args(root, &b, &worker, "main");
    args.push("--dry-run".into());
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let status = git(root, &["status", "--porcelain"]);
    let dry = call(root, &args, 0);
    assert_eq!(dry["refresh"]["paths"], json!(["src/b.txt"]), "{dry}");
    assert_eq!(git(root, &["status", "--porcelain"]), status);

    let main = git(root, &["rev-parse", "main"]);
    let done = refresh(root, &b, &worker, "main", 0);
    assert_eq!(done["refresh"]["base"], main.as_str());
    let attempt = call(root, &["attempt", "status", &b], 0)["record"].clone();
    assert_eq!(attempt["data"]["base"], main.as_str());
    assert_eq!(attempt["data"]["base_refreshes"][0]["to"], main.as_str());
    assert!(attempt["data"]["dispatch_base"].is_string());

    // The same refresh again changes nothing.
    let again = refresh(root, &b, &worker, "main", 0);
    assert_eq!(again["unchanged"], true, "{again}");

    // Checks run against the old base do not count for the new one.
    let message = refused(
        root,
        &["deliver", "merge", "--story", "S-b", "--local", "--dry-run"],
        3,
    );
    assert!(message.contains("check"), "{message}");
    call(root, &["verify", "run", "--story", "S-b"], 0);
    call(root, &["deliver", "merge", "--story", "S-b", "--local"], 0);
    assert!(root.join("src/a.txt").is_file() && root.join("src/b.txt").is_file());
    assert_eq!(
        call(root, &["story", "show", "S-b"], 0)["record"]["status"],
        "integrated"
    );
}

#[test]
fn a_refreshed_attempt_is_blocked_again_when_the_target_moves_on() {
    let d = project(&["a", "b", "c"], "test -d src");
    let root = d.path();
    let scratch = tempfile::tempdir().unwrap();
    implement(root, scratch.path(), "a");
    let (b, worker_b) = implement(root, scratch.path(), "b");
    let (c, worker_c) = implement(root, scratch.path(), "c");
    call(root, &["deliver", "merge", "--story", "S-a", "--local"], 0);
    git(&worker_c, &["rebase", "-q", "main"]);
    refresh(root, &c, &worker_c, "main", 0);
    git(&worker_b, &["rebase", "-q", "main"]);
    refresh(root, &b, &worker_b, "main", 0);
    call(root, &["verify", "run", "--story", "S-b"], 0);
    call(root, &["deliver", "merge", "--story", "S-b", "--local"], 0);
    // C's own checks still pass, but it cannot fast-forward onto main.
    call(root, &["verify", "run", "--story", "S-c"], 0);
    let message = refused(
        root,
        &["deliver", "merge", "--story", "S-c", "--local", "--dry-run"],
        3,
    );
    assert!(message.contains("aep attempt refresh-base"), "{message}");
    git(&worker_c, &["rebase", "-q", "main"]);
    refresh(root, &c, &worker_c, "main", 0);
    call(root, &["verify", "run", "--story", "S-c"], 0);
    call(root, &["deliver", "merge", "--story", "S-c", "--local"], 0);
}

#[test]
fn refresh_base_refuses_unsafe_or_stale_requests_without_writing() {
    let d = project(&["a", "b"], "test -d src");
    let root = d.path();
    let scratch = tempfile::tempdir().unwrap();
    implement(root, scratch.path(), "a");
    let (b, worker) = implement(root, scratch.path(), "b");
    call(root, &["deliver", "merge", "--story", "S-a", "--local"], 0);
    let attempt_file = format!("project-ledger/attempts/{b}.yaml");
    let before = fs::read_to_string(root.join(&attempt_file)).unwrap();
    let attempt = |args: Vec<String>, code: i32| -> String {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let message = refused(root, &args, code);
        assert_eq!(
            fs::read_to_string(root.join(&attempt_file)).unwrap(),
            before
        );
        message
    };

    // Not rebased yet: the head does not contain the new base.
    let message = attempt(refresh_args(root, &b, &worker, "main"), 3);
    assert!(message.contains("rebase the attempt branch"), "{message}");
    git(&worker, &["rebase", "-q", "main"]);

    // Stale revision, stale head, abbreviated commit, unknown or wrong target.
    let mut args = refresh_args(root, &b, &worker, "main");
    args[10] = "0".into();
    assert!(attempt(args, 5).contains("revision changed"));
    let mut args = refresh_args(root, &b, &worker, "main");
    args[8] = git(root, &["rev-parse", "main"]);
    assert!(attempt(args, 5).contains("not the expected"));
    let mut args = refresh_args(root, &b, &worker, "main");
    args[6] = args[6][..12].to_string();
    assert!(attempt(args, 2).contains("full commit ID"));
    let mut args = refresh_args(root, &b, &worker, "main");
    args[4] = "nowhere".into();
    assert!(attempt(args, 3).contains("Unknown target branch"));
    let branch = git(&worker, &["rev-parse", "--abbrev-ref", "HEAD"]);
    let mut args = refresh_args(root, &b, &worker, "main");
    args[4] = branch.clone();
    args[6] = git(root, &["rev-parse", &branch]);
    assert!(attempt(args, 3).contains("integration branch"));
    // A commit that is not the target's tip.
    let mut args = refresh_args(root, &b, &worker, "main");
    args[6] = git(root, &["rev-parse", "main~1"]);
    assert!(attempt(args, 5).contains("not "));

    // A dirty attempt worktree.
    write(&worker, "src/b.txt", "uncommitted\n");
    attempt(refresh_args(root, &b, &worker, "main"), 3);
    git(&worker, &["checkout", "--", "src/b.txt"]);

    // Edits outside the story, including a deletion and a rename, stay refused.
    for (label, change) in [
        ("edit", vec![vec!["sh", "-c", "echo extra >> README.md"]]),
        ("delete", vec![vec!["rm", "-q", "src/a.txt"]]),
        ("rename", vec![vec!["mv", "src/a.txt", "src/b-moved.txt"]]),
    ] {
        let start = git(&worker, &["rev-parse", "HEAD"]);
        for step in change {
            if step[0] == "rm" || step[0] == "mv" {
                git(&worker, &step);
            } else {
                assert!(
                    Command::new(step[0])
                        .args(&step[1..])
                        .current_dir(&worker)
                        .status()
                        .unwrap()
                        .success()
                );
            }
        }
        git(&worker, &["add", "-A"]);
        git(&worker, &["commit", "-qm", label]);
        let message = attempt(refresh_args(root, &b, &worker, "main"), 3);
        assert!(
            message.contains("outside story scope"),
            "{label}: {message}"
        );
        git(&worker, &["reset", "-q", "--hard", &start]);
    }

    // The control checkout must be on the target and clean.
    write(root, "README.md", "dirty\n");
    attempt(refresh_args(root, &b, &worker, "main"), 3);
    git(root, &["checkout", "--", "README.md"]);
    refresh(root, &b, &worker, "main", 0);
}

#[test]
fn a_remote_tracking_target_refreshes_without_checking_it_out() {
    let d = project(&["a", "b"], "test -d src");
    let root = d.path();
    let scratch = tempfile::tempdir().unwrap();
    implement(root, scratch.path(), "a");
    let (b, worker) = implement(root, scratch.path(), "b");
    call(root, &["deliver", "merge", "--story", "S-a", "--local"], 0);
    // The provider's base branch as seen through a fetch.
    // It is one commit ahead of this checkout's main.
    let side = scratch.path().join("upstream");
    git(
        root,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            side.to_str().unwrap(),
            "main",
        ],
    );
    write(&side, "src/a.txt", "a, upstream\n");
    git(&side, &["commit", "-qam", "upstream edit"]);
    let upstream = git(&side, &["rev-parse", "HEAD"]);
    git(root, &["update-ref", "refs/remotes/origin/main", &upstream]);
    git(&worker, &["rebase", "-q", "origin/main"]);
    let done = refresh(root, &b, &worker, "origin/main", 0);
    assert_eq!(done["refresh"]["target"], "refs/remotes/origin/main");
    assert_eq!(done["refresh"]["paths"], json!(["src/b.txt"]));
    // A local merge cannot deliver it: the refreshed base is not in main.
    call(root, &["verify", "run", "--story", "S-b"], 0);
    let message = refused(
        root,
        &["deliver", "merge", "--story", "S-b", "--local", "--dry-run"],
        3,
    );
    assert!(
        message.contains("not part of the integration branch"),
        "{message}"
    );
}

#[test]
fn native_story_integrated_outside_aep_is_recorded_with_inspection() {
    let d = project(&["a", "b"], "test -d src");
    let root = d.path();
    // S-a was done by hand on main, outside AEP.
    write(root, "src/a.txt", "a\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "manual a"]);
    let commit = git(root, &["rev-parse", "HEAD"]);
    let ready = |id: &str| -> bool {
        call(root, &["dispatch", "plan", "--story", id], 0)["stories"][0]["ready"] == true
    };
    assert!(ready("S-a"));

    // Without the flag the refusal names it.
    let message = refused(
        root,
        &[
            "story",
            "reconcile",
            "S-a",
            "--commit",
            &commit,
            "--by",
            "owner",
        ],
        3,
    );
    assert!(message.contains("--outside-aep"), "{message}");
    // A commit that does not touch the story's paths is refused.
    let readme = git(root, &["rev-parse", "HEAD~1"]);
    let message = refused(
        root,
        &[
            "story",
            "reconcile",
            "S-b",
            "--commit",
            &readme,
            "--by",
            "owner",
            "--outside-aep",
        ],
        3,
    );
    assert!(message.contains("story's paths"), "{message}");
    // A commit that is not in the integration history is refused.
    let side = tempfile::tempdir().unwrap();
    let side_tree = side.path().join("side");
    git(
        root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "side",
            side_tree.to_str().unwrap(),
        ],
    );
    write(&side_tree, "src/b.txt", "b\n");
    git(&side_tree, &["add", "."]);
    git(&side_tree, &["commit", "-qm", "side b"]);
    let unmerged = git(&side_tree, &["rev-parse", "HEAD"]);
    refused(
        root,
        &[
            "story",
            "reconcile",
            "S-b",
            "--commit",
            &unmerged,
            "--by",
            "owner",
            "--outside-aep",
        ],
        3,
    );

    // A dry run creates no worktree or record.
    let worktrees = git(root, &["worktree", "list"]);
    let status = git(root, &["status", "--porcelain"]);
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
            "--dry-run",
        ],
        0,
    );
    assert_eq!(git(root, &["worktree", "list"]), worktrees);
    assert_eq!(git(root, &["status", "--porcelain"]), status);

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
    let story = call(root, &["story", "show", "S-a"], 0)["record"].clone();
    assert_eq!(story["status"], "integrated", "{story}");
    assert!(!ready("S-a"));
    let changelog = call(root, &["changelog"], 0).to_string();
    assert!(changelog.contains("integrated outside AEP"), "{changelog}");
}

#[test]
fn outside_aep_reconcile_refuses_a_story_with_an_active_attempt() {
    let d = project(&["a"], "test -d src");
    let root = d.path();
    let scratch = tempfile::tempdir().unwrap();
    implement(root, scratch.path(), "a");
    write(root, "src/a.txt", "a\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "manual a"]);
    let commit = git(root, &["rev-parse", "HEAD"]);
    let message = refused(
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
        3,
    );
    assert!(
        message.to_lowercase().contains("in_progress") || message.contains("attempt"),
        "{message}"
    );
}

#[test]
fn check_commands_can_read_the_candidate_identity() {
    let d = project(
        &["a"],
        r#"test "$AEP_HEAD" = "$(git rev-parse HEAD)" && test "$AEP_STORY" = S-a && test "$AEP_CHECK" = test && test -n "$AEP_ATTEMPT" && test -n "$AEP_FINGERPRINT""#,
    );
    let root = d.path();
    let scratch = tempfile::tempdir().unwrap();
    // `implement` runs the check, which fails unless every variable is set.
    let (attempt, _) = implement(root, scratch.path(), "a");
    let plan = call(root, &["verify", "plan", "--story", "S-a"], 0);
    assert!(plan.to_string().contains(&attempt));
}

#[cfg(unix)]
#[test]
fn a_pr_whose_provider_base_advanced_refreshes_and_merges() {
    use std::os::unix::fs::PermissionsExt;
    let d = project(&["a", "b"], "test -d src");
    let root = d.path();
    let scratch = tempfile::tempdir().unwrap();
    let remote = scratch.path().join("remote");
    fs::create_dir(&remote).unwrap();
    git(&remote, &["init", "--bare", "-q"]);
    git(root, &["remote", "add", "origin", remote.to_str().unwrap()]);
    implement(root, scratch.path(), "a");
    let (b, worker) = implement(root, scratch.path(), "b");
    let mock = write(
        scratch.path(),
        "bin/gh",
        include_str!("fixtures/gh-mock.py"),
    );
    fs::set_permissions(&mock, fs::Permissions::from_mode(0o755)).unwrap();
    let state = scratch.path().join("state.json");
    let provider = scratch.path().join("provider");
    let env = |head: &str, base: &str| -> Vec<(String, String)> {
        vec![
            (
                "PATH".into(),
                format!(
                    "{}:{}",
                    mock.parent().unwrap().display(),
                    std::env::var("PATH").unwrap()
                ),
            ),
            ("AEP_TEST_STATE".into(), state.to_string_lossy().into()),
            ("AEP_TEST_STORY".into(), String::new()),
            ("AEP_TEST_SCENARIO".into(), "plain".into()),
            ("AEP_TEST_HEAD".into(), head.into()),
            ("AEP_TEST_BASE".into(), base.into()),
            (
                "AEP_TEST_PROVIDER".into(),
                provider.to_string_lossy().into(),
            ),
        ]
    };
    let provider_call = |env: &[(String, String)], args: &[&str], code: i32| -> Value {
        let out = Command::new(env!("CARGO_BIN_EXE_aep"))
            .arg("--json")
            .arg("--root")
            .arg(root)
            .envs(env.iter().cloned())
            .args(args)
            .output()
            .unwrap();
        let json: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(out.status.code(), Some(code), "{args:?}: {json}");
        json
    };
    let old_head = git(&worker, &["rev-parse", "HEAD"]);
    let old_base = git(root, &["rev-parse", "main"]);
    provider_call(
        &env(&old_head, &old_base),
        &["deliver", "pr", "--story", "S-b", "--base", "main"],
        0,
    );
    // S-a lands first, so the provider base moves past the PR's base.
    call(root, &["deliver", "merge", "--story", "S-a", "--local"], 0);
    let main = git(root, &["rev-parse", "main"]);
    let view = |head: &str| {
        fs::write(
            &state,
            json!({"state":"OPEN","headRefOid":head,"baseRefOid":main,"mergeStateStatus":"CLEAN","url":"https://example.invalid/pull/1"}).to_string(),
        )
        .unwrap();
    };
    view(&old_head);
    let refused = provider_call(
        &env(&old_head, &main),
        &["deliver", "merge", "--story", "S-b"],
        3,
    );
    let message = refused["diagnostics"][0]["message"].as_str().unwrap();
    assert!(message.contains("Provider base has advanced"), "{message}");
    assert!(message.contains("aep attempt refresh-base"), "{message}");

    // Rebase onto the provider base as fetched, record it, verify again.
    git(root, &["update-ref", "refs/remotes/origin/main", &main]);
    git(&worker, &["rebase", "-q", "origin/main"]);
    refresh(root, &b, &worker, "origin/main", 0);
    call(root, &["verify", "run", "--story", "S-b"], 0);
    let new_head = git(&worker, &["rev-parse", "HEAD"]);
    view(&new_head);
    git(
        root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "provider",
            provider.to_str().unwrap(),
            &main,
        ],
    );
    provider_call(
        &env(&new_head, &main),
        &["deliver", "merge", "--story", "S-b"],
        0,
    );
    assert_eq!(
        call(root, &["story", "show", "S-b"], 0)["record"]["status"],
        "integrated"
    );
}
