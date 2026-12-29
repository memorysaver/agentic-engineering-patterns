use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "aep",
    version,
    about = "Keep project context, work, and verification together",
    disable_help_subcommand = true
)]
pub struct Cli {
    /// Project directory (defaults to the current directory).
    #[arg(long, global = true, default_value = ".")]
    pub root: PathBuf,
    /// Print structured JSON instead of the human-readable result.
    #[arg(long, global = true)]
    pub json: bool,
    /// Preview supported writes without applying them.
    #[arg(long, global = true)]
    pub dry_run: bool,
    /// Reason for a write, recorded as the description of the event it produces.
    #[arg(long, global = true, value_name = "TEXT")]
    pub note: Option<String>,
    /// Print the agent skill, or a named procedure, as Markdown.
    #[arg(long, num_args = 0..=1, default_missing_value = "aep", value_name = "NAME")]
    pub skill: Option<String>,
    /// Read a reference by name or its references/NAME.md link path.
    #[arg(long = "ref", requires = "skill", value_name = "NAME|PATH")]
    pub reference: Option<String>,
    /// Associate a successful guidance read with an attempt.
    #[arg(long, requires = "skill")]
    pub attempt: Option<String>,
    #[command(subcommand)]
    pub command: Option<Command>,
}
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Validate recorded runbook progress without executing steps.
    Runbook {
        #[command(subcommand)]
        command: Runbook,
    },
    /// Create the CLI pin and minimal instruction entrypoints in a Git project.
    Init {
        #[arg(long)]
        claude: bool,
    },
    /// Inspect or update project configuration.
    Config {
        #[command(subcommand)]
        command: ConfigAction,
    },
    /// Check installation, project setup, and available tools.
    Doctor,
    /// See project progress and which stories are ready or blocked.
    Status,
    /// Find records by kind or status.
    Query {
        #[arg(long)]
        kind: Option<String>,
        #[arg(long)]
        status: Option<String>,
    },
    /// Read a subject and its linked project context.
    Context {
        id: String,
        #[arg(long)]
        source: Vec<String>,
    },
    /// Show recorded events, optionally for one subject.
    Timeline { id: Option<String> },
    /// Draft release notes from integrated stories, grouped by change; writes nothing.
    Changelog {
        /// Git ref to start after; default: the latest tag matching --match reachable from HEAD.
        #[arg(long)]
        since: Option<String>,
        /// Only the stories of this release.
        #[arg(long)]
        release: Option<String>,
        /// Only the stories of this change.
        #[arg(long)]
        change: Option<String>,
        /// Tag pattern for the default start.
        #[arg(long = "match", default_value = "v*")]
        tag_match: String,
    },
    /// Manage work items and their dependencies.
    Story(Records),
    /// Group work into product layers.
    Layer(Records),
    /// Group work into execution waves.
    Wave(Records),
    /// Track releases and environment promotion.
    Release(Records),
    /// Manage change contracts and acceptance.
    Change(Records),
    /// Record and supersede decisions.
    Decision(Records),
    /// Maintain accepted product direction.
    Roadmap(Records),
    /// Record and find execution lessons.
    Lesson(Records),
    /// Propose and adopt evidence-backed project rules.
    Rule(Records),
    /// Evaluate acceptance gates against current evidence.
    Gate(Records),
    /// Propose a project rule from observed evidence.
    Reflect {
        #[command(subcommand)]
        command: Reflect,
    },
    /// Validate project records, links, and specifications.
    Check,
    /// Create records of any kind from one file: one record, a multi-document YAML file, or a JSON array.
    New(Input),
    /// Re-orient on the project: where it stands, what awaits acceptance, the next step, recent decisions.
    Brief,
    /// Plan or run the project checks for a story.
    Verify {
        #[command(subcommand)]
        command: Verify,
    },
    /// Ask the CI service again about recorded evidence; writes nothing.
    Evidence {
        #[command(subcommand)]
        command: Evidence,
    },
    /// Check readiness and start an isolated implementation attempt.
    Dispatch {
        #[command(subcommand)]
        command: Dispatch,
    },
    /// Inspect an attempt and its Git worktree.
    Worktree {
        #[command(subcommand)]
        command: Worktree,
    },
    /// Inspect, update, or recover an implementation attempt.
    Attempt {
        #[command(subcommand)]
        command: Attempt,
    },
    /// Request or record an independent review.
    Review {
        #[command(subcommand)]
        command: Review,
    },
    /// Plan delivery, open a PR, or record authorized integration.
    Deliver {
        #[command(subcommand)]
        command: Deliver,
    },
    /// Check, compare, and publish change specifications.
    Spec {
        #[command(subcommand)]
        command: Spec,
    },
    /// Plan, apply, or verify a legacy project migration.
    Migrate {
        #[command(subcommand)]
        command: Migrate,
    },
    /// Inspect an interrupted transaction; use --apply or --rollback explicitly.
    Recover {
        #[arg(long, conflicts_with = "rollback")]
        apply: bool,
        #[arg(long)]
        rollback: bool,
    },
    /// Observe engineering-process quality from outside the project.
    Eval {
        #[command(subcommand)]
        command: Eval,
    },
}
#[derive(Debug, Subcommand)]
pub enum Eval {
    /// Write the machine-level configuration under ~/.aep.
    Init,
    /// Collect structural facts about this project into an eval run; writes nothing into the project.
    Snapshot {
        /// Add to an existing run instead of creating one.
        #[arg(long)]
        run: Option<String>,
    },
    /// Apply the engineering-practice rules to a run's latest snapshot.
    Report {
        /// Run id; defaults to the latest run for this project.
        #[arg(long)]
        run: Option<String>,
    },
    /// Store an observer's finding (a JSON object) in a run.
    Record {
        #[arg(long)]
        run: String,
        /// JSON file, or - for stdin.
        #[arg(long)]
        file: PathBuf,
    },
    /// List eval runs for this project.
    List,
    /// Show a run's manifest, snapshot summary, report counts and observations.
    Show { run: String },
    /// Wait for the next milestone of a watched agent and report what changed; the CLI paces the observer.
    Tick {
        #[arg(long)]
        run: String,
        /// Minimum minutes between ticks; defaults to the machine configuration (10).
        #[arg(long)]
        interval: Option<u64>,
        /// Maximum minutes to wait for the target to settle after the interval (default 30).
        #[arg(long)]
        timeout: Option<u64>,
    },
    /// Become the neutral observer of another agent's pane under Herdr.
    Watch {
        /// Pane id of the working agent to observe; omit to list the agents working in this project.
        #[arg(long)]
        target: Option<String>,
    },
}
#[derive(Debug, Args)]
pub struct Records {
    #[command(subcommand)]
    pub action: RecordAction,
}
#[derive(Debug, Subcommand)]
pub enum RecordAction {
    /// Resolve an imported completion claim, or a native story integrated outside AEP
    /// (--outside-aep), against an inspected Git commit.
    Reconcile {
        id: String,
        #[arg(long)]
        commit: String,
        #[arg(long)]
        by: String,
        /// Record a native pending story that was integrated outside AEP (for example by an ordinary PR merge).
        #[arg(long = "outside-aep")]
        outside_aep: bool,
    },
    /// Return a completed or cancelled story to pending work.
    Reopen { id: String },
    /// Create a draft record from a YAML or JSON file.
    New(Input),
    /// Record structured input from a YAML or JSON file.
    Record(Input),
    /// Update a draft using its expected revision.
    Update {
        /// ID of the record to replace.
        id: String,
        /// Complete YAML or JSON record. Use - for stdin.
        #[arg(long)]
        file: PathBuf,
        /// Current revision from `show --json`.
        #[arg(long)]
        expect: String,
    },
    /// Read the current value and revision.
    #[command(alias = "status")]
    Show { id: String },
    /// List records of this kind.
    List,
    /// Accept a draft contract or decision with attribution.
    Accept {
        id: String,
        #[arg(long)]
        by: String,
    },
    /// Replace an accepted decision with another accepted decision.
    Supersede {
        id: String,
        #[arg(long)]
        by: String,
    },
    /// Close a published change whose stories are integrated.
    Close { id: String },
    /// Cancel work that was never delivered, recording who and why.
    Cancel {
        id: String,
        /// Person or agent that decided to cancel.
        #[arg(long)]
        by: String,
        /// Record that replaces this one (stored in data.replaced_by).
        #[arg(long, value_name = "ID")]
        replaced_by: Option<String>,
    },
    /// Record release promotion to an environment.
    Promote {
        id: String,
        #[arg(long)]
        environment: String,
        #[arg(long)]
        by: String,
    },
    /// Adopt a rule using integrated verification evidence.
    Adopt {
        #[arg(long)]
        evidence: Vec<String>,
        id: String,
        #[arg(long)]
        by: String,
    },
    /// Retire an adopted project rule.
    Retire { id: String },
    /// Evaluate a gate using current checks and reviews.
    Evaluate { id: String },
    /// Search titles and descriptions for text.
    Find { query: String },
    /// Validate project records, links, and specifications.
    Check {
        /// Roadmap only: report this record's linked work instead.
        id: Option<String>,
    },
}
#[derive(Debug, Args)]
pub struct Input {
    /// YAML/JSON file, - for stdin. Several records: `---`-separated YAML documents or a JSON array, written together or not at all. An omitted id is allocated.
    #[arg(long)]
    pub file: PathBuf,
}
#[derive(Debug, Subcommand)]
pub enum Reflect {
    /// Record a proposed rule and its supporting observations.
    Propose(Input),
}
#[derive(Debug, Subcommand)]
pub enum Verify {
    /// Inspect prerequisites and the proposed work without applying it.
    Plan {
        #[arg(long)]
        story: String,
    },
    /// Execute configured checks in the bound candidate worktree.
    Run {
        #[arg(long)]
        story: String,
        #[arg(long)]
        check: Vec<String>,
    },
}
#[derive(Debug, Subcommand)]
pub enum Evidence {
    /// Confirm that CI still reports the recorded run, attempt, job and result.
    Verify { id: String },
}
#[derive(Debug, Subcommand)]
pub enum Dispatch {
    /// Inspect prerequisites and the proposed work without applying it.
    Plan {
        #[arg(long)]
        story: Option<String>,
    },
    /// Create an implementation attempt and isolated Git worktree.
    Start {
        #[arg(long)]
        story: String,
        #[arg(long)]
        base: String,
        #[arg(long)]
        owner: String,
        #[arg(long)]
        worktree: Option<PathBuf>,
    },
}
#[derive(Debug, Subcommand)]
pub enum Worktree {
    /// Inspect the attempt's worktree (the checkout that has its branch) and current Git state.
    Inspect {
        #[arg(long)]
        attempt: String,
    },
    /// Create the attempt's worktree when this clone has none; prints the launch request.
    Create {
        #[arg(long)]
        attempt: String,
        /// Where to create it; defaults to .aep/worktrees/<attempt> in the store.
        #[arg(long)]
        path: Option<PathBuf>,
    },
}
#[derive(Debug, Subcommand)]
pub enum Attempt {
    /// Inspect an attempt's current status and recorded worktree.
    Status { id: String },
    /// Update the execution status of an existing attempt.
    Record {
        id: String,
        #[arg(long, value_enum)]
        status: AttemptStatus,
    },
    /// Reconcile an interrupted attempt, or cancel it explicitly.
    Recover {
        id: String,
        #[arg(long)]
        cancel: bool,
    },
    /// After rebasing the attempt's branch onto an updated integration head,
    /// record that head as the attempt's base. Changes AEP records only.
    RefreshBase {
        id: String,
        /// Integration branch the candidate will be delivered to: the branch checked out in this
        /// integration checkout, or a remote-tracking branch such as origin/main for a PR.
        #[arg(long)]
        target: String,
        /// Full commit ID of the integration head the branch was rebased onto; it must be the target's tip.
        #[arg(long)]
        onto: String,
        /// Full commit ID of the attempt's current head.
        #[arg(long = "expect-head")]
        expect_head: String,
        /// The attempt's current record revision (aep attempt status <id> --json).
        #[arg(long)]
        expect: String,
    },
    /// Remove machine-local paths (`worktree`, `store`) that AEP 5.0.x wrote into
    /// attempt records. Worktrees are found by branch; preview with --dry-run.
    ClearPaths,
}
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum AttemptStatus {
    Running,
    /// Implementation is ready for review.
    Review,
    Failed,
    Cancelled,
}
#[derive(Debug, Subcommand)]
pub enum Review {
    /// Create a review request bound to the current candidate.
    Request {
        #[arg(long)]
        story: String,
    },
    /// Record structured input from a YAML or JSON file.
    Record(Input),
}
#[derive(Debug, Subcommand)]
pub enum Deliver {
    /// Reconcile a recorded integration intent after an interrupted provider response.
    Reconcile {
        #[arg(long)]
        story: String,
    },
    /// Inspect prerequisites and the proposed work without applying it.
    Plan {
        #[arg(long)]
        story: String,
    },
    /// Open a GitHub pull request for a verified story.
    Pr {
        #[arg(long)]
        story: String,
        #[arg(long)]
        base: String,
    },
    /// Integrate a verified story using the selected delivery adapter.
    Merge {
        #[arg(long)]
        story: String,
        #[arg(long)]
        local: bool,
    },
    /// Inspect the recorded delivery state of a story.
    Status {
        #[arg(long)]
        story: String,
    },
}
#[derive(Debug, Subcommand)]
pub enum Spec {
    /// Validate project records, links, and specifications.
    Check {
        #[arg(long)]
        change: Option<String>,
    },
    /// Compare a change against the published specifications.
    Diff {
        #[arg(long)]
        change: String,
    },
    /// Publish the specifications of an accepted change.
    Publish {
        #[arg(long)]
        change: String,
    },
}
#[derive(Debug, Subcommand)]
pub enum Migrate {
    /// Inspect prerequisites and the proposed work without applying it.
    Plan {
        #[arg(long)]
        source: Option<PathBuf>,
        #[arg(long)]
        story: Vec<String>,
        #[arg(long)]
        output: Option<PathBuf>,
        /// Tracked review of legacy host hooks, instructions, and scheduled writers.
        #[arg(long)]
        consumer_review: Option<PathBuf>,
    },
    /// Apply a reviewed migration plan.
    Apply {
        #[arg(long)]
        plan: PathBuf,
    },
    /// Check migrated context and retained source provenance.
    Verify,
}

