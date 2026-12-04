//! 5.0.3 local-agent conveniences: batch input written all or nothing, IDs
//! allocated when omitted, and the read-only `aep brief`.
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}");
    String::from_utf8(output.stdout).unwrap().trim().into()
}
fn run(root: &Path, args: &[&str], stdin: Option<&str>) -> (Value, i32) {
    use std::io::Write;
    let mut child = Command::new(env!("CARGO_BIN_EXE_aep"))
        .arg("--json")
        .arg("--root")
        .arg(root)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.unwrap_or("").as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let result: Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("invalid JSON: {:?}", out));
    (result, out.status.code().unwrap())
}
fn call(root: &Path, args: &[&str], code: i32) -> Value {
    let (result, actual) = run(root, args, None);
    assert_eq!(actual, code, "{args:?}: {result}");
    result["data"].clone()
}
/// Run with `--file -` and the given input; return data or the first error.
fn feed(root: &Path, args: &[&str], input: &str, code: i32) -> Value {
    let mut all = args.to_vec();
    all.extend(["--file", "-"]);
    let (result, actual) = run(root, &all, Some(input));
    assert_eq!(actual, code, "{args:?}: {result}");
    if code == 0 {
        result["data"].clone()
    } else {
        result["diagnostics"][0]["message"].clone()
    }
}
fn ids(root: &Path, kind: &str) -> Vec<String> {
    call(root, &["query", "--kind", kind], 0)["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["record"]["id"].as_str().unwrap().to_string())
        .collect()
}
fn setup() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.email", "fixture@example.invalid"]);
    git(root, &["config", "user.name", "Fixture"]);
    fs::write(root.join("README.md"), "Fixture\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    call(root, &["init"], 0);
    d
}

#[test]
fn a_batch_is_validated_together_and_written_all_or_nothing() {
    let d = setup();
    let root = d.path();
    // Records that refer to each other are created in one step (#90).
    let mutual = "kind: roadmap\nid: RM-1\ntitle: Direction\nrefs: [D-1]\n---\nkind: decision\nid: D-1\ntitle: Its decision\nrefs: [RM-1]\n";
    feed(root, &["--dry-run", "new"], mutual, 0);
    assert!(ids(root, "roadmap").is_empty(), "a dry run writes nothing");
    let saved = feed(root, &["new"], mutual, 0);
    assert_eq!(saved["records"], json!(["RM-1", "D-1"]));
    let events = call(root, &["timeline", "RM-1"], 0)["events"].clone();
    assert_eq!(
        events.as_array().unwrap().len(),
        1,
        "one event for the batch"
    );

    // One bad document leaves the whole batch unwritten.
    let message = feed(
        root,
        &["decision", "new"],
        "id: D-2\ntitle: Fine\n---\nid: D-3\ntitle: Already decided\nstatus: accepted\n",
        3,
    );
    assert!(message.as_str().unwrap().contains("D-3"), "{message}");
    assert_eq!(ids(root, "decision"), vec!["D-1"]);
    let message = feed(
        root,
        &["decision", "new"],
        "id: D-4\ntitle: a\n---\nid: D-4\ntitle: b\n",
        2,
    );
    assert!(
        message.as_str().unwrap().contains("appears twice"),
        "{message}"
    );
    let message = feed(
        root,
        &["story", "new"],
        "kind: decision\nid: D-5\ntitle: x\n",
        2,
    );
    assert!(
        message.as_str().unwrap().contains("aep new --file"),
        "{message}"
    );
    let message = feed(root, &["new"], "id: X-1\ntitle: no kind\n", 2);
    assert!(message.as_str().unwrap().contains("kind"), "{message}");

    // A JSON array works too, and the kind defaults to the command's kind.
    feed(
        root,
        &["decision", "new"],
        r#"[{"id":"D-6","title":"A"},{"id":"D-7","title":"B","refs":["D-6"]}]"#,
        0,
    );
    assert_eq!(ids(root, "decision"), vec!["D-1", "D-6", "D-7"]);

    // Duplicate keys are refused in JSON arrays as in YAML.
    let message = feed(
        root,
        &["decision", "new"],
        r#"[{"id":"D-8","title":"a","title":"b"}]"#,
        2,
    );
    assert!(message.as_str().unwrap().contains("duplicate"), "{message}");
    // A Markdown record file is front matter plus a body, not an input.
    let message = feed(
        root,
        &["decision", "new"],
        "---\nid: D-9\ntitle: md\n---\n# Heading only\n",
        2,
    );
    assert!(
        message.as_str().unwrap().contains("description field"),
        "{message}"
    );
    // A protected kind is refused as such, whichever command receives it.
    let message = feed(
        root,
        &["story", "new"],
        "kind: event\nid: E-1\ntitle: x\n",
        2,
    );
    assert!(
        message
            .as_str()
            .unwrap()
            .contains("written by their own commands"),
        "{message}"
    );
    assert_eq!(ids(root, "decision"), vec!["D-1", "D-6", "D-7"]);
}

#[test]
fn an_omitted_id_gets_the_next_free_one_for_its_kind() {
    let d = setup();
    let root = d.path();
    feed(root, &["roadmap", "new"], "id: RM-007\ntitle: Seven\n", 0);
    let saved = feed(
        root,
        &["roadmap", "new"],
        "title: Next\n---\ntitle: After\n",
        0,
    );
    assert_eq!(saved["allocated"], json!(["RM-008", "RM-009"]));
    let saved = feed(root, &["story", "new"], "title: First story\n", 0);
    assert_eq!(saved["allocated"], json!(["S-1"]));
    // An explicit ID in the same batch is skipped over.
    let saved = feed(
        root,
        &["new"],
        "kind: story\nid: S-2\ntitle: x\n---\nkind: story\ntitle: y\n",
        0,
    );
    assert_eq!(saved["allocated"], json!(["S-3"]));
}

#[test]
fn brief_reorients_without_writing_anything() {
    let d = setup();
    let root = d.path();
    let empty = call(root, &["brief"], 0);
    assert_eq!(empty["next"]["step"], "none");
    assert_eq!(empty["where"]["check"]["pass"], true);

    let delta = "project-ledger/changes/C-1/specs/result/spec.md";
    fs::create_dir_all(root.join("project-ledger/changes/C-1/specs/result")).unwrap();
    fs::write(root.join(delta), "## ADDED Requirements\n### Requirement: Result\nThe system SHALL write a result.\n#### Scenario: success\n- **GIVEN** an input\n- **WHEN** work completes\n- **THEN** a result exists\n").unwrap();
    feed(
        root,
        &["new"],
        &format!(
            "kind: change\nid: C-1\ntitle: Result\ndescription: Write a result.\ndata:\n  specs:\n    - capability: result\n      path: {delta}\n      baseline: null\n---\nkind: story\nid: S-1\ntitle: Implement result\nchange: C-1\npaths: [src]\n---\nkind: decision\nid: D-1\ntitle: Use files\ndescription: Results are files.\n---\nkind: decision\nid: D-2\ntitle: Open question\ndescription: Which format?\n---\nkind: decision\nid: D-3\ntitle: Placeholder\n"
        ),
        0,
    );
    call(root, &["change", "accept", "C-1", "--by", "owner"], 0);
    call(
        root,
        &[
            "--note",
            "The owner prefers plain files",
            "decision",
            "accept",
            "D-1",
            "--by",
            "owner",
        ],
        0,
    );
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "planned"]);

    // Touching a tracked file leaves the index stale; brief must not refresh it.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    fs::write(root.join("README.md"), "Fixture\n").unwrap();
    let index = || fs::read(root.join(".git/index")).unwrap();
    let before = (index(), git(root, &["rev-parse", "HEAD"]));
    let brief = call(root, &["brief"], 0);
    assert!(
        before == (index(), git(root, &["rev-parse", "HEAD"])),
        "brief changed .git"
    );
    assert_eq!(brief["where"]["uncommitted_files"], 0);
    assert_eq!(brief["next"]["step"], "dispatch");
    assert_eq!(brief["next"]["story"], "S-1");
    let awaiting: Vec<_> = brief["awaiting_acceptance"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        awaiting,
        vec!["D-2"],
        "drafts without content are not waiting on anyone"
    );
    assert_eq!(brief["recent_decisions"][0]["id"], "D-1");
    assert_eq!(
        brief["recent_decisions"][0]["note"],
        "The owner prefers plain files"
    );
    assert_eq!(brief["where"]["stories"]["pending"], 1);

    call(
        root,
        &[
            "dispatch", "start", "--story", "S-1", "--base", "HEAD", "--owner", "builder",
        ],
        0,
    );
    let brief = call(root, &["brief"], 0);
    assert_eq!(brief["next"]["step"], "resume");
    assert_eq!(brief["next"]["story"], "S-1");

    // Brief reports what aep check reports, including specification problems.
    fs::write(root.join(delta), "corrupt\n").unwrap();
    call(root, &["check"], 1);
    assert_eq!(call(root, &["brief"], 0)["where"]["check"]["pass"], false);

    let out = Command::new(env!("CARGO_BIN_EXE_aep"))
        .arg("--root")
        .arg(root)
        .arg("brief")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    for section in [
        "Where it stands:",
        "Awaiting acceptance:",
        "Next step:",
        "Recent decisions:",
    ] {
        assert!(text.contains(section), "{text}");
    }
}
