use crate::{
    cli::{self, Cli},
    commands::{Outcome, input, record_json, save, subject},
};
use aep_core::{Error, Kind, Record, Result, digest, now, path_overlap, unique_id};
use aep_store::{Snapshot, Store, contained, git};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

static INTERRUPTED: AtomicBool = AtomicBool::new(false);
pub fn install_interrupt_handler() {
    let _ = ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::SeqCst));
}
#[derive(Debug, Serialize)]
pub struct ProcessResult {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub truncated: bool,
    pub timed_out: bool,
    pub cancelled: bool,
}
fn drain(mut reader: impl Read, limit: usize) -> (String, bool) {
    let mut output = vec![];
    let mut chunk = [0; 8192];
    let mut truncated = false;
    loop {
        match reader.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let keep = n.min(limit - output.len());
                output.extend_from_slice(&chunk[..keep]);
                truncated |= keep < n;
            }
        }
    }
    (String::from_utf8_lossy(&output).into_owned(), truncated)
}
fn terminate_group(child: &mut std::process::Child) {
    #[cfg(unix)]
    unsafe {
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    let _ = child.kill();
}
pub fn execute(argv: &[String], cwd: &Path, seconds: u64) -> Result<ProcessResult> {
    execute_with(argv, cwd, seconds, &[])
}
pub fn execute_with(
    argv: &[String],
    cwd: &Path,
    seconds: u64,
    env: &[(&str, &str)],
) -> Result<ProcessResult> {
    execute_limited(argv, cwd, seconds, env, 65536)
}
/// Like [`execute_with`], keeping up to `limit` bytes of each output stream.
pub fn execute_limited(
    argv: &[String],
    cwd: &Path,
    seconds: u64,
    env: &[(&str, &str)],
    limit: usize,
) -> Result<ProcessResult> {
    if argv.is_empty() || seconds == 0 {
        return Err(Error::input("Command and positive timeout are required"));
    }
    let mut cmd = Command::new(&argv[0]);
    cmd.envs(env.iter().copied());
    cmd.args(&argv[1..])
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd.spawn()?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let out = std::thread::spawn(move || drain(stdout, limit));
    let err = std::thread::spawn(move || drain(stderr, limit));
    let start = Instant::now();
    let mut timed_out = false;
    let mut cancelled = false;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        cancelled = INTERRUPTED.load(Ordering::SeqCst);
        timed_out = start.elapsed() >= Duration::from_secs(seconds);
        if cancelled || timed_out {
            terminate_group(&mut child);
            break child.wait()?;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // A check owns its subprocess group, including descendants holding output pipes.
    #[cfg(unix)]
    unsafe {
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    let (stdout, ot) = out
        .join()
        .map_err(|_| Error::new("process", "stdout reader failed", 6))?;
    let (stderr, et) = err
        .join()
        .map_err(|_| Error::new("process", "stderr reader failed", 6))?;
    Ok(ProcessResult {
        code: status.code(),
        stdout,
        stderr,
        truncated: ot || et,
        timed_out,
        cancelled,
    })
}
fn run_git(root: &Path, args: &[&str]) -> Result<String> {
    git(root, args)
}
pub fn active_attempt(snap: &Snapshot, story: &str) -> Result<Record> {
    let matches: Vec<_> = snap
        .records
        .iter()
        .filter(|r| {
            r.kind == Kind::Attempt
                && r.refs.contains(&story.into())
                && ["prepared", "running", "review"].contains(&r.status.as_str())
        })
        .collect();
    if matches.len() != 1 {
        return Err(Error::blocked(format!(
            "Expected one active attempt for {story}; found {}",
            matches.len()
        )));
    }
    Ok(matches[0].clone())
}
fn verification_attempt(snap: &Snapshot, story: &Record) -> Result<Record> {
    if ["integrated", "released"].contains(&story.status.as_str()) {
        let receipt = snap.get(
            story
                .text("delivery")
                .ok_or_else(|| Error::blocked("Missing delivery"))?,
        )?;
        subject(
            snap,
            receipt
                .text("attempt")
                .ok_or_else(|| Error::blocked("Delivery has no attempt"))?,
            Kind::Attempt,
        )
    } else {
        active_attempt(snap, &story.id)
    }
}
/// A native story may be recorded as integrated outside AEP only while it is
/// planned work with an accepted contract and no AEP attempt or delivery.
fn native_outside_claim(snap: &Snapshot, story: &Record) -> Result<()> {
    if !["pending", "ready"].contains(&story.status.as_str()) {
        return Err(Error::blocked(format!(
            "--outside-aep records a pending story; {} is {}{}",
            story.id,
            story.status,
            if story.status == "imported" {
                " (reconcile an imported claim without --outside-aep)"
            } else {
                ""
            }
        )));
    }
    if story.text("delivery").is_some() {
        return Err(Error::blocked(format!(
            "{} already has a delivery",
            story.id
        )));
    }
    if let Some(a) = snap.records.iter().find(|r| {
        r.kind == Kind::Attempt
            && r.refs.first() == Some(&story.id)
            && ["prepared", "running", "review"].contains(&r.status.as_str())
    }) {
        return Err(Error::blocked(format!(
            "{} has an active attempt {}; deliver it or end it with aep attempt recover --cancel",
            story.id, a.id
        )));
    }
    if story.change_ids().is_empty() {
        return Err(Error::blocked("An accepted change contract is required"));
    }
    for id in story.change_ids() {
        let change = snap.get(id)?;
        if !["accepted", "published", "closed"].contains(&change.status.as_str()) {
            return Err(Error::blocked(format!("Change {id} is not accepted")));
        }
    }
    if story.paths.is_empty() {
        return Err(Error::blocked(
            "The story needs explicit paths so the commit can be checked against them",
        ));
    }
    Ok(())
}
pub fn reconcile_import(
    args: &Cli,
    s: &Store,
    snap: &Snapshot,
    id: &str,
    commit: &str,
    by: &str,
    outside_aep: bool,
) -> Result<Outcome> {
    let mut story = subject(snap, id, Kind::Story)?;
    let prior_status = story.status.clone();
    if by.trim().is_empty() {
        return Err(Error::blocked(
            "Reconciliation needs --by naming the person who inspected the code",
        ));
    }
    if outside_aep {
        native_outside_claim(snap, &story)?;
    } else if story.status != "imported"
        || ![Some("completed"), Some("done")].contains(&story.text("legacy_status"))
    {
        let hint = if ["pending", "ready"].contains(&story.status.as_str()) {
            "; for a native story that was integrated outside AEP, inspect the code and pass --outside-aep"
        } else {
            ""
        };
        return Err(Error::blocked(format!(
            "Reconciliation requires an imported completion claim and attribution after inspecting the code{hint}"
        )));
    }
    let head = git(
        &s.root,
        &["rev-parse", "--verify", &format!("{commit}^{{commit}}")],
    )?;
    git(&s.root, &["merge-base", "--is-ancestor", &head, "HEAD"]).map_err(|_| {
        Error::blocked(if outside_aep {
            "The integration commit must be present in the current Git history"
        } else {
            "Imported integration must be present in the current Git history"
        })
    })?;
    if outside_aep {
        let mut log = vec!["log", "-1", "--format=%H", head.as_str(), "--"];
        log.extend(story.paths.iter().map(String::as_str));
        if git(&s.root, &log)?.is_empty() {
            return Err(Error::blocked(format!(
                "No commit up to {head} changes the story's paths; check the story ID and commit"
            )));
        }
    }
    let mut attempt = Record::new(
        Kind::Attempt,
        &unique_id("import-attempt"),
        "Imported implementation inspection",
    );
    attempt.status = "done".into();
    attempt.refs = vec![id.into()];
    attempt.owner = Some(by.into());
    let branch = format!("aep/import-{}", attempt.id);
    attempt.set("base", head.clone());
    attempt.set("branch", branch.clone());
    let mut receipt = Record::new(
        Kind::Delivery,
        &unique_id("import-delivery"),
        "Inspected legacy integration",
    );
    receipt.status = "integrated".into();
    receipt.refs = vec![id.into()];
    receipt.set("attempt", attempt.id.clone());
    receipt.set("head", head.clone());
    receipt.set("integration_head", head.clone());
    receipt.set("evidence_class", "attributed_git_inspection");
    receipt.set("inspected_by", by.to_string());
    if outside_aep {
        receipt.set("claim_origin", "outside_aep");
        receipt.set("prior_status", prior_status);
        attempt.title = "Integration outside AEP inspection".into();
        receipt.title = "Inspected integration outside AEP".into();
    }
    story.status = "integrated".into();
    story.set("delivery", receipt.id.clone());
    // The worktree is created when the work needs one: `aep worktree create`,
    // or `aep verify run` for this story.
    save(
        s,
        snap,
        vec![attempt, receipt, story],
        BTreeMap::new(),
        args.dry_run,
    )
}
/// Git's worktree inventory for the store's repository: each checkout and the
/// branch it has checked out, if any.
pub fn worktree_branches(root: &Path) -> Vec<(PathBuf, Option<String>)> {
    let mut out = vec![];
    let Ok(list) = git(root, &["worktree", "list", "--porcelain"]) else {
        return out;
    };
    for entry in list.split("\n\n") {
        let mut path = None;
        let mut branch = None;
        for line in entry.lines() {
            if let Some(p) = line.strip_prefix("worktree ") {
                path = Some(PathBuf::from(p));
            } else if let Some(b) = line.strip_prefix("branch refs/heads/") {
                branch = Some(b.to_string());
            }
        }
        if let Some(path) = path {
            out.push((path, branch));
        }
    }
    out
}
/// Where an attempt's worktree is in this clone. Records name the attempt's
/// branch, not a machine-local path, so the checkout that has that branch is the
/// worktree. A path stored by 5.0.x (absolute, or relative to the store root) is
/// used only when no checkout has the branch.
pub fn locate_worktree(s: &Store, attempt: &Record) -> Result<Option<PathBuf>> {
    let branch = attempt
        .text("branch")
        .ok_or_else(|| Error::input("Attempt has no branch"))?;
    if let Some((path, _)) = worktree_branches(&s.root)
        .into_iter()
        .find(|(_, b)| b.as_deref() == Some(branch))
    {
        return Ok(Some(path));
    }
    Ok(attempt
        .text("worktree")
        .map(|stored| {
            let path = PathBuf::from(stored);
            if path.is_absolute() {
                path
            } else {
                s.root.join(path)
            }
        })
        .filter(|path| path.exists()))
}
fn no_worktree(attempt: &Record) -> Error {
    Error::blocked(format!(
        "No worktree in this clone has branch {} checked out; create it with `aep worktree create --attempt {}`",
        attempt.text("branch").unwrap_or("?"),
        attempt.id
    ))
}
pub fn attempt_path(s: &Store, attempt: &Record) -> Result<PathBuf> {
    let path = locate_worktree(s, attempt)?.ok_or_else(|| no_worktree(attempt))?;
    let canonical = std::fs::canonicalize(&path)
        .map_err(|_| Error::blocked("Attempt worktree is unavailable"))?;
    let actual = aep_store::repository(&canonical)?;
    if actual != canonical || canonical == s.root {
        return Err(Error::blocked(
            "Attempt is not isolated at the recorded worktree root",
        ));
    }
    let common = git(
        &canonical,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?;
    if common
        != git(
            &s.root,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )?
    {
        return Err(Error::blocked("Attempt belongs to another repository"));
    }
    let branch = git(&canonical, &["branch", "--show-current"])?;
    if Some(branch.as_str()) != attempt.text("branch") {
        return Err(Error::blocked("Attempt branch changed"));
    }
    let base = attempt
        .text("base")
        .ok_or_else(|| Error::input("Attempt has no base"))?;
    git(&canonical, &["merge-base", "--is-ancestor", base, "HEAD"])
        .map_err(|_| Error::blocked("Attempt no longer contains its base"))?;
    Ok(canonical)
}
/// Create the attempt's worktree when this clone has none, at `path` or under
/// `.aep/worktrees/<attempt>`. An existing branch is checked out as it is. A new
/// branch starts at the recorded base only for work that has nothing on it yet:
/// a prepared attempt, or the inspection attempt that `aep story reconcile`
/// records at the inspected commit. Returns the worktree and whether it was
/// created; records are not changed.
pub fn create_worktree(
    s: &Store,
    attempt: &Record,
    path: Option<&Path>,
    dry_run: bool,
) -> Result<(PathBuf, bool)> {
    if locate_worktree(s, attempt)?.is_some() {
        return Ok((attempt_path(s, attempt)?, false));
    }
    if ["failed", "cancelled"].contains(&attempt.status.as_str()) {
        return Err(Error::blocked(format!(
            "Attempt {} is {}; it has no work to check out",
            attempt.id, attempt.status
        )));
    }
    let branch = attempt
        .text("branch")
        .ok_or_else(|| Error::input("Attempt has no branch"))?;
    let base = attempt
        .text("base")
        .ok_or_else(|| Error::input("Attempt has no base"))?;
    let target = path
        .map(Path::to_path_buf)
        .unwrap_or_else(|| s.root.join(".aep/worktrees").join(&attempt.id));
    let target = if target.is_absolute() {
        target
    } else {
        s.root.join(target)
    };
    let target = aep_store::destination(&target)?;
    if target.exists() {
        return Err(Error::conflict("Worktree destination already exists"));
    }
    let exists = git(
        &s.root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )
    .is_ok();
    if !exists && !(attempt.status == "prepared" || branch.starts_with("aep/import-")) {
        return Err(Error::blocked(format!(
            "Branch {branch} is not in this clone; fetch it (git fetch <remote> {branch}:{branch}) before creating the worktree for attempt {}",
            attempt.id
        )));
    }
    if dry_run {
        return Ok((target, true));
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let location = target.to_string_lossy().to_string();
    if exists {
        run_git(&s.root, &["worktree", "add", &location, branch])?;
    } else {
        run_git(&s.root, &["worktree", "add", "-b", branch, &location, base])?;
    }
    Ok((attempt_path(s, attempt)?, true))
}
/// What a host needs to start an agent on the attempt.
fn launch_request(s: &Store, attempt: &Record, worktree: &Path) -> Value {
    json!({"cwd":worktree,"store":s.root,"prompt":format!("Read AGENTS.md and aep --skill implement. Implement story {} in this worktree. Use aep --root {} for shared records. Record actual checks and results.",attempt.refs.first().map(String::as_str).unwrap_or_default(),s.root.display())})
}
fn changed_paths(path: &Path, base: &str, head: &str) -> Result<Vec<String>> {
    Ok(git(
        path,
        &[
            "-c",
            "core.quotePath=false",
            "diff",
            "--name-only",
            base,
            head,
            "--",
        ],
    )?
    .lines()
    .map(String::from)
    .collect())
}
fn ensure_clean_code(path: &Path) -> Result<()> {
    if !git(path, &["status", "--porcelain"])?.is_empty() {
        return Err(Error::blocked(
            "Commit the implementation before recording revision-bound evidence",
        ));
    }
    Ok(())
}
// This identifies the executing artifact, including distinct builds of one preview
// version. It is provenance, not an input that invalidates every check on rebuild.
pub fn producer() -> Result<Value> {
    static IDENTITY: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    if let Some(value) = IDENTITY.get() {
        return Ok(value.clone());
    }
    let executable = std::env::current_exe()?;
    let value = json!({"cli_version": aep_core::VERSION,
        "binary_sha256": digest(std::fs::read(executable)?)});
    let _ = IDENTITY.set(value.clone());
    Ok(value)
}
#[derive(Debug, Serialize)]
pub struct VerificationPlan {
    pub producer: Value,
    pub story: String,
    pub attempt: String,
    pub head: String,
    pub fingerprint: String,
    pub risk: String,
    pub independent_review: bool,
    pub checks: Vec<String>,
    pub paths: Vec<String>,
}
// Accepted follow-up decisions can point to immutable records. Reverse only this
// context edge, retaining superseded anchors and their successors: execution receipts and retrospective lessons must not recursively
// become new verification inputs just by referring to a story.
pub fn referring_decisions(snap: &Snapshot, id: &str) -> Vec<String> {
    snap.records
        .iter()
        .filter(|r| {
            r.kind == Kind::Decision
                && ["accepted", "superseded"].contains(&r.status.as_str())
                && r.refs.iter().any(|r| r == id)
        })
        .map(|r| r.id.clone())
        .collect()
}
/// Records reachable only through edges that point at `id`: members whose
/// `layer`/`wave` field names a container, and lessons or releases whose
/// `refs` select the record. Verification inputs are unaffected; this widens
/// `aep context` so a container, story or change also shows what refers to it.
pub fn incoming_context(snap: &Snapshot, id: &str) -> Vec<String> {
    snap.records
        .iter()
        .filter(|r| {
            r.id != id
                && (r.layer.as_deref() == Some(id)
                    || r.wave.as_deref() == Some(id)
                    || (matches!(r.kind, Kind::Lesson | Kind::Release)
                        && r.refs.iter().any(|x| x == id)))
        })
        .map(|r| r.id.clone())
        .collect()
}
fn linked_context(s: &Store, snap: &Snapshot, story: &Record) -> Result<BTreeMap<String, String>> {
    let mut pending = story.refs.clone();
    pending.extend(referring_decisions(snap, &story.id));
    pending.extend(story.change_ids().into_iter().map(str::to_string));
    let mut seen = BTreeSet::new();
    let mut files = BTreeMap::new();
    while let Some(id) = pending.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let record = snap.get(&id)?;
        if !matches!(
            record.kind,
            Kind::Change | Kind::Decision | Kind::Roadmap | Kind::Rule | Kind::Lesson
        ) {
            continue;
        }
        pending.extend(record.refs.iter().cloned());
        pending.extend(referring_decisions(snap, &record.id));
        if record.kind != Kind::Change {
            let path = s.record_path(record.kind, &record.id)?;
            let content = snap
                .files
                .get(&path)
                .ok_or_else(|| Error::input("Linked context file is missing"))?;
            files.insert(path, digest(content));
        }
    }
    Ok(files)
}
pub fn verification_plan(s: &Store, snap: &Snapshot, story: &Record) -> Result<VerificationPlan> {
    let integrated = ["integrated", "released"].contains(&story.status.as_str());
    let (attempt, head) = if integrated {
        let receipt = subject(
            snap,
            story
                .text("delivery")
                .ok_or_else(|| Error::blocked("Missing integration receipt"))?,
            Kind::Delivery,
        )?;
        let attempt = subject(
            snap,
            receipt
                .text("attempt")
                .ok_or_else(|| Error::blocked("Delivery has no attempt"))?,
            Kind::Attempt,
        )?;
        if receipt.status != "integrated"
            || attempt.status != "done"
            || !receipt.refs.contains(&story.id)
        {
            return Err(Error::blocked(
                "Integration receipt does not complete this attempt",
            ));
        }
        if receipt.data.get("tree_verified") == Some(&Value::Bool(false)) {
            return Err(Error::blocked(
                "Integrated tree differs from or cannot be compared to the verified candidate; inspect and reopen the story for current validation",
            ));
        }
        let head = receipt
            .text("head")
            .ok_or_else(|| Error::blocked("Delivery has no verified head"))?
            .to_string();
        git(&s.root, &["cat-file", "-e", &format!("{head}^{{commit}}")])?;
        (attempt, head)
    } else {
        let attempt = active_attempt(snap, &story.id)?;
        let path = attempt_path(s, &attempt)?;
        ensure_clean_code(&path)?;
        let head = git(&path, &["rev-parse", "HEAD"])?;
        (attempt, head)
    };
    let paths = changed_paths(
        &s.root,
        attempt
            .text("base")
            .ok_or_else(|| Error::input("Attempt has no base"))?,
        &head,
    )?;
    for path in &paths {
        if !story.paths.iter().any(|scope| path_overlap(scope, path)) {
            // A candidate rebased onto newer integration work still measures its
            // scope from the old base until that move is recorded.
            let rebased = !integrated
                && git(&s.root, &["rev-parse", "HEAD"]).is_ok_and(|target| {
                    attempt.text("base") != Some(target.as_str())
                        && git(&s.root, &["merge-base", "--is-ancestor", &target, &head]).is_ok()
                });
            let hint = if rebased {
                format!(
                    "; the attempt contains newer integration work, so if it was rebased onto it, record the new base with aep attempt refresh-base {} (see aep attempt refresh-base --help)",
                    attempt.id
                )
            } else {
                String::new()
            };
            return Err(Error::blocked(format!(
                "Changed path is outside story scope: {path}{hint}"
            )));
        }
    }
    let changes: Vec<&Record> = story
        .change_ids()
        .into_iter()
        .map(|id| snap.get(id))
        .collect::<Result<_>>()?;
    let docs_only = !paths.is_empty()
        && paths
            .iter()
            .all(|p| p.ends_with(".md") || p.ends_with(".txt"));
    let sensitive = paths.iter().any(|p| {
        s.config
            .policy
            .protected_paths
            .iter()
            .any(|prefix| path_overlap(p, prefix))
    });
    let contract = changes.iter().any(|c| {
        c.data
            .get("specs")
            .and_then(Value::as_array)
            .is_some_and(|v| !v.is_empty())
    });
    let risk = if sensitive || story.risk == "deep" {
        "deep"
    } else if story.risk == "light" && docs_only && !contract {
        "light"
    } else {
        "standard"
    };
    let mut checks: BTreeSet<String> = story
        .required_checks
        .iter()
        .chain(&s.config.policy.required_checks)
        .cloned()
        .collect();
    for c in &s.config.checks {
        if c.required
            && (c.paths.is_empty()
                || c.paths
                    .iter()
                    .any(|prefix| paths.iter().any(|p| path_overlap(prefix, p))))
        {
            checks.insert(c.id.clone());
        }
    }
    for id in &checks {
        if !s.config.checks.iter().any(|c| &c.id == id) {
            return Err(Error::blocked(format!("Unknown check {id}")));
        }
    }
    let rules: BTreeMap<_, _> = snap
        .files
        .iter()
        .filter(|(p, _)| {
            p.starts_with(&format!("{}/", s.config.stores.rules))
                || [".aep/config.toml", "AGENTS.md", "CLAUDE.md"].contains(&p.as_str())
        })
        .collect();
    // Operational status, timestamps and delivery URLs do not change accepted intent.
    // Referenced contract bytes do: header-only hashes miss edited BDD scenarios.
    let mut story_contract = story.clone();
    story_contract.status.clear();
    story_contract.created_at = None;
    story_contract.updated_at = None;
    for key in ["delivery", "pr_url", "release_record"] {
        story_contract.data.remove(key);
    }
    let change_contracts: Vec<Record> = changes
        .iter()
        .map(|change| {
            let mut c = (*change).clone();
            c.status.clear();
            c.created_at = None;
            c.updated_at = None;
            for key in ["publication", "published_at", "publication_evidence"] {
                c.data.remove(key);
            }
            c
        })
        .collect();
    let contract_files: BTreeMap<_, _> = snap
        .files
        .iter()
        .filter(|(p, _)| {
            changes.iter().any(|c| {
                p.starts_with(&format!("{}/changes/{}/", s.config.stores.ledger, c.id))
                    && !p.ends_with("/change.yaml")
            })
        })
        .collect();
    let mut declared_contracts = BTreeMap::new();
    for change in &changes {
        for c in crate::spec::contracts(change)? {
            let bytes = snap
                .files
                .get(&c.path)
                .ok_or_else(|| Error::input("Delta must be in a configured context store"))?;
            declared_contracts.insert(c.path, digest(bytes));
        }
    }
    let fingerprint = digest(serde_json::to_vec(
        &json!({"head":head,"story":story_contract,"changes":change_contracts,"contracts":contract_files,"declared_contracts":declared_contracts,"linked_context":linked_context(s,snap,story)?,"rules":rules,"checks":s.config.checks,"risk":risk,"base":attempt.text("base")}),
    )?);
    Ok(VerificationPlan {
        producer: producer()?,
        story: story.id.clone(),
        attempt: attempt.id,
        head,
        fingerprint,
        risk: risk.into(),
        independent_review: s.config.policy.independent_review,
        checks: checks.into_iter().collect(),
        paths,
    })
}
pub fn verify(args: &Cli, s: &Store, snap: &Snapshot, command: &cli::Verify) -> Result<Outcome> {
    let (id, selected) = match command {
        cli::Verify::Plan { story } => (story, None),
        cli::Verify::Run { story, check } => (story, Some(check)),
    };
    let story = subject(snap, id, Kind::Story)?;
    let plan = verification_plan(s, snap, &story)?;
    if selected.is_none() || args.dry_run {
        return Ok(Outcome::ok(json!(plan)));
    }
    s.check_version()?;
    let selected = selected.unwrap();
    let ids = if selected.is_empty() {
        plan.checks.clone()
    } else {
        selected.clone()
    };
    if ids.is_empty() {
        return Err(Error::blocked(
            "No checks configured; define project checks before verification",
        ));
    }
    let attempt = verification_attempt(snap, &story)?;
    let path = create_worktree(s, &attempt, None, false)?.0;
    ensure_clean_code(&path)?;
    if git(&path, &["rev-parse", "HEAD"])? != plan.head {
        return Err(Error::blocked(
            "Validation worktree is not at the recorded verification head",
        ));
    }
    let mut receipts = vec![];
    let mut failed = false;
    for id in ids {
        let c = s
            .config
            .checks
            .iter()
            .find(|c| c.id == id)
            .ok_or_else(|| Error::input(format!("Unknown check {id}")))?;
        let cwd = contained(&path, &c.cwd)?;
        let mut r = Record::new(Kind::Evidence, &unique_id("check"), &format!("Check {id}"));
        r.refs = vec![story.id.clone(), attempt.id.clone()];
        r.set("check_id", id);
        r.set("head", plan.head.clone());
        r.set("fingerprint", plan.fingerprint.clone());
        r.set("producer", plan.producer.clone());
        r.set("environment", c.environment.clone());
        r.set("started_at", now());
        if !c.command.is_empty() {
            r.set("command", json!(c.command));
        }
        let missing: Vec<_> = c
            .env
            .iter()
            .filter(|key| std::env::var_os(key).is_none())
            .collect();
        if !missing.is_empty() {
            r.status = "blocked".into();
            r.set("missing_environment", json!(missing));
            failed = true;
        } else if let Some(policy) = &c.provenance {
            // Ask the CI service, not the candidate's worktree, whether this head passed.
            let candidate = crate::provenance::Candidate {
                story: &story.id,
                attempt: &attempt.id,
                check: &c.id,
                head: &plan.head,
                base: attempt.text("base").unwrap_or_default(),
                fingerprint: &plan.fingerprint,
            };
            let seen = crate::provenance::observe(s, policy, &candidate, c.timeout_seconds);
            r.status = seen.status.into();
            failed |= r.status != "pass";
            if let Some(provenance) = seen.provenance {
                r.set("provenance", provenance);
            }
            if let Some(reason) = seen.reason {
                r.set("provenance_error", reason);
            }
        } else {
            // The exact candidate, so a check that confirms an external result (a CI
            // job, a deployment) can bind it to this head rather than to a branch name.
            let candidate = [
                ("AEP_STORY", story.id.as_str()),
                ("AEP_ATTEMPT", attempt.id.as_str()),
                ("AEP_HEAD", plan.head.as_str()),
                ("AEP_FINGERPRINT", plan.fingerprint.as_str()),
                ("AEP_CHECK", c.id.as_str()),
            ];
            match execute_with(&c.command, &cwd, c.timeout_seconds, &candidate) {
                Ok(result) => {
                    r.status =
                        if result.code == Some(0) && !result.cancelled && !result.timed_out {
                            "pass"
                        } else {
                            "fail"
                        }
                        .into();
                    failed |= r.status != "pass";
                    r.set("result", json!(result));
                }
                Err(e) => {
                    r.status = "blocked".into();
                    r.set("execution_error", json!(e));
                    failed = true;
                }
            }
        }
        r.set("finished_at", now());
        receipts.push(r);
        if INTERRUPTED.load(Ordering::SeqCst) {
            break;
        }
    }
    // Check processes may have changed inputs. Preserve the evidence, but never certify drift.
    let fresh = s.snapshot().map_err(Error::changed)?;
    let current = verification_plan(s, &fresh, &subject(&fresh, &story.id, Kind::Story)?);
    let stale = current
        .as_ref()
        .map_or(true, |p| p.fingerprint != plan.fingerprint)
        || ensure_clean_code(&path).is_err()
        || git(&path, &["rev-parse", "HEAD"]).as_ref().ok() != Some(&plan.head);
    for r in &mut receipts {
        if stale {
            r.status = "stale".into();
            r.set("stale_reason", "Inputs changed during verification");
        }
    }
    let check_results = json!(receipts);
    let mut out = save(s, &fresh, receipts, BTreeMap::new(), false)?;
    out.data["check_results"] = check_results;
    if failed || stale {
        out.exit_code = 1;
    }
    Ok(out)
}
/// Design, configuration and rules an attempt's base must carry unchanged, so a
/// worker reading its worktree sees the contract the shared store verifies against.
fn required_design(s: &Store, snap: &Snapshot, story: &Record) -> Result<Vec<String>> {
    let mut required = vec![
        s.record_path(Kind::Story, &story.id)?,
        s.record_path(
            Kind::Change,
            story
                .change_ids()
                .first()
                .ok_or_else(|| Error::blocked("An accepted change contract is required"))?,
        )?,
        ".aep/config.toml".into(),
    ];
    required.extend(
        snap.files
            .keys()
            .filter(|p| p.starts_with(&format!("{}/", s.config.stores.rules)))
            .cloned(),
    );
    required.extend(linked_context(s, snap, story)?.into_keys());
    required.extend(
        ["AGENTS.md", "CLAUDE.md"]
            .into_iter()
            .filter(|p| snap.files.contains_key(*p))
            .map(str::to_string),
    );
    for id in story.change_ids() {
        required.extend(
            snap.files
                .keys()
                .filter(|p| p.starts_with(&format!("{}/changes/{id}/", s.config.stores.ledger)))
                .cloned(),
        );
        required.extend(
            crate::spec::contracts(snap.get(id)?)?
                .into_iter()
                .map(|c| c.path),
        );
        crate::spec::validate_change(s, snap, snap.get(id)?)?;
    }
    Ok(required)
}
pub fn dispatch(
    args: &Cli,
    s: &Store,
    snap: &Snapshot,
    command: &cli::Dispatch,
) -> Result<Outcome> {
    match command {
        cli::Dispatch::Plan { story } => {
            let records: Vec<_> = snap
                .records
                .iter()
                .filter(|r| r.kind == Kind::Story && story.as_ref().is_none_or(|id| *id == r.id))
                .map(|r| aep_core::readiness(r, &snap.records, &s.config))
                .collect();
            if story.is_some() && records.is_empty() {
                return Err(Error::input("Unknown story"));
            }
            Ok(Outcome::ok(
                json!({"revision":snap.revision,"stories":records}),
            ))
        }
        cli::Dispatch::Start {
            story,
            base,
            owner,
            worktree,
        } => {
            let mut story = subject(snap, story, Kind::Story)?;
            let ready = aep_core::readiness(&story, &snap.records, &s.config);
            if !ready.ready {
                return Err(Error::blocked(ready.reasons.join("; ")));
            }
            if owner.trim().is_empty() || story.paths.is_empty() {
                return Err(Error::blocked(
                    "Dispatch needs an owner and explicit write scope",
                ));
            }
            let base = git(
                &s.root,
                &["rev-parse", "--verify", &format!("{base}^{{commit}}")],
            )?;
            let required = required_design(s, snap, &story)?;
            for dependency in aep_core::dependency_records(&story, &snap.records)
                .into_iter()
                .filter(|r| r.kind == Kind::Story)
            {
                let dep = &dependency.id;
                let receipt = snap.get(dependency.text("delivery").ok_or_else(|| {
                    Error::blocked(format!("Dependency {dep} has no integration receipt"))
                })?)?;
                let head = receipt
                    .text("integration_head")
                    .ok_or_else(|| Error::blocked("Dependency integration revision is unknown"))?;
                git(&s.root, &["merge-base", "--is-ancestor", head, &base]).map_err(|_| {
                    Error::blocked(format!(
                        "Base does not contain dependency {dep} integration {head}"
                    ))
                })?;
            }
            for path in required {
                let committed = aep_store::git_bytes(&s.root, &["show", &format!("{base}:{path}")])
                    .map_err(|_| {
                        Error::blocked(format!(
                            "Required design/config is absent from base: {path}"
                        ))
                    })?;
                let current = std::fs::read_to_string(contained(&s.root, &path)?)?;
                if committed != current.as_bytes() {
                    return Err(Error::blocked(format!(
                        "Required design/config differs from committed base: {path}"
                    )));
                }
            }
            let id = unique_id("attempt");
            let branch = format!("aep/{}-{id}", story.id);
            // An explicit --worktree asks for the checkout now; otherwise it is
            // created when work starts (`aep worktree create`, or recording the
            // attempt as running).
            let path = match worktree {
                Some(path) => {
                    let path = if path.is_absolute() {
                        path.clone()
                    } else {
                        s.root.join(path)
                    };
                    let path = aep_store::destination(&path)?;
                    if path.exists() {
                        return Err(Error::conflict("Worktree destination already exists"));
                    }
                    Some(path)
                }
                None => None,
            };
            if args.dry_run {
                return Ok(Outcome::ok(
                    json!({"story":story.id,"base":base,"branch":branch,"worktree":path,"owner":owner}),
                ));
            }
            let mut attempt = Record::new(Kind::Attempt, &id, &format!("Implement {}", story.id));
            attempt.status = "prepared".into();
            attempt.refs = vec![story.id.clone()];
            attempt.owner = Some(owner.clone());
            attempt.set("base", base.clone());
            attempt.set("branch", branch.clone());
            attempt.set("guidance_digest", crate::guidance::bundle_digest());
            attempt.set("cli_version", aep_core::VERSION);
            story.status = "in_progress".into();
            save(
                s,
                snap,
                vec![attempt.clone(), story],
                BTreeMap::new(),
                false,
            )?;
            let Some(path) = path else {
                let mut out = Outcome::ok(
                    json!({"attempt":record_json(&attempt),"branch":branch,"worktree":null,"worker_started":false,
                        "next":format!("aep worktree create --attempt {id}"),
                        "detail":"Claim recorded. The worktree is created when work starts: run the next command, or record the attempt as running"}),
                );
                out.changed = true;
                return Ok(out);
            };
            let actual = create_worktree(s, &attempt, Some(&path), false)
                .map_err(Error::changed)?
                .0;
            let mut out = Outcome::ok(
                json!({"attempt":record_json(&attempt),"worktree":actual,"launch_request":launch_request(s,&attempt,&actual),"worker_started":false}),
            );
            out.changed = true;
            Ok(out)
        }
    }
}
pub fn worktree(
    args: &Cli,
    s: &Store,
    snap: &Snapshot,
    command: &cli::Worktree,
) -> Result<Outcome> {
    let attempt = match command {
        cli::Worktree::Inspect { attempt } => attempt,
        cli::Worktree::Create { attempt, path } => {
            let r = subject(snap, attempt, Kind::Attempt)?;
            if !args.dry_run {
                s.check_version()?;
            }
            let (worktree, created) = create_worktree(s, &r, path.as_deref(), args.dry_run)?;
            let mut out = Outcome::ok(
                json!({"attempt":r.id,"branch":r.text("branch"),"worktree":worktree,"created":created,"launch_request":launch_request(s,&r,&worktree)}),
            );
            out.changed = created && !args.dry_run;
            return Ok(out);
        }
    };
    let r = subject(snap, attempt, Kind::Attempt)?;
    let path = attempt_path(s, &r)?;
    Ok(Outcome::ok(
        json!({"attempt":r,"worktree":path,"head":git(&path,&["rev-parse","HEAD"])?,"changes":git(&path,&["status","--porcelain"])?}),
    ))
}
/// The story change that follows a failed or cancelled attempt: a story still
/// in progress returns to pending. Any other status (integrated, released,
/// cancelled, imported, ...) is kept, so ending a stale attempt never reopens
/// or overwrites finished work.
fn story_after_ended_attempt(snap: &Snapshot, attempt: &Record) -> Result<Vec<Record>> {
    let story_id = attempt
        .refs
        .first()
        .ok_or_else(|| Error::input("Attempt names no story"))?;
    let mut story = subject(snap, story_id, Kind::Story)?;
    if story.status != "in_progress" {
        return Ok(vec![]);
    }
    story.status = "pending".into();
    Ok(vec![story])
}
/// The accepted intent of a story or change record: lifecycle status, timestamps
/// and delivery/publication bookkeeping differ between a base and the shared
/// store without changing what was accepted.
fn contract_form(mut r: Record) -> Record {
    r.status.clear();
    r.created_at = None;
    r.updated_at = None;
    for key in [
        "delivery",
        "pr_url",
        "release_record",
        "publication",
        "published_at",
        "publication_evidence",
    ] {
        r.data.remove(key);
    }
    r
}
fn git_operation_in_progress(path: &Path) -> Result<Option<&'static str>> {
    for (marker, name) in [
        ("MERGE_HEAD", "merge"),
        ("CHERRY_PICK_HEAD", "cherry-pick"),
        ("REVERT_HEAD", "revert"),
        ("rebase-merge", "rebase"),
        ("rebase-apply", "rebase"),
    ] {
        let p = git(
            path,
            &["rev-parse", "--path-format=absolute", "--git-path", marker],
        )?;
        if Path::new(&p).exists() {
            return Ok(Some(name));
        }
    }
    Ok(None)
}
fn full_commit(root: &Path, value: &str, what: &str) -> Result<String> {
    let resolved = git(
        root,
        &["rev-parse", "--verify", &format!("{value}^{{commit}}")],
    )
    .map_err(|_| Error::blocked(format!("Unknown commit for {what}: {value}")))?;
    if resolved != value.to_ascii_lowercase() {
        return Err(Error::input(format!(
            "{what} must be the full commit ID {resolved}, not an abbreviation or ref"
        )));
    }
    Ok(resolved)
}
/// Paths changed between two commits, with both sides of a rename and every
/// deletion listed, so a scope check cannot miss the source of a move.
fn scope_paths(path: &Path, from: &str, to: &str) -> Result<Vec<String>> {
    let bytes = aep_store::git_bytes(
        path,
        &["diff", "--name-only", "--no-renames", "-z", from, to, "--"],
    )?;
    Ok(bytes
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .collect())
}
/// Refreshing records only the move; old evidence is bound to the old base and
/// head through the verification fingerprint and stays historical.
#[allow(clippy::too_many_arguments)]
fn refresh_base(
    args: &Cli,
    s: &Store,
    snap: &Snapshot,
    mut attempt: Record,
    target: &str,
    onto: &str,
    expect_head: &str,
    expect: &str,
) -> Result<Outcome> {
    if !["prepared", "running", "review"].contains(&attempt.status.as_str()) {
        return Err(Error::blocked(
            "Only an active attempt can refresh its base",
        ));
    }
    if attempt.revision() != expect {
        return Err(Error::conflict(
            "Attempt revision changed; inspect aep attempt status and plan again",
        ));
    }
    let story_id = attempt
        .refs
        .first()
        .ok_or_else(|| Error::input("Attempt names no story"))?
        .clone();
    let story = subject(snap, &story_id, Kind::Story)?;
    if story.status != "in_progress" || story.text("delivery").is_some() {
        return Err(Error::blocked(format!(
            "Story {story_id} is {}; only a candidate that is not yet integrated can refresh its base",
            story.status
        )));
    }
    if let Some(intent) = snap.records.iter().find(|r| {
        r.kind == Kind::Delivery
            && r.status == "prepared"
            && r.text("attempt") == Some(attempt.id.as_str())
    }) {
        return Err(Error::blocked(format!(
            "Delivery {} is unresolved; inspect aep deliver status --story {story_id} and reconcile it first",
            intent.id
        )));
    }
    let path = attempt_path(s, &attempt)?;
    if path == s.root {
        return Err(Error::blocked(
            "Run refresh-base from the integration checkout, not the attempt worktree",
        ));
    }
    if let Some(op) = git_operation_in_progress(&path)? {
        return Err(Error::blocked(format!(
            "Finish or abort the {op} in the attempt worktree before refreshing its base"
        )));
    }
    ensure_clean_code(&path)?;
    let head = git(&path, &["rev-parse", "HEAD"])?;
    if head != expect_head.to_ascii_lowercase() {
        return Err(Error::conflict(format!(
            "Attempt head is {head}, not the expected {expect_head}"
        )));
    }
    let new_base = full_commit(&s.root, onto, "--onto")?;
    // Authority: the new base must be the tip of the branch the candidate is
    // delivered to, never a branch the attempt owns.
    let attempt_branch = attempt.text("branch").unwrap_or_default().to_string();
    let local = format!("refs/heads/{target}");
    let remote = format!("refs/remotes/{target}");
    let target_ref = if git(&s.root, &["show-ref", "--verify", "--quiet", &local]).is_ok() {
        if target == attempt_branch || target.starts_with("aep/") {
            return Err(Error::blocked(
                "The target must be the integration branch, not an attempt branch",
            ));
        }
        let current =
            git(&s.root, &["symbolic-ref", "--quiet", "--short", "HEAD"]).map_err(|_| {
                Error::blocked("The integration checkout is detached; check out the target branch")
            })?;
        if current != target {
            return Err(Error::blocked(format!(
                "The integration checkout is on {current}, not the target {target}"
            )));
        }
        ensure_clean_integration(s)?;
        local
    } else if git(&s.root, &["show-ref", "--verify", "--quiet", &remote]).is_ok() {
        remote
    } else {
        return Err(Error::blocked(format!(
            "Unknown target branch {target}; name the local integration branch or a remote-tracking branch such as origin/main"
        )));
    };
    let tip = git(&s.root, &["rev-parse", &target_ref])?;
    if tip != new_base {
        return Err(Error::conflict(format!(
            "Target {target} is at {tip}, not {new_base}; rebase onto its current tip and plan again"
        )));
    }
    let old_base = attempt
        .text("base")
        .ok_or_else(|| Error::input("Attempt has no base"))?
        .to_string();
    git(&s.root, &["merge-base", "--is-ancestor", &old_base, &new_base]).map_err(|_| {
        Error::blocked(format!(
            "The new base {new_base} does not contain the attempt's base {old_base}; a refresh only moves forward along the target"
        ))
    })?;
    git(&s.root, &["merge-base", "--is-ancestor", &new_base, &head]).map_err(|_| {
        Error::blocked(format!(
            "The attempt head does not contain {new_base}; rebase the attempt branch onto {target} first"
        ))
    })?;
    if git(&s.root, &["merge-base", "--is-ancestor", &head, &new_base]).is_ok() {
        return Err(Error::blocked(
            "The candidate is already contained in the target; nothing is left to deliver",
        ));
    }
    let paths = scope_paths(&s.root, &new_base, &head)?;
    let outside: Vec<&String> = paths
        .iter()
        .filter(|p| !story.paths.iter().any(|scope| path_overlap(scope, p)))
        .collect();
    if !outside.is_empty() {
        return Err(Error::blocked(format!(
            "After the rebase the candidate still changes paths outside story scope: {}; undo those edits in the attempt branch, or record the wider scope in a new story",
            outside
                .iter()
                .map(|p| p.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    let story_path = s.record_path(Kind::Story, &story.id)?;
    let change_paths: BTreeSet<String> = story
        .change_ids()
        .into_iter()
        .map(|id| s.record_path(Kind::Change, id))
        .collect::<Result<_>>()?;
    for required in required_design(s, snap, &story)? {
        let committed = aep_store::git_bytes(&s.root, &["show", &format!("{new_base}:{required}")])
            .map_err(|_| {
                Error::blocked(format!(
                    "Required design/config is absent from the new base: {required}"
                ))
            })?;
        let current = snap.files.get(&required).cloned().map_or_else(
            || std::fs::read_to_string(contained(&s.root, &required)?).map_err(Error::from),
            Ok,
        )?;
        let same = if required == story_path || change_paths.contains(&required) {
            let committed = String::from_utf8(committed)
                .map_err(|_| Error::input(format!("{required} is not UTF-8")))?;
            let before: Record = aep_store::parse_yaml(&committed)?;
            let after: Record = aep_store::parse_yaml(&current)?;
            serde_json::to_value(contract_form(before))?
                == serde_json::to_value(contract_form(after))?
        } else {
            committed == current.as_bytes()
        };
        if !same {
            return Err(Error::blocked(format!(
                "Required design/config differs between the new base and the shared store: {required}; commit the accepted contract to {target} (or restore it) and plan again"
            )));
        }
    }
    let mut history = attempt
        .data
        .get("base_refreshes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    history.push(json!({"from":old_base,"to":new_base,"head":head,"target":target_ref,"at":now()}));
    if attempt.text("dispatch_base").is_none() {
        attempt.set("dispatch_base", old_base.clone());
    }
    attempt.set("base", new_base.clone());
    attempt.set("base_refreshes", json!(history));
    let refresh = json!({"attempt":attempt.id,"story":story.id,"previous_base":old_base,
        "base":new_base,"head":head,"target":target_ref,"paths":paths,
        "next_action":format!("Run aep verify plan --story {} and aep verify run --story {}, complete any required review, then deliver; old checks and reviews belong to the previous base", story.id, story.id)});
    if old_base == new_base {
        let mut out = Outcome::ok(refresh);
        out.data["unchanged"] = json!(true);
        return Ok(out);
    }
    let mut out = save(s, snap, vec![attempt], BTreeMap::new(), args.dry_run)?;
    out.data["refresh"] = refresh;
    Ok(out)
}
/// Fields in which AEP 5.0.x stored machine-local paths on attempts.
const LOCAL_PATH_FIELDS: [&str; 2] = ["worktree", "store"];
/// Drop the machine-local paths that 5.0.x wrote into attempt records, in one
/// transaction. Worktrees are then found by branch. Evidence output and Git
/// history are left as they were recorded.
fn clear_paths(args: &Cli, s: &Store, snap: &Snapshot) -> Result<Outcome> {
    let mut updates = vec![];
    let mut cleared = vec![];
    for r in snap.records.iter().filter(|r| r.kind == Kind::Attempt) {
        let fields: Vec<&str> = LOCAL_PATH_FIELDS
            .into_iter()
            .filter(|f| r.data.contains_key(*f))
            .collect();
        if fields.is_empty() {
            continue;
        }
        let mut updated = r.clone();
        for f in &fields {
            updated.data.remove(*f);
        }
        cleared.push(json!({"attempt":r.id,"status":r.status,"removed":fields}));
        updates.push(updated);
    }
    if updates.is_empty() {
        let mut out = Outcome::ok(json!({"cleared":[],"unchanged":true}));
        out.data["detail"] = json!("No attempt record stores a local path");
        return Ok(out);
    }
    let mut out = save(s, snap, updates, BTreeMap::new(), args.dry_run)?;
    out.data["cleared"] = json!(cleared);
    Ok(out)
}
pub fn attempt(args: &Cli, s: &Store, snap: &Snapshot, command: &cli::Attempt) -> Result<Outcome> {
    let id = match command {
        cli::Attempt::Status { id }
        | cli::Attempt::Record { id, .. }
        | cli::Attempt::Recover { id, .. }
        | cli::Attempt::RefreshBase { id, .. } => id,
        cli::Attempt::ClearPaths => return clear_paths(args, s, snap),
    };
    let mut r = subject(snap, id, Kind::Attempt)?;
    match command {
        cli::Attempt::RefreshBase {
            target,
            onto,
            expect_head,
            expect,
            ..
        } => refresh_base(args, s, snap, r, target, onto, expect_head, expect),
        cli::Attempt::ClearPaths => unreachable!("handled above"),
        cli::Attempt::Status { .. } => Ok(Outcome::ok(record_json(&r))),
        cli::Attempt::Record { status, .. } => {
            if !["prepared", "running", "review"].contains(&r.status.as_str()) {
                return Err(Error::blocked("Attempt is terminal"));
            }
            match status {
                // Starting work needs the checkout; create it if this clone has none.
                cli::AttemptStatus::Running | cli::AttemptStatus::Review => {
                    create_worktree(s, &r, None, args.dry_run)?;
                }
                cli::AttemptStatus::Failed | cli::AttemptStatus::Cancelled => {
                    if locate_worktree(s, &r)?.is_some() {
                        attempt_path(s, &r)?;
                    }
                }
            }
            r.status = match status {
                cli::AttemptStatus::Running => "running",
                cli::AttemptStatus::Review => "review",
                cli::AttemptStatus::Failed => "failed",
                cli::AttemptStatus::Cancelled => "cancelled",
            }
            .into();
            let mut updates = vec![r.clone()];
            if matches!(
                status,
                cli::AttemptStatus::Failed | cli::AttemptStatus::Cancelled
            ) {
                updates.extend(story_after_ended_attempt(snap, &r)?);
            }
            save(s, snap, updates, BTreeMap::new(), args.dry_run)
        }
        cli::Attempt::Recover { cancel, .. } => {
            if *cancel {
                if !["prepared", "running", "review"].contains(&r.status.as_str()) {
                    return Err(Error::blocked("Only an active attempt can be cancelled"));
                }
                r.status = "cancelled".into();
                let mut updates = story_after_ended_attempt(snap, &r)?;
                updates.insert(0, r);
                save(s, snap, updates, BTreeMap::new(), args.dry_run)
            } else {
                let path = attempt_path(s, &r)?;
                Ok(Outcome::ok(
                    json!({"attempt":r,"worktree":path,"worker_liveness":"unknown; reconcile through the host before relaunching"}),
                ))
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Finding {
    severity: String,
    description: String,
    #[serde(default)]
    resolved: bool,
    #[serde(default)]
    evidence: Vec<String>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewInput {
    request: String,
    reviewer: String,
    head: String,
    fingerprint: String,
    findings: Vec<Finding>,
    #[serde(default)]
    attestation: bool,
}
fn latest_completed_review<'a>(snap: &'a Snapshot, story: &str) -> Option<&'a Record> {
    snap.records
        .iter()
        .filter(|r| {
            r.kind == Kind::Review
                && r.refs.iter().any(|id| id == story)
                && ["blocking", "material", "pass", "pass_with_notes"].contains(&r.status.as_str())
        })
        .max_by_key(|r| (&r.created_at, &r.id))
}
fn unresolved_findings(review: &Record) -> Vec<Value> {
    review
        .data
        .get("findings")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|finding| {
            matches!(finding["severity"].as_str(), Some("blocking" | "material"))
                && finding["resolved"] != true
        })
        .cloned()
        .collect()
}
pub fn review(args: &Cli, s: &Store, snap: &Snapshot, command: &cli::Review) -> Result<Outcome> {
    match command {
        cli::Review::Request { story } => {
            let story = subject(snap, story, Kind::Story)?;
            let plan = verification_plan(s, snap, &story)?;
            let attempt = verification_attempt(snap, &story)?;
            let prior: Vec<_> = snap
                .records
                .iter()
                .filter(|r| r.kind == Kind::Review && r.refs.contains(&attempt.id))
                .collect();
            if prior.iter().any(|r| {
                r.status == "requested" && r.text("fingerprint") == Some(plan.fingerprint.as_str())
            }) {
                return Err(Error::blocked(
                    "A review is already requested for this candidate",
                ));
            }
            let mut r = Record::new(
                Kind::Review,
                &unique_id("review"),
                &format!("Review {}", story.id),
            );
            r.status = "requested".into();
            r.refs = vec![story.id.clone(), attempt.id.clone()];
            r.set("head", plan.head.clone());
            r.set("fingerprint", plan.fingerprint.clone());
            r.set("producer", plan.producer.clone());
            r.set("builder", attempt.owner.clone().unwrap_or_default());
            r.set("round", json!(prior.len() + 1));
            let carried = latest_completed_review(snap, &story.id)
                .map(unresolved_findings)
                .unwrap_or_default();
            r.set("required_findings", json!(carried));
            let mut updates: Vec<Record> = prior
                .into_iter()
                .filter(|review| review.status == "requested")
                .map(|review| {
                    let mut review = review.clone();
                    review.status = "superseded".into();
                    review.set("superseded_by", r.id.clone());
                    review
                })
                .collect();
            updates.push(r.clone());
            let mut out = save(s, snap, updates, BTreeMap::new(), args.dry_run)?;
            out.data["request"] = json!({"record":r,"contracts":story.change_ids(),"scope":story.paths,"checks":plan,"response":{"request":r.id,"reviewer":"independent-reviewer","head":r.text("head"),"fingerprint":r.text("fingerprint"),"findings":[]},"instructions":"Review accepted intent, actual diff, applicable rules, and check evidence. Classify concrete findings as blocking, material, or polish. Attribute the result to the reviewer; do not infer pass from the builder's summary."});
            Ok(out)
        }
        cli::Review::Record(file) => {
            let response: ReviewInput = input(&file.file)?;
            let mut r = subject(snap, &response.request, Kind::Review)?;
            let story = r
                .refs
                .iter()
                .filter_map(|id| snap.get(id).ok())
                .find(|r| r.kind == Kind::Story)
                .ok_or_else(|| Error::input("Review has no story"))?;
            let plan = verification_plan(s, snap, story)?;
            if response.reviewer.trim().is_empty()
                || response.head != plan.head
                || response.fingerprint != plan.fingerprint
            {
                return Err(Error::blocked(
                    "Review attribution or current revision/fingerprint does not match",
                ));
            }
            if response.attestation {
                let old: Vec<Finding> =
                    serde_json::from_value(r.data.get("findings").cloned().unwrap_or(json!([])))?;
                if !["material", "blocking"].contains(&r.status.as_str())
                    || (r.status == "blocking" && plan.independent_review)
                    || !r.refs.contains(&plan.attempt)
                    || latest_completed_review(snap, &story.id).map(|latest| &latest.id)
                        != Some(&r.id)
                    || r.text("builder") != Some(response.reviewer.as_str())
                    || old.len() != response.findings.len()
                {
                    return Err(Error::blocked(
                        "Fix attestation must preserve the latest review findings and come from the builder; required independent blocking review cannot be self-attested",
                    ));
                }
                for (before, after) in old.iter().zip(&response.findings) {
                    if before.severity != after.severity || before.description != after.description
                    {
                        return Err(Error::input("Attestation cannot rewrite the review"));
                    }
                }
                r.set("reviewed_head", r.text("head").unwrap_or("").to_string());
                r.set("fix_attestation_by", response.reviewer.clone());
            } else {
                if r.status != "requested"
                    || !r.refs.contains(&plan.attempt)
                    || r.text("builder") == Some(response.reviewer.as_str())
                    || r.text("head") != Some(response.head.as_str())
                    || r.text("fingerprint") != Some(response.fingerprint.as_str())
                {
                    return Err(Error::blocked(
                        "Expected an independent response to the current requested review",
                    ));
                }
                r.set("reviewer", response.reviewer.clone());
                r.set("attribution_class", "host_reported");
            }
            let mut required: Vec<Finding> = serde_json::from_value(
                r.data
                    .get("required_findings")
                    .cloned()
                    .unwrap_or(json!([])),
            )?;
            // A candidate can return to an earlier revision while another request
            // is open. Findings recorded since this request are still obligations.
            if let Some(latest) = latest_completed_review(snap, &story.id) {
                required.extend(serde_json::from_value::<Vec<Finding>>(json!(
                    unresolved_findings(latest)
                ))?);
            }
            for prior in required {
                if !response
                    .findings
                    .iter()
                    .any(|f| f.severity == prior.severity && f.description == prior.description)
                {
                    return Err(Error::blocked(
                        "Review must explicitly retain each unresolved prior blocking or material finding",
                    ));
                }
            }
            for finding in &response.findings {
                if !["blocking", "material", "polish"].contains(&finding.severity.as_str())
                    || finding.description.trim().is_empty()
                {
                    return Err(Error::input("Invalid review finding"));
                }
                if finding.resolved
                    && finding.severity != "polish"
                    && (finding.evidence.is_empty()
                        || !finding.evidence.iter().all(|id| {
                            snap.get(id).is_ok_and(|e| {
                                e.kind == Kind::Evidence
                                    && e.status == "pass"
                                    && e.text("fingerprint") == Some(plan.fingerprint.as_str())
                            })
                        }))
                {
                    return Err(Error::blocked(
                        "Resolved findings require current passing evidence",
                    ));
                }
            }
            r.status = if response
                .findings
                .iter()
                .any(|f| f.severity == "blocking" && !f.resolved)
            {
                "blocking"
            } else if response
                .findings
                .iter()
                .any(|f| f.severity == "material" && !f.resolved)
            {
                "material"
            } else if response.attestation {
                "pass_with_notes"
            } else {
                "pass"
            }
            .into();
            r.set("head", response.head);
            r.set("fingerprint", response.fingerprint);
            r.set("response_producer", producer()?);
            r.set("findings", json!(response.findings));
            save(s, snap, vec![r], BTreeMap::new(), args.dry_run)
        }
    }
}
/// Evidence counts only with CI provenance when its check asks a CI service, or
/// when policy requires provenance for its environment.
fn provenance_ok(s: &Store, r: &Record) -> bool {
    let check = r.text("check_id");
    let needed = s
        .config
        .checks
        .iter()
        .any(|c| Some(c.id.as_str()) == check && c.provenance.is_some())
        || r.text("environment").is_some_and(|env| {
            s.config
                .policy
                .require_provenance_for
                .iter()
                .any(|e| e == env)
        });
    !needed || r.data.get("provenance").is_some_and(Value::is_object)
}
/// Asks the CI service again about one evidence record.
pub fn verify_evidence(s: &Store, snap: &Snapshot, id: &str) -> Result<Outcome> {
    let evidence = subject(snap, id, Kind::Evidence)?;
    let base = evidence
        .refs
        .get(1)
        .and_then(|a| snap.get(a).ok())
        .and_then(|a| a.text("base"))
        .unwrap_or_default()
        .to_string();
    let answer = crate::provenance::reverify(s, &evidence, &base)?;
    let verified = answer["status"] == "verified";
    let mut out = Outcome::ok(answer);
    if !verified {
        out.exit_code = 1;
    }
    Ok(out)
}
pub fn evidence_requirements(
    s: &Store,
    snap: &Snapshot,
    story: &Record,
) -> Result<(VerificationPlan, Vec<String>, Vec<String>)> {
    let plan = verification_plan(s, snap, story)?;
    let mut missing = vec![];
    let mut evidence = vec![];
    if plan.checks.is_empty() {
        missing.push("No required verification checks are configured".into());
    }
    for check in &plan.checks {
        let latest = snap
            .records
            .iter()
            .filter(|r| {
                r.kind == Kind::Evidence
                    && r.refs.contains(&story.id)
                    && r.text("check_id") == Some(check.as_str())
                    && r.text("fingerprint") == Some(plan.fingerprint.as_str())
            })
            .max_by(|a, b| a.created_at.cmp(&b.created_at).then(a.id.cmp(&b.id)));
        match latest {
            Some(r) if r.status == "pass" && provenance_ok(s, r) => evidence.push(r.id.clone()),
            Some(r) if r.status == "pass" => missing.push(format!(
                "Check {check} passed without CI provenance ({})",
                r.id
            )),
            _ => missing.push(format!("Missing current passing check {check}")),
        }
    }
    // Choosing review is optional by default; ignoring a concrete unresolved defect is not.
    // Keep findings across revision changes until a review or permitted evidence-backed
    // builder attestation records their resolution.
    if let Some(review) = latest_completed_review(snap, &story.id)
        && !unresolved_findings(review).is_empty()
    {
        missing.push(format!("Unresolved review findings in {}", review.id));
    }
    let latest_review = snap
        .records
        .iter()
        .filter(|r| {
            r.kind == Kind::Review
                && r.refs.contains(&plan.attempt)
                && r.text("fingerprint") == Some(plan.fingerprint.as_str())
        })
        .max_by_key(|r| {
            (
                r.data.get("round").and_then(Value::as_u64),
                &r.created_at,
                &r.id,
            )
        });
    if plan.independent_review {
        match latest_review {
            Some(r) if ["pass", "pass_with_notes"].contains(&r.status.as_str()) => {
                evidence.push(r.id.clone())
            }
            _ => missing.push("Missing current independent review".into()),
        }
    } else if let Some(review) = latest_review {
        match review.status.as_str() {
            "requested" => missing.push("Current requested review has no response".into()),
            "pass" | "pass_with_notes" => evidence.push(review.id.clone()),
            _ => {}
        }
    }
    Ok((plan, missing, evidence))
}
pub fn evaluate_gate(args: &Cli, s: &Store, snap: &Snapshot, id: &str) -> Result<Outcome> {
    let mut gate = subject(snap, id, Kind::Gate)?;
    let mut missing = vec![];
    let mut evidence = vec![];
    // Cancelled stories stay in the gate's scope digest (so every release
    // computes the same scope) but need no evidence of their own.
    let scope = aep_core::scope_stories(&gate.refs, &snap.records);
    let stories: Vec<String> = scope
        .iter()
        .filter(|id| snap.get(id).is_ok_and(|r| r.status != "cancelled"))
        .cloned()
        .collect();
    if scope.is_empty() {
        missing.push("Gate has no explicit story/container scope".into());
    } else if stories.is_empty() {
        missing.push("Every story in the gate's scope is cancelled".into());
    }
    for id in stories {
        let story = snap.get(&id)?;
        match evidence_requirements(s, snap, story) {
            Ok((plan, problems, receipts)) => {
                missing.extend(problems.into_iter().map(|m| format!("{id}: {m}")));
                evidence.extend(receipts);
                for check in &gate.required_checks {
                    let latest = snap
                        .records
                        .iter()
                        .filter(|r| {
                            r.kind == Kind::Evidence
                                && r.refs.contains(&id)
                                && r.text("check_id") == Some(check.as_str())
                                && r.text("fingerprint") == Some(plan.fingerprint.as_str())
                        })
                        .max_by_key(|r| (&r.created_at, &r.id));
                    match latest {
                        Some(r) if r.status == "pass" && provenance_ok(s, r) => {
                            evidence.push(r.id.clone())
                        }
                        _ => missing.push(format!("{id}: missing gate check {check}")),
                    }
                }
                if let Some(environment) = gate.text("environment").filter(|env| *env != "local")
                    && !evidence.iter().filter_map(|id| snap.get(id).ok()).any(|r| {
                        r.kind == Kind::Evidence
                            && r.refs.contains(&story.id)
                            && r.text("environment") == Some(environment)
                            && r.text("fingerprint") == Some(plan.fingerprint.as_str())
                    })
                {
                    missing.push(format!("{id}: no evidence for environment {environment}"));
                }
            }
            Err(e) => missing.push(format!("{id}: {e}")),
        }
    }
    for id in &gate.required_gates {
        let g = snap.get(id)?;
        if !aep_core::gate_current(g, &snap.records, &s.config) {
            missing.push(format!("Required gate {id} is not current/pass"));
        }
    }
    for id in &gate.required_checks {
        if !evidence
            .iter()
            .filter_map(|e| snap.get(e).ok())
            .any(|r| r.text("check_id") == Some(id.as_str()))
        {
            missing.push(format!("Gate check {id} has no passing receipt in scope"));
        }
    }
    gate.status = if missing.is_empty() {
        "pass"
    } else {
        "blocked"
    }
    .into();
    gate.set("evidence", json!(evidence));
    gate.set("missing", json!(missing));
    gate.set(
        "scope_digest",
        aep_core::gate_scope(&gate, &snap.records, &s.config),
    );
    let mut out = save(s, snap, vec![gate], BTreeMap::new(), args.dry_run)?;
    if !missing.is_empty() {
        out.exit_code = 3;
    }
    out.data["missing"] = json!(missing);
    Ok(out)
}
fn ensure_clean_integration(s: &Store) -> Result<()> {
    // The control checkout contains pending ledger receipts. Only managed context
    // may be dirty; unrelated code must never be included in an unverified merge.
    let paths = git(
        &s.root,
        &["-c", "core.quotePath=false", "diff", "HEAD", "--name-only"],
    )?;
    let untracked = git(&s.root, &["ls-files", "--others", "--exclude-standard"])?;
    for p in paths.lines().chain(untracked.lines()) {
        if !p.starts_with(&format!("{}/", s.config.stores.ledger)) {
            return Err(Error::blocked(format!(
                "Integration checkout has uncommitted changes outside ledger: {p}"
            )));
        }
    }
    Ok(())
}
fn gh(s: &Store, args: &[String]) -> Result<Value> {
    let mut argv = vec!["gh".into()];
    argv.extend(args.iter().cloned());
    let result = execute(&argv, &s.root, 120)?;
    if result.code != Some(0) || result.timed_out || result.cancelled {
        return Err(Error::new("provider", result.stderr, 6));
    }
    serde_json::from_str(result.stdout.trim())
        .or_else(|_| Ok(json!({"output":result.stdout.trim()})))
}
pub fn deliver(args: &Cli, s: &Store, snap: &Snapshot, command: &cli::Deliver) -> Result<Outcome> {
    let id = match command {
        cli::Deliver::Plan { story }
        | cli::Deliver::Pr { story, .. }
        | cli::Deliver::Merge { story, .. }
        | cli::Deliver::Status { story }
        | cli::Deliver::Reconcile { story } => story,
    };
    let mut story = subject(snap, id, Kind::Story)?;
    if matches!(command, cli::Deliver::Status { .. }) {
        let receipts: Vec<_> = snap
            .records
            .iter()
            .filter(|r| r.kind == Kind::Delivery && r.refs.contains(id))
            .collect();
        let provider = if let Some(pr) = story.text("pr_url") {
            Some(gh(
                s,
                &[
                    "pr".into(),
                    "view".into(),
                    pr.into(),
                    "--json".into(),
                    "state,headRefOid,mergeCommit,url".into(),
                ],
            )?)
        } else {
            None
        };
        return Ok(Outcome::ok(
            json!({"receipts":receipts,"provider":provider,"story":story}),
        ));
    }
    if matches!(command, cli::Deliver::Reconcile { .. }) {
        let receipt = snap
            .records
            .iter()
            .filter(|r| r.kind == Kind::Delivery && r.status == "prepared" && r.refs.contains(id))
            .max_by_key(|r| &r.created_at)
            .ok_or_else(|| Error::blocked("No pending delivery intent to reconcile"))?
            .clone();
        if args.dry_run {
            return Ok(Outcome::ok(json!({"intent":receipt})));
        }
        let attempt = subject(
            snap,
            receipt
                .text("attempt")
                .ok_or_else(|| Error::input("Intent has no attempt"))?,
            Kind::Attempt,
        )?;
        if receipt.text("operation") == Some("local_merge") {
            let head = git(&s.root, &["rev-parse", "HEAD"])?;
            if receipt.text("head") != Some(head.as_str()) {
                return Err(Error::blocked(
                    "Local merge is not confirmed at the intended head",
                ));
            }
            return finalize_delivery(s, receipt, &story.id, &attempt.id, &head);
        }
        let pr = story
            .text("pr_url")
            .or_else(|| receipt.text("pr_url"))
            .ok_or_else(|| {
                Error::blocked(
                    "No PR URL recorded; retry PR creation to reconcile the branch lookup",
                )
            })?;
        let state = gh(
            s,
            &[
                "pr".into(),
                "view".into(),
                pr.into(),
                "--json".into(),
                "state,headRefOid,mergeCommit,url".into(),
            ],
        )?;
        if state["state"] != "MERGED" || state["headRefOid"].as_str() != receipt.text("head") {
            return Err(Error::blocked(
                "Provider has not confirmed the intended merge",
            ));
        }
        let head = state["mergeCommit"]["oid"]
            .as_str()
            .ok_or_else(|| Error::blocked("Provider omitted merge revision"))?;
        return finalize_delivery(s, receipt, &story.id, &attempt.id, head);
    }
    let integrated = ["integrated", "released"].contains(&story.status.as_str());
    let closure_guidance = "Already integrated. Continue current verification/review, spec publication and change closure using aep --skill deliver; another merge is unnecessary for context-only updates.";
    if integrated && !matches!(command, cli::Deliver::Plan { .. }) {
        return Err(Error::blocked(closure_guidance));
    }
    let (plan, mut missing, evidence) = evidence_requirements(s, snap, &story)?;
    let candidate_ready = missing.is_empty();
    if integrated {
        missing.push(closure_guidance.into());
    }
    // Candidate readiness and whether this checkout could fast-forward to it are
    // separate facts; report the second so an eligible candidate on a stale base is visible.
    let local_merge = if integrated {
        Value::Null
    } else {
        let target_head = git(&s.root, &["rev-parse", "HEAD"])?;
        let current = git(
            &s.root,
            &["merge-base", "--is-ancestor", &target_head, &plan.head],
        )
        .is_ok();
        let mut v = json!({"target_head":target_head,"up_to_date":current});
        if !current {
            v["next_action"] = json!(stale_base_guidance(
                &plan.attempt,
                "this checkout's branch",
                &target_head
            ));
        }
        v
    };
    let inspection = |missing: Vec<String>| {
        Outcome::ok(
            json!({"verification":plan,"eligible":missing.is_empty(),"missing":missing,"evidence":evidence,
            "candidate_ready":candidate_ready,"integrated":integrated,"local_merge":local_merge,
            "guidance": if integrated {closure_guidance} else {"This checks candidate and local action prerequisites. Provider readiness is rechecked when executing. Continue the requested delivery and closure using aep --skill deliver."}}),
        )
    };
    if matches!(command, cli::Deliver::Plan { .. }) {
        return Ok(inspection(missing));
    }
    if !missing.is_empty() {
        return Err(Error::blocked(missing.join("; ")));
    }
    let attempt = active_attempt(snap, id)?;
    let path = attempt_path(s, &attempt)?;
    let branch = attempt.text("branch").unwrap().to_string();
    // Local prerequisites apply equally to real actions and dry runs.
    match command {
        cli::Deliver::Pr { .. } if story.text("pr_url").is_some() => {
            return Err(Error::blocked(
                "A PR is already recorded; inspect deliver status",
            ));
        }
        cli::Deliver::Merge { local: true, .. } => {
            if s.root == path {
                return Err(Error::blocked(
                    "Run local integration from the integration checkout",
                ));
            }
            ensure_clean_integration(s)?;
            let target_head = git(&s.root, &["rev-parse", "HEAD"])?;
            git(
                &s.root,
                &["merge-base", "--is-ancestor", &target_head, &plan.head],
            )
            .map_err(|_| {
                Error::blocked(stale_base_guidance(
                    &attempt.id,
                    "this checkout's branch",
                    &target_head,
                ))
            })?;
            refreshed_base_is_integrated(&s.root, &attempt, &target_head)?;
        }
        cli::Deliver::Merge { local: false, .. } if story.text("pr_url").is_none() => {
            return Err(Error::blocked("Create or reconcile a PR before merging"));
        }
        _ => {}
    }
    if args.dry_run {
        return Ok(inspection(missing));
    }
    let mut receipt = Record::new(
        Kind::Delivery,
        &unique_id("delivery"),
        &format!("Deliver {id}"),
    );
    receipt.refs = vec![id.clone()];
    receipt.status = "prepared".into();
    receipt.set("attempt", plan.attempt.clone());
    receipt.set("head", plan.head.clone());
    receipt.set("fingerprint", plan.fingerprint.clone());
    receipt.set("producer", plan.producer.clone());
    receipt.set("evidence", json!(evidence));
    match command {
        cli::Deliver::Pr { base, .. } => {
            let existing = gh(
                s,
                &[
                    "pr".into(),
                    "list".into(),
                    "--head".into(),
                    branch.clone(),
                    "--state".into(),
                    "all".into(),
                    "--json".into(),
                    "url,state,headRefOid".into(),
                ],
            )?;
            if let Some(pr) = existing.as_array().and_then(|a| a.first()) {
                if pr["headRefOid"].as_str() != Some(plan.head.as_str()) {
                    return Err(Error::conflict(
                        "Existing PR head differs; reconcile provider state",
                    ));
                }
                receipt.status = "pr".into();
                receipt.set("provider", pr.clone());
                story.set("pr_url", pr["url"].clone());
                return save(s, snap, vec![receipt, story], BTreeMap::new(), false);
            }
            receipt.set("operation", "pr");
            save(s, snap, vec![receipt.clone()], BTreeMap::new(), false)?;
            git(&path, &["push", "-u", "origin", &branch]).map_err(Error::changed)?;
            let body_path = s.root.join(".aep").join(format!("{}.md", receipt.id));
            std::fs::write(
                &body_path,
                format!(
                    "{}\n\nStory: {}\nChange: {}\nVerified head: {}\n",
                    story.description,
                    story.id,
                    story.change_ids().join(", "),
                    plan.head
                ),
            )
            .map_err(|e| Error::from(e).changed())?;
            let result = gh(
                s,
                &[
                    "pr".into(),
                    "create".into(),
                    "--head".into(),
                    branch,
                    "--base".into(),
                    base.clone(),
                    "--title".into(),
                    story.title.clone(),
                    "--body-file".into(),
                    body_path.to_string_lossy().into(),
                ],
            )
            .map_err(Error::changed)?;
            let _ = std::fs::remove_file(body_path);
            let url = result["output"].as_str().ok_or_else(|| {
                Error::new(
                    "provider",
                    "PR response has no URL; reconcile deliver status",
                    6,
                )
                .changed()
            })?;
            receipt.status = "pr".into();
            receipt.set("url", url);
            story.set("pr_url", url);
            let current = s.snapshot().map_err(Error::changed)?;
            let mut latest_story = subject(&current, &story.id, Kind::Story)?;
            latest_story.set("pr_url", story.data["pr_url"].clone());
            save(
                s,
                &current,
                vec![receipt, latest_story],
                BTreeMap::new(),
                false,
            )
            .map_err(Error::changed)
        }
        cli::Deliver::Merge { local, .. } => {
            if let Some(pr) = story.text("pr_url") {
                receipt.set("pr_url", pr.to_string());
            }
            receipt.set(
                "operation",
                if *local {
                    "local_merge"
                } else {
                    "github_merge"
                },
            );
            let integration_head = if *local {
                save(s, snap, vec![receipt.clone()], BTreeMap::new(), false)?;
                git(&s.root, &["merge", "--ff-only", &plan.head]).map_err(Error::changed)?;
                git(&s.root, &["rev-parse", "HEAD"]).map_err(Error::changed)?
            } else {
                let pr = story
                    .text("pr_url")
                    .ok_or_else(|| Error::blocked("Create or reconcile a PR before merging"))?;
                let state = gh(
                    s,
                    &[
                        "pr".into(),
                        "view".into(),
                        pr.into(),
                        "--json".into(),
                        "state,headRefOid,baseRefOid,mergeStateStatus".into(),
                    ],
                )?;
                if state["headRefOid"].as_str() != Some(plan.head.as_str())
                    || state["state"] != "OPEN"
                    || state["mergeStateStatus"] != "CLEAN"
                {
                    return Err(Error::blocked("PR is not clean/open at the verified head"));
                }
                let base = state["baseRefOid"]
                    .as_str()
                    .ok_or_else(|| Error::blocked("Provider base revision is unknown"))?;
                git(&path, &["merge-base", "--is-ancestor", base, &plan.head]).map_err(|_| {
                    Error::blocked(format!(
                        "Provider base has advanced. {}",
                        stale_base_guidance(&attempt.id, "the PR's base branch (fetched)", base)
                    ))
                })?;
                refreshed_base_is_integrated(&path, &attempt, base)?;
                save(s, snap, vec![receipt.clone()], BTreeMap::new(), false)?;
                gh(
                    s,
                    &[
                        "pr".into(),
                        "merge".into(),
                        pr.into(),
                        "--squash".into(),
                        "--match-head-commit".into(),
                        plan.head.clone(),
                    ],
                )
                .map_err(Error::changed)?;
                let merged = gh(
                    s,
                    &[
                        "pr".into(),
                        "view".into(),
                        pr.into(),
                        "--json".into(),
                        "state,mergeCommit,url".into(),
                    ],
                )
                .map_err(Error::changed)?;
                if merged["state"] != "MERGED" {
                    return Err(Error::new(
                        "provider",
                        "Merge result is not confirmed; reconcile status",
                        6,
                    )
                    .changed());
                }
                receipt.set("provider", merged.clone());
                merged["mergeCommit"]["oid"]
                    .as_str()
                    .ok_or_else(|| {
                        Error::new("provider", "No merge commit in provider response", 6).changed()
                    })?
                    .into()
            };
            finalize_delivery(s, receipt, &story.id, &attempt.id, &integration_head)
        }
        _ => Err(Error::input("Unsupported delivery operation")),
    }
}

/// What to do when a candidate's base fell behind the branch it is delivered to.
fn stale_base_guidance(attempt: &str, branch: &str, head: &str) -> String {
    format!(
        "Rebase the attempt branch onto {branch} at {head}, record that base with aep attempt refresh-base {attempt} --target <branch> --onto {head} --expect-head <new head> --expect <revision>, then verify and review the new candidate"
    )
}
/// A refreshed base must already be part of the branch being delivered to,
/// otherwise the refresh could have hidden unintegrated changes from the scope check.
fn refreshed_base_is_integrated(root: &Path, attempt: &Record, target_head: &str) -> Result<()> {
    if !attempt.data.contains_key("base_refreshes") {
        return Ok(());
    }
    let base = attempt
        .text("base")
        .ok_or_else(|| Error::input("Attempt has no base"))?;
    git(root, &["merge-base", "--is-ancestor", base, target_head]).map_err(|_| {
        Error::blocked(format!(
            "The attempt's refreshed base {base} is not part of the integration branch at {target_head}; refresh the base again from the actual target"
        ))
    })?;
    Ok(())
}
fn finalize_delivery(
    s: &Store,
    mut receipt: Record,
    story_id: &str,
    attempt_id: &str,
    head: &str,
) -> Result<Outcome> {
    // Record confirmed external reality, preserving prose/ownership edits made while the provider ran.
    let current = s.snapshot().map_err(Error::changed)?;
    let mut story = subject(&current, story_id, Kind::Story)?;
    let mut attempt = subject(&current, attempt_id, Kind::Attempt)?;
    if story.text("delivery").is_some_and(|id| id != receipt.id) {
        return Err(Error::conflict("Story already has a different integration receipt").changed());
    }
    receipt.status = "integrated".into();
    receipt.set("integration_producer", producer()?);
    receipt.set("integration_head", head.to_string());
    if git(&s.root, &["cat-file", "-e", &format!("{head}^{{commit}}")]).is_err() {
        let _ = git(&s.root, &["fetch", "--no-tags", "origin", head]);
    }
    let actual = git(
        &s.root,
        &["rev-parse", "--verify", &format!("{head}^{{tree}}")],
    );
    let checked = git(
        &s.root,
        &[
            "rev-parse",
            "--verify",
            &format!("{}^{{tree}}", receipt.text("head").unwrap_or("")),
        ],
    );
    let same_tree = matches!((&actual, &checked), (Ok(a), Ok(b)) if a == b);
    receipt.set("tree_verified", same_tree);
    story.status = "integrated".into();
    story.set("delivery", receipt.id.clone());
    attempt.status = "done".into();
    let mut out = save(
        s,
        &current,
        vec![receipt, story, attempt],
        BTreeMap::new(),
        false,
    )
    .map_err(Error::changed)?;
    if !same_tree {
        out.exit_code = 3;
        out.diagnostics.push(json!({"code":"integration_tree", "message":"Integration is recorded, but its tree is not the verified candidate. Inspect the provider outcome and reopen for current verification."}));
    }
    Ok(out)
}

pub fn promote_release(
    args: &Cli,
    s: &Store,
    snap: &Snapshot,
    id: &str,
    environment: &str,
    by: &str,
) -> Result<Outcome> {
    let mut release = subject(snap, id, Kind::Release)?;
    if !["pending", "draft"].contains(&release.status.as_str())
        || environment.trim().is_empty()
        || environment == "local"
        || by.trim().is_empty()
        || release.required_gates.is_empty()
    {
        return Err(Error::blocked(
            "Release promotion needs an unreleased container, nonlocal environment, attributed decision, and gates",
        ));
    }
    let scope = aep_core::scope_stories(&[id.into()], &snap.records);
    if scope.is_empty() {
        return Err(Error::blocked("Release membership is empty"));
    }
    let mut covered = BTreeSet::new();
    for gate_id in &release.required_gates {
        let gate = subject(snap, gate_id, Kind::Gate)?;
        if !aep_core::gate_current(&gate, &snap.records, &s.config)
            || gate.text("environment") != Some(environment)
        {
            return Err(Error::blocked(
                "Release gate is not current for the requested environment",
            ));
        }
        covered.extend(aep_core::scope_stories(&gate.refs, &snap.records));
    }
    if !scope.is_subset(&covered) {
        return Err(Error::blocked("Release gates do not cover every member"));
    }
    let mut stories = vec![];
    let mut members = vec![];
    for id in scope {
        let mut story = subject(snap, &id, Kind::Story)?;
        if story.status == "cancelled" {
            continue;
        }
        if !["integrated", "released"].contains(&story.status.as_str()) {
            return Err(Error::blocked("Release contains an unintegrated story"));
        }
        let (_, missing, receipts) = evidence_requirements(s, snap, &story)?;
        if !missing.is_empty() {
            return Err(Error::blocked(missing.join("; ")));
        }
        // Release is where provenance is asked again: the CI service, not the
        // record, has the last word on whether this exact commit passed.
        for receipt in receipts.iter().filter_map(|e| snap.get(e).ok()) {
            if receipt.kind != Kind::Evidence || !receipt.data.contains_key("provenance") {
                continue;
            }
            let base = snap
                .get(receipt.refs.get(1).map(String::as_str).unwrap_or_default())
                .ok()
                .and_then(|a| a.text("base"))
                .unwrap_or_default()
                .to_string();
            let answer = crate::provenance::reverify(s, receipt, &base)?;
            if answer["status"] != "verified" {
                return Err(Error::blocked(format!(
                    "{}: CI no longer confirms {}: {}",
                    story.id, receipt.id, answer["differences"]
                )));
            }
        }
        members.push(
            json!({"story":story.id,"revision":story.revision(),"delivery":story.text("delivery")}),
        );
        story.status = "released".into();
        story.set("release_record", release.id.clone());
        stories.push(story);
    }
    if members.is_empty() {
        return Err(Error::blocked("Release has no story to promote"));
    }
    release.status = "released".into();
    release.set("environment", environment.to_string());
    release.set("promoted_by", by.to_string());
    release.set("members", json!(members));
    stories.push(release);
    save(s, snap, stories, BTreeMap::new(), args.dry_run)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn process_runner_drains_bounded_output_and_terminates_owned_children() {
        let root = tempfile::tempdir().unwrap();
        let run = |script: &str, timeout| {
            execute(
                &["sh".into(), "-c".into(), script.into()],
                root.path(),
                timeout,
            )
            .unwrap()
        };
        let output = run("head -c 100000 /dev/zero; head -c 100000 /dev/zero >&2", 5);
        assert_eq!(output.code, Some(0));
        assert!(output.truncated);
        assert_eq!(output.stdout.len(), 65536);
        assert_eq!(output.stderr.len(), 65536);
        let start = Instant::now();
        let timeout = run("sleep 20 & wait", 1);
        assert!(timeout.timed_out);
        assert!(start.elapsed() < Duration::from_secs(5));
        let start = Instant::now();
        let parent_exit = run("sleep 20 & exit 0", 5);
        assert_eq!(parent_exit.code, Some(0));
        assert!(start.elapsed() < Duration::from_secs(5));
        INTERRUPTED.store(true, Ordering::SeqCst);
        let cancelled = run("sleep 20", 5);
        INTERRUPTED.store(false, Ordering::SeqCst);
        assert!(cancelled.cancelled);
        assert!(!cancelled.timed_out);
    }
}