#[derive(Debug, Subcommand)]
pub enum ConfigAction {
    /// Read the current value and revision.
    Show,
    /// Update a draft using its expected revision.
    Update {
        #[arg(long)]
        file: PathBuf,
        #[arg(long)]
        expect: String,
    },
}

/// Record kinds that have their own command, and the operations each supports,
/// with help written for that kind. Operations missing here stay parseable but
/// hidden, so a call to one gets a message naming what the kind supports.
pub fn kind_operations(kind: &str) -> &'static [(&'static str, &'static str)] {
    const READ: [(&str, &str); 7] = [
        (
            "new",
            "Create draft or pending records from a YAML or JSON file",
        ),
        ("record", "Record structured input from a YAML or JSON file"),
        (
            "update",
            "Replace a draft or pending record: pass the whole record from `show --json` (--file, - for stdin) and its revision (--expect)",
        ),
        ("show", "Read the current value and revision"),
        ("list", "List records of this kind"),
        ("find", "Search titles and descriptions for text"),
        (
            "check",
            "Validate project records, links, and specifications",
        ),
    ];
    macro_rules! ops {
        ($($extra:expr),* $(,)?) => {{
            const ALL: &[(&str, &str)] = &[READ[0], READ[1], READ[2], READ[3], READ[4], READ[5], READ[6], $($extra),*];
            ALL
        }};
    }
    match kind {
        "story" => ops!(
            (
                "reopen",
                "Return an integrated, imported or cancelled story to pending work"
            ),
            (
                "reconcile",
                "Resolve an imported completion claim, or a native story integrated outside AEP (--outside-aep), against an inspected Git commit"
            ),
            (
                "cancel",
                "Cancel a story that was never delivered (no active attempt; nothing still depends on it)"
            ),
        ),
        "layer" => ops!((
            "cancel",
            "Cancel a layer whose member stories are all cancelled"
        ),),
        "change" => ops!(
            (
                "accept",
                "Accept a draft change contract; --by names the person accepting"
            ),
            (
                "close",
                "Close a published change whose stories are integrated"
            ),
            (
                "cancel",
                "Cancel a change that was never published; its stories must be cancelled first"
            ),
        ),
        "decision" => ops!(
            (
                "accept",
                "Accept a draft decision; --by names the person accepting"
            ),
            (
                "supersede",
                "Replace an accepted decision; --by names the accepted successor decision's ID"
            ),
        ),
        "roadmap" => &[
            READ[0],
            READ[1],
            READ[2],
            READ[3],
            READ[4],
            READ[5],
            (
                "check",
                "With an ID: list the record's linked work and fail when a part has no work linked yet. Without: validate the project",
            ),
            (
                "accept",
                "Accept a draft roadmap record as agreed direction; --by names the person accepting",
            ),
            (
                "supersede",
                "Replace an accepted roadmap record; --by names the accepted successor roadmap record's ID",
            ),
        ],
        "release" => ops!(("promote", "Record release promotion to an environment")),
        "rule" => ops!(
            (
                "adopt",
                "Adopt a rule using integrated verification evidence"
            ),
            ("retire", "Retire an adopted project rule"),
        ),
        "gate" => ops!((
            "evaluate",
            "Evaluate a gate using current checks and reviews"
        )),
        _ => &READ,
    }
}
pub const RECORD_KINDS: [&str; 10] = [
    "story", "layer", "wave", "release", "change", "decision", "roadmap", "lesson", "rule", "gate",
];
fn by_help(kind: &str, operation: &str) -> Option<&'static str> {
    match (kind, operation) {
        (_, "accept") => Some("Person accepting, recorded as accepted_by"),
        ("decision", "supersede") => Some("ID of the accepted decision that replaces this one"),
        ("roadmap", "supersede") => {
            Some("ID of the accepted roadmap record that replaces this one")
        }
        (_, "cancel") => Some("Person or agent that decided to cancel"),
        (_, "reconcile" | "promote" | "adopt") => Some("Person attributing this action"),
        _ => None,
    }
}
fn kind_command(kind: &str, command: clap::Command) -> clap::Command {
    let supported = kind_operations(kind);
    command.mut_subcommands(|op| {
        let name = op.get_name().to_string();
        let op = match supported.iter().find(|(n, _)| *n == name) {
            Some((_, about)) => op.about(*about),
            None => op.hide(true),
        };
        let op = match by_help(kind, &name) {
            Some(help) if op.get_arguments().any(|a| a.get_id() == "by") => {
                op.mut_arg("by", |a| a.help(help))
            }
            _ => op,
        };
        if name == "check" && kind != "roadmap" {
            op.mut_arg("id", |a| a.hide(true))
        } else {
            op
        }
    })
}

