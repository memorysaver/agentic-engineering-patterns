use crate::{
    cli::{Cli, Command, RecordAction},
    eval, guidance, migration, spec, workflow,
};
use aep_core::{Error, Kind, Record, Result, digest, now, unique_id, validate};
use aep_store::{Snapshot, Store, contained, git, parse_yaml, read_optional};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
    sync::OnceLock,
};

pub struct Outcome {
    pub data: Value,
    pub text: Option<String>,
    pub changed: bool,
    pub exit_code: i32,
    pub diagnostics: Vec<Value>,
}
impl Outcome {
    pub fn ok(data: Value) -> Self {
        Self {
            data,
            text: None,
            changed: false,
            exit_code: 0,
            diagnostics: vec![],
        }
    }
    pub fn text(text: String, data: Value) -> Self {
        Self {
            text: Some(text),
            ..Self::ok(data)
        }
    }
}
pub fn input<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let text = if path == Path::new("-") {
        let mut text = String::new();
        std::io::stdin()
            .take(16 * 1024 * 1024 + 1)
            .read_to_string(&mut text)?;
        text
    } else {
        std::fs::read_to_string(path)?
    };
    if text.len() > 16 * 1024 * 1024 {
        return Err(Error::input("Input exceeds 16 MiB"));
    }
    parse_yaml(&text)
}
pub fn record_json(r: &Record) -> Value {
    json!({"record":r,"revision":r.revision()})
}
pub fn store(args: &Cli) -> Result<Store> {
    Store::open(&args.root)
}
/// Note supplied with `--note`, applied to every event written by this invocation.
static NOTE: OnceLock<String> = OnceLock::new();
pub fn note() -> Option<String> {
    NOTE.get().cloned()
}