/// One clap schema drives parsing, nested help and the grouped front page.
pub fn command() -> clap::Command {
    use clap::CommandFactory;
    let mut command = Cli::command().mut_subcommands(|sub| {
        let sub = if RECORD_KINDS.contains(&sub.get_name()) {
            let name = sub.get_name().to_string();
            kind_command(&name, sub)
        } else {
            sub
        };
        let example = match sub.get_name() {
            "story" => "Examples:\n  aep story list\n  aep story show STORY-ID\n  aep story new --file story.yaml",
            "status" => "Next:\n  aep context STORY-ID          Read a story and its dependencies\n  aep query --kind story --status blocked",
            "context" => "Examples:\n  aep context STORY-ID\n  aep context STORY-ID --source README.md\n  aep context STORY-ID --json   Read the complete structured context",
            "query" => "Examples:\n  aep query --kind story\n  aep query --kind story --status pending",
            "verify" => "Examples:\n  aep verify plan --story STORY-ID\n  aep verify run --story STORY-ID\n\nChecks run in the story's bound worktree and retain their actual results.",
            "migrate" => "Examples:\n  aep migrate plan --output migration.json\n  aep migrate apply --plan migration.json\n  aep migrate verify\n\nInspect the plan and resolve its diagnostics before applying it.",
            "config" => "Examples:\n  aep config show\n  aep config show --json\n  aep config update --file config.toml --expect REVISION",
            "dispatch" => "Examples:\n  aep dispatch plan\n  aep dispatch plan --story STORY-ID\n  aep dispatch start --story STORY-ID --base main --owner developer",
            "eval" => "Examples:\n  aep eval snapshot             Collect facts into a new run under ~/.aep/eval\n  aep eval report               Findings for the latest run\n  aep eval watch                List the agents working here, then --target <pane> to observe one\n  aep eval tick --run <id>      Wait (at least the interval) for the next milestone and show what changed\n\nEval reads the project and writes only under the machine-level AEP home.",
            _ => "Use --json for the complete structured result.",
        };
        sub.after_help(example)
    });
    let groups: &[(&str, &[&str])] = &[
        (
            "Start here",
            &["init", "doctor", "brief", "status", "context", "check"],
        ),
        (
            "Browse and plan",
            &[
                "query", "timeline", "new", "story", "roadmap", "change", "decision", "layer",
                "wave",
            ],
        ),
        (
            "Implement and verify",
            &[
                "dispatch", "worktree", "attempt", "verify", "review", "gate", "runbook",
            ],
        ),
        (
            "Deliver and learn",
            &[
                "deliver",
                "release",
                "changelog",
                "spec",
                "lesson",
                "reflect",
                "rule",
            ],
        ),
        ("Project maintenance", &["config", "migrate", "recover"]),
        ("Observe", &["eval"]),
    ];
    let mut help = format!(
        "aep — {}\n\nUsage: aep [OPTIONS] <COMMAND>\n       aep --skill [NAME] [--ref NAME|PATH]\n",
        command.get_about().unwrap()
    );
    for (title, names) in groups {
        help.push_str(&format!("\n{title}:\n"));
        for name in *names {
            let sub = command.find_subcommand(name).expect("documented command");
            help.push_str(&format!("  {name:<12} {}\n", sub.get_about().unwrap()));
        }
    }
    help.push_str("\nOptions:\n  --root <PATH>    Use a project directory (default: current directory)\n  --json           Print structured JSON\n  --dry-run        Preview supported writes without applying them\n  --skill [NAME]   Print the agent skill or a named procedure as Markdown\n  --ref <NAME|PATH> Read a catalog name or references/NAME.md with --skill\n  -h, --help       Show help\n  -V, --version    Show version\n\nExamples:\n  aep status\n  aep context STORY-ID\n  aep verify --help\n\nFor coding agents:\n  aep --skill      Read the bundled SKILL.md and discover project procedures\n");
    command = command.override_help(help);
    command
}

#[derive(Debug, Subcommand)]
pub enum Runbook {
    /// Check a progress file's completed and skipped steps for an attempt.
    Check { file: PathBuf },
}