pub fn run(args: &Cli) -> Result<Outcome> {
    if let Some(name) = &args.skill {
        return guidance::run(args, name, args.reference.as_deref());
    }
    if let Some(note) = &args.note {
        let note = note.trim();
        if note.is_empty() {
            return Err(Error::input("A note needs text"));
        }
        let _ = NOTE.set(note.to_string());
    }
    let command = args
        .command
        .as_ref()
        .ok_or_else(|| Error::input("Choose a command; run aep --help"))?;
    match command {
        Command::Init { claude } => return init(args, *claude),
        Command::Doctor => return doctor(args),
        Command::Migrate { command } => return migration::run(args, command),
        Command::Eval { command } => return eval::run(args, command),
        Command::Recover { apply, rollback } => {
            let store = match Store::open(&args.root) {
                Ok(s) => s,
                Err(e) if e.code == "prerequisite" => Store::uninitialized(&args.root)?,
                Err(e) => return Err(e),
            };
            if (*apply || *rollback) && !args.dry_run {
                let id = store.recover(*rollback)?;
                let mut out = Outcome::ok(json!({"recovered":id}));
                out.changed = id.is_some();
                return Ok(out);
            }
            return Ok(Outcome::ok(json!({"transaction":store.recovery()?})));
        }
        _ => {}
    }
    let mut s = store(args)?;
    let snap = s.snapshot()?;
    s.config.context_revision = digest(serde_json::to_vec(
        &snap
            .files
            .iter()
            .filter(|(p, _)| {
                p.starts_with(&format!("{}/", s.config.stores.rules))
                    || (p.starts_with(&format!("{}/changes/", s.config.stores.ledger))
                        && !p.ends_with("/change.yaml"))
                    || ["AGENTS.md", "CLAUDE.md", ".aep/config.toml"].contains(&p.as_str())
            })
            .collect::<BTreeMap<_, _>>(),
    )?);
    match command {
        Command::Config { command } => match command {
            crate::cli::ConfigAction::Show => Ok(Outcome::ok(
                json!({"config":s.config,"revision":digest(snap.files.get(".aep/config.toml").ok_or_else(|| Error::blocked("Missing config"))?)}),
            )),
            crate::cli::ConfigAction::Update { file, expect } => {
                let before = snap
                    .files
                    .get(".aep/config.toml")
                    .ok_or_else(|| Error::blocked("Initialize the project first"))?;
                if digest(before) != *expect {
                    return Err(Error::conflict("Configuration revision changed"));
                }
                let config: aep_core::Config =
                    if file.extension().and_then(|s| s.to_str()) == Some("toml") {
                        toml::from_str(&std::fs::read_to_string(file)?)
                            .map_err(|e| Error::input(e.to_string()))?
                    } else {
                        input(file)?
                    };
                let proposed = Store::with_config(s.root.clone(), config)?;
                if !aep_core::cli_version_compatible(&proposed.config.cli_version)
                    || proposed.config.schema_version != aep_core::SCHEMA
                {
                    return Err(Error::unsupported(
                        "Configuration requires an unsupported release/schema",
                    ));
                }
                if snap.files.keys().any(|path| {
                    s.roots()
                        .iter()
                        .any(|root| path.starts_with(&format!("{root}/")))
                }) && serde_json::to_value(&proposed.config.stores)?
                    != serde_json::to_value(&s.config.stores)?
                {
                    return Err(Error::blocked(
                        "Moving populated stores requires an explicit migration",
                    ));
                }
                let diagnostics = validate(&snap.records, &proposed.config);
                if !diagnostics.is_empty() {
                    return Err(Error::input(serde_json::to_string(&diagnostics)?));
                }
                let files = BTreeMap::from([(
                    ".aep/config.toml".into(),
                    Some(
                        toml::to_string_pretty(&proposed.config)
                            .map_err(|e| Error::input(e.to_string()))?,
                    ),
                )]);
                let plan = s.plan(&snap, files)?;
                if !args.dry_run {
                    s.apply(&plan)?;
                }
                let mut out = Outcome::ok(
                    json!({"operation_id":plan.id,"source_revision":plan.source_revision,"files":plan.changes.iter().map(|c| &c.path).collect::<Vec<_>>(),"dry_run":args.dry_run}),
                );
                out.changed = !args.dry_run && !plan.changes.is_empty();
                Ok(out)
            }
        },
        Command::Status => Ok(Outcome::ok(
            json!({"revision":snap.revision,"records":snap.records.len(),"roadmap":roadmap_progress(&snap),"stories":snap.records.iter().filter(|r|r.kind==Kind::Story).map(|r|json!({"id":r.id,"status":r.status,"readiness":aep_core::readiness(r,&snap.records,&s.config)})).collect::<Vec<_>>(),"diagnostics":validate(&snap.records,&s.config)}),
        )),
        Command::Query { kind, status } => {
            let kind = kind.as_deref().map(Kind::parse).transpose()?;
            Ok(Outcome::ok(
                json!({"revision":snap.revision,"records":snap.records.iter().filter(|r|kind.is_none_or(|k|k==r.kind)&&status.as_ref().is_none_or(|st|st==&r.status)).map(record_json).collect::<Vec<_>>()}),
            ))
        }
        Command::Context { id, source } => context(&s, &snap, id, source),
        Command::Timeline { id } => {
            let mut records: Vec<_> = snap
                .records
                .iter()
                .filter(|r| {
                    r.kind == Kind::Event && id.as_ref().is_none_or(|id| r.refs.contains(id))
                })
                .collect();
            records.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.id.cmp(&b.id)));
            Ok(Outcome::ok(
                json!({"revision":snap.revision,"events":records,"ordering":"recorded_at; occurrence time is unknown unless explicitly recorded"}),
            ))
        }
        Command::Runbook { command } => crate::runbook::run(args, &s, &snap, command),
        Command::Check => check(&s, &snap),
        Command::New(i) => create(args, &s, &snap, None, &i.file),
        Command::Brief => crate::brief::run(&s, &snap),
        Command::Changelog {
            since,
            release,
            change,
            tag_match,
        } => crate::changelog::run(
            &s,
            &snap,
            &crate::changelog::Options {
                since: since.as_deref(),
                release: release.as_deref(),
                change: change.as_deref(),
                tag_match,
            },
        ),
        Command::Story(a) => records(args, &s, &snap, Kind::Story, &a.action),
        Command::Layer(a) => records(args, &s, &snap, Kind::Layer, &a.action),
        Command::Wave(a) => records(args, &s, &snap, Kind::Wave, &a.action),
        Command::Release(a) => records(args, &s, &snap, Kind::Release, &a.action),
        Command::Change(a) => records(args, &s, &snap, Kind::Change, &a.action),
        Command::Decision(a) => records(args, &s, &snap, Kind::Decision, &a.action),
        Command::Roadmap(a) => records(args, &s, &snap, Kind::Roadmap, &a.action),
        Command::Lesson(a) => records(args, &s, &snap, Kind::Lesson, &a.action),
        Command::Rule(a) => records(args, &s, &snap, Kind::Rule, &a.action),
        Command::Gate(a) => records(args, &s, &snap, Kind::Gate, &a.action),
        Command::Reflect {
            command: crate::cli::Reflect::Propose(i),
        } => records(
            args,
            &s,
            &snap,
            Kind::Rule,
            &RecordAction::New(crate::cli::Input {
                file: i.file.clone(),
            }),
        ),
        Command::Verify { command } => workflow::verify(args, &s, &snap, command),
        Command::Evidence {
            command: crate::cli::Evidence::Verify { id },
        } => workflow::verify_evidence(&s, &snap, id),
        Command::Dispatch { command } => workflow::dispatch(args, &s, &snap, command),
        Command::Worktree { command } => workflow::worktree(args, &s, &snap, command),
        Command::Attempt { command } => workflow::attempt(args, &s, &snap, command),
        Command::Review { command } => workflow::review(args, &s, &snap, command),
        Command::Deliver { command } => workflow::deliver(args, &s, &snap, command),
        Command::Spec { command } => spec::run(args, &s, &snap, command),
        _ => Err(Error::input("Unsupported command combination")),
    }
}
pub fn save(
    s: &Store,
    snap: &Snapshot,
    records: Vec<Record>,
    extra: BTreeMap<String, Option<String>>,
    dry_run: bool,
) -> Result<Outcome> {
    s.check_version()?;
    // Validate records under a config written in this same transaction, while
    // retaining the original Store for optimistic source/concurrency checks.
    let proposed = if let Some(config) = extra.get(".aep/config.toml") {
        let config = config
            .as_ref()
            .ok_or_else(|| Error::input("Cannot delete configuration"))?;
        let config: aep_core::Config =
            toml::from_str(config).map_err(|e| Error::input(e.to_string()))?;
        let proposed = Store::with_config(s.root.clone(), config)?;
        if !aep_core::cli_version_compatible(&proposed.config.cli_version)
            || proposed.config.schema_version != aep_core::SCHEMA
        {
            return Err(Error::unsupported(
                "Configuration requires an unsupported release/schema",
            ));
        }
        if proposed.roots() != s.roots() {
            return Err(Error::input(
                "Transaction store roots changed; configure roots before generating a new plan",
            ));
        }
        Some(proposed)
    } else {
        None
    };
    let validation_config = proposed
        .as_ref()
        .map(|store| &store.config)
        .unwrap_or(&s.config);
    let mut candidate = snap.records.clone();
    let mut writes = extra;
    let mut ids = vec![];
    let mut transitions = vec![];
    for mut r in records {
        let previous = candidate.iter().find(|old| old.id == r.id).cloned();
        if let Some(old) = candidate.iter_mut().find(|old| old.id == r.id) {
            if old.kind != r.kind {
                return Err(Error::input("Record kind cannot change"));
            }
            if old.revision() == r.revision() {
                continue;
            }
            r.created_at = old.created_at.clone();
            r.updated_at = Some(now());
            *old = r.clone();
        } else {
            candidate.push(r.clone());
        }
        transitions.push(json!({"id":r.id,"kind":r.kind,"from":previous.as_ref().map(|r| &r.status),"to":r.status,"before_revision":previous.as_ref().map(Record::revision),"after_revision":r.revision()}));
        ids.push(r.id.clone());
        writes.insert(s.record_path(r.kind, &r.id)?, Some(s.record_bytes(&r)?));
    }
    let diagnostics = validate(&candidate, validation_config);
    if !diagnostics.is_empty() {
        return Err(Error::new(
            "validation",
            serde_json::to_string(&diagnostics)?,
            1,
        ));
    }
    if !ids.is_empty() {
        let mut event = Record::new(Kind::Event, &unique_id("event"), "Records updated");
        event.status = "recorded".into();
        event.description = NOTE.get().cloned().unwrap_or_default();
        event.refs = ids.clone();
        event.set("transitions", json!(transitions));
        event.set("recorded_at", now());
        event.set(
            "revisions",
            json!(
                candidate
                    .iter()
                    .filter(|r| ids.contains(&r.id))
                    .map(|r| (&r.id, r.revision()))
                    .collect::<BTreeMap<_, _>>()
            ),
        );
        writes.insert(
            s.record_path(event.kind, &event.id)?,
            Some(s.record_bytes(&event)?),
        );
    }
    let plan = s.plan(snap, writes)?;
    let changed = !plan.changes.is_empty();
    if !dry_run {
        s.apply(&plan)?;
    }
    let mut out = Outcome::ok(
        json!({"operation_id":plan.id,"source_revision":plan.source_revision,"records":ids,"files":plan.changes.iter().map(|c|&c.path).collect::<Vec<_>>(),"dry_run":dry_run}),
    );
    out.changed = changed && !dry_run;
    Ok(out)
}
fn init(args: &Cli, claude: bool) -> Result<Outcome> {
    let s = match Store::open(&args.root) {
        Ok(s) => s,
        Err(e) if e.code == "prerequisite" => Store::uninitialized(&args.root)?,
        Err(e) => return Err(e),
    };
    let snap = s.snapshot()?;
    let files = initial_files(&s, &snap, claude)?;
    save(&s, &snap, vec![], files, args.dry_run)
}
pub const EMPTY_RULES_INDEX: &str = "# Project rules\n\nProject-specific maintenance rules belong here. Index each rule by task or path, purpose, and file. Add code, testing, package, DevOps, and release rules when the project needs them. Link executable settings instead of duplicating command flags.\n";
pub fn initial_files(
    s: &Store,
    snap: &Snapshot,
    claude: bool,
) -> Result<BTreeMap<String, Option<String>>> {
    let mut files = BTreeMap::new();
    if !snap.files.contains_key(".aep/config.toml") {
        files.insert(
            ".aep/config.toml".into(),
            Some(toml::to_string_pretty(&s.config).map_err(|e| Error::input(e.to_string()))?),
        );
    }
    let index = format!("{}/README.md", s.config.stores.rules);
    if !snap.files.contains_key(&index) {
        files.insert(index, Some(EMPTY_RULES_INDEX.into()));
    }
    let entry = guidance::asset("templates/AGENTS.md")?
        .replace("project-rules/", &format!("{}/", s.config.stores.rules));
    let agents = read_optional(&contained(&s.root, "AGENTS.md")?)?;
    // Retained legacy sources no longer make a project legacy once a migration
    // receipt exists: native stores own the workflow and the v4 route may be gone.
    let migrated = snap
        .records
        .iter()
        .any(|r| r.kind == Kind::Import && r.text("migration") == Some("v4-context"));
    let legacy = !migrated
        && ([
            "product-context.yaml",
            "product",
            "project-convention",
            "lessons-learned",
        ]
        .iter()
        .any(|p| s.root.join(p).exists())
            || agents.as_ref().is_some_and(|old| {
                old.contains("aep-agents-template: v4") || old.contains("/aep-")
            }));
    // A fresh project gets the short entrypoint and no version route; the route
    // exists only where legacy (v4) instructions must stay scoped until migration.
    let merged = match agents {
        None if !legacy => entry,
        None => version_route(s, "", "v4")?,
        Some(old) if old.contains("<!-- aep-version-route: start -->") => old,
        Some(old) if legacy => version_route(s, &old, "v4")?,
        Some(old) if old.contains("aep --skill") => old,
        Some(old) => format!(
            "{}\n{}",
            entry.trim_start_matches("# AGENTS.md\n").trim_start(),
            old
        ),
    };
    files.insert("AGENTS.md".into(), Some(merged));
    if claude {
        let previous = read_optional(&contained(&s.root, "CLAUDE.md")?)?.unwrap_or_default();
        if !previous.lines().any(|l| l.trim() == "@AGENTS.md") {
            files.insert(
                "CLAUDE.md".into(),
                Some(format!(
                    "{}{}@AGENTS.md\n",
                    previous,
                    if previous.is_empty() || previous.ends_with('\n') {
                        ""
                    } else {
                        "\n"
                    }
                )),
            );
        }
    }
    let mut ignore = read_optional(&contained(&s.root, ".gitignore")?)?.unwrap_or_default();
    for pattern in [".aep/*", "!.aep/config.toml"] {
        if !ignore.lines().any(|line| line == pattern) {
            if !ignore.is_empty() && !ignore.ends_with('\n') {
                ignore.push('\n');
            }
            ignore.push_str(pattern);
            ignore.push('\n');
        }
    }
    files.insert(".gitignore".into(), Some(ignore));
    Ok(files)
}
/// The route is a small explicit workflow choice, independent of the binary pin.
pub fn version_route(s: &Store, previous: &str, default: &str) -> Result<String> {
    let start = "<!-- aep-version-route: start -->";
    let end = "<!-- aep-version-route: end -->";
    let route = guidance::asset("templates/entrypoint.md")?
        .replace("AEP default: v5", &format!("AEP default: {default}"))
        .replace("project-rules/", &format!("{}/", s.config.stores.rules));
    if let Some(begin) = previous.find(start) {
        let finish = previous[begin..]
            .find(end)
            .ok_or_else(|| Error::input("Incomplete AEP version route"))?
            + begin
            + end.len();
        return Ok(format!(
            "{}{}{}",
            &previous[..begin],
            route.trim_end(),
            &previous[finish..]
        ));
    }
    Ok(format!("{}\n{}", route, previous))
}
fn doctor(args: &Cli) -> Result<Outcome> {
    fn available(program: &str) -> bool {
        std::env::var_os("PATH").is_some_and(|paths| {
            std::env::split_paths(&paths).any(|path| {
                let path = path.join(program);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    path.metadata()
                        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                }
                #[cfg(not(unix))]
                {
                    path.is_file()
                }
            })
        })
    }
    let git_version = workflow::execute(&["git".into(), "--version".into()], &args.root, 5)
        .ok()
        .filter(|r| r.code == Some(0))
        .map(|r| r.stdout.trim().to_string());
    let project = Store::open(&args.root);
    let detail = match &project {
        Ok(s) => {
            json!({"root":s.root,"config":s.config,"compatible":s.check_version().is_ok(),"recovery_required":s.recovery()?.is_some()})
        }
        Err(e) => json!({"diagnostic":e}),
    };
    let configured = project.as_ref().is_ok_and(|s| s.check_version().is_ok());
    let native_platform = cfg!(any(target_os = "linux", target_os = "macos"));
    Ok(Outcome::ok(
        json!({"cli_version":aep_core::VERSION,"schema_version":aep_core::SCHEMA,"guidance_digest":guidance::bundle_digest(),"git":git_version,"project":detail,"platform":{"os":std::env::consts::OS,"arch":std::env::consts::ARCH,"native_target":native_platform},"capabilities":{
            "skills":{"available":true,"requires":[]},
            "records":{"available":configured,"requires":["compatible initialized Git project"]},
            "worktrees":{"available":configured && git_version.is_some() && native_platform,"requires":["Git","Linux or macOS","committed design and dependency integrations"]},
            "verify":{"available":configured && native_platform,"requires":["bound candidate worktree","configured project commands and their toolchains"]},
            "github_delivery":{"executable_present":available("gh"),"requires":["gh","repository authentication","current checks and review"],"authentication_checked":false}
        },"llm_required":false}),
    ))
}
pub fn check(s: &Store, snap: &Snapshot) -> Result<Outcome> {
    let mut diagnostics: Vec<Value> = validate(&snap.records, &s.config)
        .iter()
        .map(|d| json!(d))
        .collect();
    if let Err(e) = s.check_version() {
        diagnostics.push(json!(e));
    }
    for r in &snap.records {
        for path in &r.paths {
            if let Err(e) = contained(&s.root, path) {
                diagnostics.push(json!({"record":r.id,"code":e.code,"message":e.message}));
            }
        }
    }
    for d in spec::check_all(s, snap)? {
        diagnostics.push(d);
    }
    let errors: Vec<Value> = diagnostics
        .iter()
        .filter(|d| d["severity"] != "warning")
        .cloned()
        .collect();
    let warnings: Vec<Value> = aep_core::advisories(&snap.records)
        .iter()
        .chain(aep_core::config_advisories(&s.config).iter())
        .map(|d| json!(d))
        .collect();
    diagnostics.extend(warnings.iter().cloned());
    let mut out = Outcome::ok(
        json!({"revision":snap.revision,"records":snap.records.len(),"pass":errors.is_empty(),"warnings":warnings.len(),"diagnostics":diagnostics}),
    );
    if !errors.is_empty() {
        out.exit_code = 1;
        out.diagnostics = errors;
    }
    Ok(out)
}
fn context(s: &Store, snap: &Snapshot, id: &str, sources: &[String]) -> Result<Outcome> {
    let subject = id.to_string();
    let mut pending = vec![subject.clone()];
    let mut seen = BTreeSet::new();
    let mut records = vec![];
    let mut unknowns = vec![];
    while let Some(id) = pending.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        match snap.get(&id) {
            Ok(r) => {
                pending.extend(r.links().iter().map(|s| s.to_string()));
                // A cancelled record names its replacement in data, not refs.
                pending.extend(r.text("replaced_by").map(str::to_string));
                pending.extend(workflow::referring_decisions(snap, &r.id));
                // Incoming edges are followed for the subject only; reached
                // records expand through their own links, so a container's
                // members do not pull every sibling of every imported layer.
                if r.id == subject {
                    pending.extend(workflow::incoming_context(snap, &r.id));
                }
                records.push(record_json(r));
            }
            Err(_) => unknowns.push(id),
        }
    }
    let mut files = vec![];
    for source in sources {
        let path = contained(&s.root, source)?;
        let text = std::fs::read_to_string(path)?;
        if text.len() > 1024 * 1024 {
            return Err(Error::input(
                "Context source exceeds 1 MiB; narrow the source",
            ));
        }
        files.push(json!({"path":source,"digest":digest(&text),"content":text}));
    }
    Ok(Outcome::ok(
        json!({"repository":s.root,"head":git(&s.root,&["rev-parse","HEAD"]).ok(),"revision":snap.revision,"subject":id,"progress":snap.get(id).ok().filter(|r| matches!(r.kind, Kind::Roadmap | Kind::Layer | Kind::Wave)).map(|r| aep_core::progress(r, &snap.records)),"records":records,"sources":files,"missing_references":unknowns,"scope":"Explicit record links, container members, lessons and releases that refer here, incoming accepted decisions, and requested files; agent reconciles intent and selects additional context"}),
    ))
}
fn records(
    args: &Cli,
    s: &Store,
    snap: &Snapshot,
    kind: Kind,
    action: &RecordAction,
) -> Result<Outcome> {
    match action {
        RecordAction::List => {
            return Ok(Outcome::ok(json!(
                snap.records
                    .iter()
                    .filter(|r| r.kind == kind)
                    .map(record_json)
                    .collect::<Vec<_>>()
            )));
        }
        RecordAction::Show { id } => {
            return Ok(Outcome::ok(record_json(&subject(snap, id, kind)?)));
        }
        RecordAction::Find { query } => {
            let needle = query.to_lowercase();
            let mut matches: Vec<Value> = snap
                .records
                .iter()
                .filter(|r| {
                    r.kind == kind
                        && format!("{} {}", r.title, r.description)
                            .to_lowercase()
                            .contains(&needle)
                })
                .map(record_json)
                .collect();
            if kind == Kind::Lesson {
                for (path, content) in snap.files.iter().filter(|(p, text)| {
                    p.starts_with(&format!("{}/", s.config.stores.lessons))
                        && !snap
                            .records
                            .iter()
                            .filter(|r| r.kind == Kind::Lesson)
                            .any(|r| {
                                s.record_path(r.kind, &r.id)
                                    .as_ref()
                                    .is_ok_and(|path| path == *p)
                            })
                        && text.to_lowercase().contains(&needle)
                }) {
                    matches.push(json!({"kind":"imported_lesson_source","source":path,"digest":digest(content),"content":content,"occurred_at":null}));
                }
            }
            return Ok(Outcome::ok(json!(matches)));
        }
        RecordAction::Check { id: None } => return check(s, snap),
        RecordAction::Check { id: Some(id) } if kind == Kind::Roadmap => {
            return roadmap_check(snap, &subject(snap, id, kind)?);
        }
        RecordAction::Check { id: Some(_) } => {
            return Err(Error::input(format!(
                "aep {} check takes no ID; only aep roadmap check <ID> reports a record's linked work",
                kind.name()
            )));
        }
        RecordAction::Promote {
            id,
            environment,
            by,
        } if kind == Kind::Release => {
            return workflow::promote_release(args, s, snap, id, environment, by);
        }
        RecordAction::Reconcile {
            id,
            commit,
            by,
            outside_aep,
        } if kind == Kind::Story => {
            return workflow::reconcile_import(args, s, snap, id, commit, by, *outside_aep);
        }
        RecordAction::Evaluate { id } if kind == Kind::Gate => {
            return workflow::evaluate_gate(args, s, snap, id);
        }
        _ => {}
    }
    let record = match action {
        RecordAction::Reopen { id } if kind == Kind::Story => {
            let mut r = subject(snap, id, kind)?;
            if !["integrated", "released", "imported", "cancelled"].contains(&r.status.as_str()) {
                return Err(Error::blocked(
                    "Reopen requires a completed, imported, or cancelled story",
                ));
            }
            if r.status == "cancelled" {
                // A cancelled change or container is final, and a cancelled
                // story cannot be edited to leave it; the work returns as a
                // new story instead.
                for other in [&r.layer, &r.wave, &r.release]
                    .into_iter()
                    .flatten()
                    .map(String::as_str)
                    .chain(r.change_ids())
                {
                    if snap.get(other).is_ok_and(|c| c.status == "cancelled") {
                        return Err(Error::blocked(format!(
                            "{id} belongs to cancelled {other}, which is final; create a new story for this work"
                        )));
                    }
                }
                r.data.remove("cancelled_by");
                r.data.remove("replaced_by");
            }
            if let Some(Value::String(delivery)) = r.data.remove("delivery") {
                r.refs.push(delivery);
            }
            r.data.remove("pr_url");
            r.status = "pending".into();
            r
        }

        RecordAction::New(i) | RecordAction::Record(i) => {
            return create(args, s, snap, Some(kind), &i.file);
        }
        RecordAction::Update { id, file, expect } => {
            let old = snap.get(id)?;
            if old.kind != kind {
                return Err(Error::input("Record kind mismatch"));
            }
            if old.revision() != *expect {
                return Err(Error::conflict("Record revision changed"));
            }
            let r: Record = input(file)?;
            let mut mismatches = Vec::new();
            if r.id != *id {
                mismatches.push(format!("id (expected {:?}, got {:?})", id, r.id));
            }
            if r.kind != kind {
                mismatches.push(format!("kind (expected {:?}, got {:?})", kind, r.kind));
            }
            if r.status != old.status {
                mismatches.push(format!(
                    "status (expected {:?}, got {:?})",
                    old.status, r.status
                ));
            }
            if r.created_at != old.created_at {
                match (&old.created_at, &r.created_at) {
                    (Some(_), None) => mismatches.push("created_at (missing)".into()),
                    (expected, got) => mismatches.push(format!(
                        "created_at (expected {:?}, got {:?})",
                        expected, got
                    )),
                }
            }
            if !mismatches.is_empty() {
                return Err(Error::input(format!(
                    "Update preserves ID, kind, status, and creation time: {}",
                    mismatches.join(", ")
                )));
            }
            if !["pending", "draft"].contains(&old.status.as_str()) {
                return Err(Error::blocked(
                    "Accepted records are immutable. For a context correction, create and accept a decision whose refs include this record; inspect aep context <id> --json. Changed acceptance or implementation scope needs a new change/story. See aep --skill design --ref records",
                ));
            }
            r
        }
        RecordAction::Accept { id, by }
            if [Kind::Change, Kind::Decision, Kind::Roadmap].contains(&kind) =>
        {
            let mut r = subject(snap, id, kind)?;
            if !["pending", "draft"].contains(&r.status.as_str())
                || r.description.trim().is_empty()
                || by.trim().is_empty()
            {
                return Err(Error::blocked(
                    "Acceptance requires a draft, design content, and attribution",
                ));
            }
            if kind == Kind::Change {
                spec::validate_change(s, snap, &r)?;
            }
            r.status = "accepted".into();
            r.set("accepted_by", by.clone());
            r.set("acceptance_class", "attributed_decision");
            r
        }
        RecordAction::Supersede { id, by } if [Kind::Decision, Kind::Roadmap].contains(&kind) => {
            let mut r = subject(snap, id, kind)?;
            let next = subject(snap, by, kind)?;
            if r.id == next.id || next.status != "accepted" {
                return Err(Error::blocked(
                    "Superseding record must be a different accepted decision",
                ));
            }
            r.status = "superseded".into();
            r.refs.push(by.clone());
            r.set("superseded_by", by.clone());
            r
        }
        RecordAction::Cancel {
            id,
            by,
            replaced_by,
        } if [Kind::Story, Kind::Change, Kind::Layer].contains(&kind) => {
            cancel(snap, kind, id, by, replaced_by.as_deref())?
        }
        RecordAction::Close { id } if kind == Kind::Change => {
            let mut r = subject(snap, id, kind)?;
            // Cancelled stories never ship; the rest must all be integrated.
            let stories: Vec<_> = snap
                .records
                .iter()
                .filter(|x| x.change_ids().contains(&id.as_str()) && x.status != "cancelled")
                .collect();
            if stories.is_empty()
                || stories
                    .iter()
                    .any(|x| !["integrated", "released"].contains(&x.status.as_str()))
                || r.status != "published"
            {
                return Err(Error::blocked(
                    "Close requires published specifications and integrated linked stories",
                ));
            }
            r.status = "closed".into();
            r
        }
        RecordAction::Adopt { id, by, evidence } if kind == Kind::Rule => {
            let mut r = subject(snap, id, kind)?;
            if !["pending", "draft"].contains(&r.status.as_str())
                || by.trim().is_empty()
                || r.description.trim().is_empty()
            {
                return Err(Error::blocked(
                    "Adoption requires a draft rule and attribution",
                ));
            }
            let path = s.record_path(kind, id)?;
            let current = snap
                .files
                .get(&path)
                .ok_or_else(|| Error::input("Missing proposal source"))?;
            let mut accepted = vec![];
            for evidence_id in evidence {
                let e = subject(snap, evidence_id, Kind::Evidence)?;
                if !s.config.checks.iter().any(|check| {
                    e.text("check_id") == Some(check.id.as_str()) && check.rules.contains(id)
                }) {
                    return Err(Error::blocked(
                        "Check configuration must explicitly name this rule proposal as an evaluation target",
                    ));
                }
                let story = e
                    .refs
                    .iter()
                    .filter_map(|id| snap.get(id).ok())
                    .find(|r| r.kind == Kind::Story)
                    .ok_or_else(|| Error::blocked("Rule validation evidence has no story"))?;
                let (plan, missing, _) = workflow::evidence_requirements(s, snap, story)?;
                if e.status != "pass"
                    || e.text("fingerprint") != Some(plan.fingerprint.as_str())
                    || !missing.is_empty()
                    || !["integrated", "released"].contains(&story.status.as_str())
                {
                    return Err(Error::blocked(
                        "Rule adoption needs current integrated check and review evidence",
                    ));
                }
                if aep_store::git_bytes(&s.root, &["show", &format!("{}:{path}", plan.head)])?
                    .as_slice()
                    != current.as_bytes()
                {
                    return Err(Error::blocked(
                        "Validation candidate does not contain this exact rule proposal",
                    ));
                }
                accepted.push(evidence_id.clone());
            }
            if accepted.is_empty() {
                return Err(Error::blocked(
                    "Supply --evidence for checks that evaluated the committed rule proposal",
                ));
            }
            r.status = "adopted".into();
            r.set("adopted_by", by.clone());
            r.set("proposal_digest", digest(current));
            r.set("adoption_evidence", json!(accepted));
            r.refs.extend(accepted);
            r
        }
        RecordAction::Retire { id } if kind == Kind::Rule => {
            let mut r = subject(snap, id, kind)?;
            r.status = "retired".into();
            r
        }
        _ => {
            return Err(Error::input(format!(
                "aep {kind} does not support {op}; it supports: {list}",
                kind = kind.name(),
                op = action_name(action),
                list = crate::cli::kind_operations(kind.name())
                    .iter()
                    .map(|(name, _)| *name)
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
    };
    save(s, snap, vec![record], BTreeMap::new(), args.dry_run)
}
pub fn subject(snap: &Snapshot, id: &str, kind: Kind) -> Result<Record> {
    let r = snap.get(id)?;
    if r.kind != kind {
        let mut message = format!("{id} is a {}, not a {}", r.kind.name(), kind.name());
        if r.kind == Kind::Roadmap && kind == Kind::Story {
            message.push_str(&format!(
                "; a roadmap record describes direction, and dispatch, verify and deliver work on the stories linked to it (aep roadmap check {id})"
            ));
        }
        return Err(Error::input(message));
    }
    Ok(r.clone())
}
fn action_name(action: &RecordAction) -> &'static str {
    match action {
        RecordAction::Reconcile { .. } => "reconcile",
        RecordAction::Reopen { .. } => "reopen",
        RecordAction::New(_) => "new",
        RecordAction::Record(_) => "record",
        RecordAction::Update { .. } => "update",
        RecordAction::Show { .. } => "show",
        RecordAction::List => "list",
        RecordAction::Accept { .. } => "accept",
        RecordAction::Supersede { .. } => "supersede",
        RecordAction::Close { .. } => "close",
        RecordAction::Cancel { .. } => "cancel",
        RecordAction::Promote { .. } => "promote",
        RecordAction::Adopt { .. } => "adopt",
        RecordAction::Retire { .. } => "retire",
        RecordAction::Evaluate { .. } => "evaluate",
        RecordAction::Find { .. } => "find",
        RecordAction::Check { .. } => "check",
    }
}
/// Cancel a story, change or layer that never delivered anything. Cancelled is
/// a status every 5.0 release already reads; who and why go in `data` and the
/// event note. Refused while live work still depends on the record, because
/// readiness counts a dependency complete only once it is integrated.
fn cancel(
    snap: &Snapshot,
    kind: Kind,
    id: &str,
    by: &str,
    replaced_by: Option<&str>,
) -> Result<Record> {
    let mut r = subject(snap, id, kind)?;
    if by.trim().is_empty() {
        return Err(Error::input("Cancel needs --by naming who decided"));
    }
    if kind == Kind::Story
        && let Some(a) = aep_core::active_attempts(&snap.records)
            .into_iter()
            .find(|a| a.refs.first().map(String::as_str) == Some(id))
    {
        return Err(Error::blocked(format!(
            "{id} has an active attempt {}; end it first (aep attempt recover {} --cancel), then cancel the story",
            a.id, a.id
        )));
    }
    let allowed: &[&str] = match kind {
        Kind::Story => &["draft", "pending", "ready", "blocked"],
        Kind::Change => &["draft", "pending", "accepted"],
        _ => &["draft", "pending"],
    };
    if !allowed.contains(&r.status.as_str()) {
        return Err(Error::blocked(format!(
            "{id} is {}; only a {} {} can be cancelled",
            r.status,
            allowed.join(", "),
            kind.name()
        )));
    }
    let live = |x: &&Record| {
        !["cancelled", "integrated", "released", "superseded"].contains(&x.status.as_str())
    };
    match kind {
        Kind::Story => {}
        Kind::Change => {
            let open: Vec<_> = snap
                .records
                .iter()
                .filter(|x| {
                    x.kind == Kind::Story
                        && x.status != "cancelled"
                        && (x.change_ids().contains(&id) || x.refs.iter().any(|r| r == id))
                })
                .map(|x| x.id.as_str())
                .collect();
            if !open.is_empty() {
                return Err(Error::blocked(format!(
                    "Cancel or relink the stories of {id} first: {}",
                    open.join(", ")
                )));
            }
        }
        _ => {
            let open: Vec<_> = aep_core::container_members(&r, &snap.records)
                .into_iter()
                .filter(|x| x.kind == Kind::Story && x.status != "cancelled")
                .map(|x| x.id.as_str())
                .collect();
            if !open.is_empty() {
                return Err(Error::blocked(format!(
                    "Cancel or move the member stories of {id} first: {}",
                    open.join(", ")
                )));
            }
        }
    }
    // The record and the containers it belongs to: live work depending on any
    // of them would never become ready once this is cancelled.
    // Containers are matched the way readiness expands them (scope_stories),
    // so a story reached through a release's or wave's refs counts too.
    let mut targets: BTreeSet<&str> = BTreeSet::from([id]);
    for c in snap.records.iter().filter(|c| {
        matches!(c.kind, Kind::Layer | Kind::Wave | Kind::Release)
            && (aep_core::scope_stories(std::slice::from_ref(&c.id), &snap.records).contains(id)
                || aep_core::container_members(c, &snap.records)
                    .iter()
                    .any(|m| m.id == id))
    }) {
        targets.insert(&c.id);
    }
    let dependents: Vec<_> = snap
        .records
        .iter()
        .filter(live)
        .filter(|x| x.id != id && x.depends_on.iter().any(|d| targets.contains(d.as_str())))
        .map(|x| x.id.as_str())
        .collect();
    if !dependents.is_empty() {
        targets.remove(id);
        let via = if targets.is_empty() {
            String::new()
        } else {
            format!(
                " (directly or through {})",
                targets.into_iter().collect::<Vec<_>>().join(", ")
            )
        };
        return Err(Error::blocked(format!(
            "{} depend on {id}{via} and would never become ready once it is cancelled; repoint their depends_on (update) or cancel them first",
            dependents.join(", ")
        )));
    }
    if let Some(next) = replaced_by {
        if next == id {
            return Err(Error::input("A record cannot replace itself"));
        }
        snap.get(next)?;
        r.set("replaced_by", next);
    }
    r.status = "cancelled".into();
    r.set("cancelled_by", by);
    Ok(r)
}
/// Report a roadmap record's linked work. Fails (exit 1) when a part, or the
/// record as a whole, has no work linked yet; the project-wide check does not.
fn roadmap_check(snap: &Snapshot, roadmap: &Record) -> Result<Outcome> {
    let progress = aep_core::progress(roadmap, &snap.records);
    let stories: Vec<Value> = progress
        .parts
        .iter()
        .flat_map(|p| p.stories.iter())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter_map(|id| snap.get(id).ok())
        .map(|r| json!({"id":r.id,"title":r.title,"status":r.status,"layer":r.layer}))
        .collect();
    let mut out = Outcome::ok(json!({
        "roadmap": roadmap.id,
        "status": roadmap.status,
        "progress": progress,
        "stories": stories,
        "pass": progress.not_broken_into_work.is_empty(),
    }));
    if !progress.not_broken_into_work.is_empty() {
        out.exit_code = 1;
        out.diagnostics = progress
            .not_broken_into_work
            .iter()
            .map(|part| json!({"code":"no_work_linked","severity":"error","record":part,"message":format!("{part} has no open stories linked yet (none, or only cancelled ones); add stories (directly, or through a layer or change) before calling this direction delivered")}))
            .collect();
    }
    Ok(out)
}
/// Derived progress of every roadmap record that is still current.
pub fn roadmap_progress(snap: &Snapshot) -> Vec<Value> {
    snap.records
        .iter()
        .filter(|r| r.kind == Kind::Roadmap && !["superseded", "cancelled"].contains(&r.status.as_str()))
        .map(|r| json!({"id":r.id,"title":r.title,"status":r.status,"progress":aep_core::progress(r, &snap.records)}))
        .collect()
}
/// Create the records in an input file (one, or a batch) in one transaction,
/// reporting any IDs that were allocated.
fn create(
    args: &Cli,
    s: &Store,
    snap: &Snapshot,
    kind: Option<Kind>,
    file: &Path,
) -> Result<Outcome> {
    let inputs = crate::create::read_inputs(file)?;
    let explicit: BTreeSet<String> = inputs
        .iter()
        .filter_map(|v| v.get("id").and_then(Value::as_str).map(str::to_string))
        .collect();
    let records = crate::create::new_records(snap, kind, inputs)?;
    let allocated: Vec<String> = records
        .iter()
        .filter(|r| !explicit.contains(&r.id))
        .map(|r| r.id.clone())
        .collect();
    let mut out = save(s, snap, records, BTreeMap::new(), args.dry_run)?;
    if !allocated.is_empty() {
        out.data["allocated"] = json!(allocated);
    }
    Ok(out)
}
