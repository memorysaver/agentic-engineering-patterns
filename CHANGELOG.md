# Changelog

All notable changes to AEP are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and releases use
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Native CLI releases use the Cargo workspace version and include their embedded
instructions. The optional legacy plugin uses `metadata.version` in
[`.claude-plugin/marketplace.json`](.claude-plugin/marketplace.json). Each version
change ships with a matching entry here. Add development work under
`[Unreleased]`; move it to a dated version entry when publishing the matching tag.
See [project release rules](project-rules/release.md).

This file records AEP releases. A downstream project's ledger records its own
product work, integration evidence, and release history.

## [Unreleased]

## [5.1.0] — 2026-12-19

5.1 makes AEP's records stay correct once they leave the machine that wrote them. Attempts no longer carry local paths, worktrees appear when work starts, and a check can prove it ran on CI for exactly the candidate commit.

**Upgrading from 5.0.x:** AEP refuses to write to a project whose pin differs in major or minor version, so a 5.1 CLI does not write to a project pinned to 5.0.x, and once the pin says 5.1 a 5.0.x CLI does not write to it either. Everyone working in the repository upgrades together. Install 5.1.0, change `cli_version = "5.0.5"` (or your 5.0.x) to `cli_version = "5.1.0"` in `.aep/config.toml`, run `aep attempt clear-paths --dry-run` and then `aep attempt clear-paths`, and commit both. Step by step: [5.0 to 5.1](docs/workflow/aep-v5-migration.md#50-to-51).

- **Records carry no machine-local path:** `aep dispatch start` and `aep story reconcile` no longer write the attempt's `worktree` path or the shared `store` path into the committed attempt record. AEP finds an attempt's worktree as the checkout that has the attempt's branch, so records keep working in another clone, on another machine, or after `git worktree move`. Paths written by 5.0.x are still read when no checkout has the branch, and a missing worktree is reported with its branch name. (#115)
- **`aep attempt clear-paths`:** removes the `worktree` and `store` paths that 5.0.x wrote into attempt records, as one transaction; `--dry-run` lists what would change. Read commands never rewrite records, and captured check output and Git history are left as recorded. (#115)
- **`aep check` warns about local paths:** a home-directory or Windows drive path in any record field is reported as a `local_path` warning naming the fields; it does not fail the check. Output captured from check runs is not reported. (#115)
- **Worktrees are created when work needs them:** `aep dispatch start` records the claim's base and branch and creates no worktree unless `--worktree` is given. `aep worktree create --attempt <id> [--path <dir>]` creates it when work starts and returns the launch request; `aep attempt record <id> --status running` creates it too. A claim cancelled before work starts leaves no worktree or branch. `aep story reconcile` (also `--outside-aep`) no longer creates a worktree and branch for the inspection attempt; `aep verify run` creates it at the inspected commit if verification is ever run. An existing branch is always checked out as it is, so a worktree can be recreated in another clone without losing work. `aep eval` now matches attempt worktrees to running attempts by branch. (#116)
- **Native CI provenance for GitHub and GitLab:** a check can carry a `provenance` policy instead of a command. `aep verify run` asks GitHub (through `gh api`) or GitLab, including self-managed hosts (through `glab api`), whether the named job succeeded in the latest run or pipeline for exactly the candidate commit, and records the run, attempt, job and a digest of the answer under the evidence's `provenance`. The candidate may not change the CI configuration that judges it, including GitLab local includes. A project verifier (`provider = "command"`) covers other services at a lower, recorded assurance. GitLab merged results pipelines, merge trains, child and downstream pipelines, and includes from outside the repository are not covered; `aep --skill project --ref verification-setup` lists what AEP reports for each and what to use instead. (#111)
- **`aep evidence verify <id>`:** asks the CI service again and reports whether it still confirms the recorded result; `aep release promote` does this for every member and refuses when it does not. Gate evaluation stays offline. (#111)
- **`require_provenance_for`:** a policy that stops counting evidence for an environment unless it carries CI provenance; `aep check` warns when no check can produce it. (#111)
- **Roadmap and docs:** the roadmap now matches what has shipped through 5.0.5 and sets 5.1 to records you can carry and trust (#115, #116, #111). Notes from private downstream projects were removed from the published audits, lessons and examples.

## [5.0.5] — 2026-12-17

5.0.5 unblocks work that landed in a different order or outside AEP. Nothing new is stored outside existing records' data, so a 5.0.4 CLI still reads every project 5.0.5 writes.

- **`aep attempt refresh-base`:** after rebasing an attempt onto the integration branch's new tip, record that tip as the attempt's base so verification compares the candidate with it. It checks the attempt's head and revision, that the target is the integration branch (or a remote-tracking branch such as `origin/main` for a PR) at exactly that commit, that every changed path is inside the story, and that the accepted contract is unchanged; otherwise it writes nothing. Old checks and reviews stop counting. `aep deliver plan` reports whether a local merge would fast-forward, and the stale-base refusals of `deliver merge` (local and PR) and of `verify plan` name the command. (#112)
- **`aep story reconcile --outside-aep`:** record a native pending or ready story that was built outside AEP, for example by a hand-made commit on the integration branch, after inspecting the code. The commit must be in the integration history and change the story's paths, and the story must have no active attempt. `aep changelog` notes it as integrated outside AEP. (#110)
- **Check commands see the candidate:** `aep verify run` passes `AEP_STORY`, `AEP_ATTEMPT`, `AEP_HEAD`, `AEP_FINGERPRINT` and `AEP_CHECK` to every check. The verification-setup reference explains that a check's `environment` is a label, not proof, and how to make a check confirm a CI run for exactly that commit. (#111)
- **Guidance:** the deliver skill and Git reference cover rebasing and refreshing an attempt; the migrate skill and records reference cover `--outside-aep`.

## [5.0.4] — 2026-12-04

- **`aep changelog`:** drafts release notes from integrated stories, grouped by change in Git history order, as Markdown to paste under a release heading (`--json` for the structured form). By default it covers the work since the latest `v*` tag reachable from `HEAD`; `--since`, `--release`, `--change` and `--match` narrow it. Unverified or imported integrations carry a note, and stories on another branch, with a commit missing locally, or reopened after integration are listed as left out instead of vanishing. It reads records and local Git only; `CHANGELOG.md` stays the project's own file.
- **Design skill, reframe reference:** `aep --skill design --ref reframe` turns every new feature request into the field's terms before the contract is written. Bug fixes, refactoring, documentation, platform work and research skip it by default, and the person can ask to skip it; a skip is stated in one line. It first restates the request in one or two sentences and waits for the person to confirm or correct it, then names the candidate problems, 8 to 12 terms ranked by how much each changes what gets built, neighbouring fields and missing concerns, and rewrites the request as the change's description. Adapted from the MIT-licensed `reframe` skill of pstack (github.com/cursor/plugins); the reference carries its notice.

## [5.0.3] — 2026-12-04

5.0.3 lets you finish what you started: progress on roadmap records, cancelling planned work that will not be built, and help that fits each record kind. Nothing new is stored: a 5.0.2 CLI still reads every project 5.0.3 writes.

- **Roadmap progress, derived when read.** A roadmap record states direction; its work is the stories reached through its `refs` (layers, waves, releases, changes or stories). `aep status` gains a Roadmap section, and `aep context <roadmap-or-layer>` gains a progress summary. Each record reads as `not broken into work yet`, `not started`, `in progress` or `delivered`. Delivered means every linked story that is not cancelled is integrated with a verified tree, and every referenced part has work. The roadmap record keeps its own status, and an early direction with no stories passes `aep check`. (#51)
- **`aep roadmap check <ID>`** lists the record's linked parts and stories and exits 1 while a part has no work linked yet. Without an ID it is still the project check.
- **Cancel planned work:** `aep story|change|layer cancel <ID> --by <who> [--replaced-by <id>]`, with `--note` for the reason. It sets the existing `cancelled` status and keeps the record and its history. (#44)
  - It refuses while an attempt is active, or while live work depends on the record (directly or through its layer, wave or release), and names that work.
  - Cancel stories first, then their change and layer.
  - A cancelled change is no longer checked against published specifications, so a replaced contract stops failing `aep check`.
  - `spec publish`, `change close`, `release promote` and `gate evaluate` skip cancelled stories, but still need at least one integrated story.
  - `aep story reopen` undoes a story cancellation and clears its cancellation fields, unless the story's change or container was cancelled too; a cancelled change or layer is final.
- **Attempts:** ending an attempt (`attempt recover --cancel`, `attempt record --status cancelled|failed`) returns its story to pending only when the story is in progress; an integrated story is no longer reopened. An attempt whose story is integrated, released or cancelled no longer holds a `max_parallel` slot, and the capacity reason names the attempts holding the slots. (#45)
- **Help per record kind:** each kind's `--help` lists only the operations it supports, with descriptions for that kind, and `--by` is described on accept and supersede. Calling an unsupported operation names the ones the kind supports. `aep --help` lists `runbook`. (#52, #64, #94)
- **Clearer kind errors:** `RM-1 is a roadmap, not a story`. Passing a roadmap record where a story is expected also points to `aep roadmap check`. (#89)
- **Guidance:** the roadmap skill, records reference and entry skill cover roadmap-versus-story, progress, cancellation, and documentation-only work that needs no story. (#88, #97)
- **`aep brief`:** a read-only view for an agent returning to a project, built from AEP records, readiness and local Git state. It shows:
  - where the project stands: branch and uncommitted files, stories, roadmap progress, the `aep check` result;
  - drafts awaiting acceptance;
  - the next step: resume an attempt, start a ready story, publish or close a change, or the first blocker;
  - the latest decisions with the note recorded when they were accepted.
- **Batch input:** `--file` accepts several records, as `---`-separated YAML documents or a JSON array. They are validated as one set, so they may refer to each other, and are written in one transaction with one event, or not at all; `--dry-run` previews them the same way. `aep new --file` takes any mix of kinds. (#54, #87, #90)
- **ID allocation:** a record input without `id` gets the next free number for its kind, keeping its prefix and zero-padding, and the allocated IDs are printed. A missing `kind` defaults to the command's kind. (#91)

## [5.0.2] — 2026-12-04

5.0.2 changes how AEP is installed and lets a patch release open projects pinned to another patch of the same minor release. Commands and records are unchanged.

- Install with npm straight from a GitHub tag, no npm registry: `npm i -g github:memorysaver/agentic-engineering-patterns#v5.0.2`, or run once with `npx github:memorysaver/agentic-engineering-patterns#v5.0.2 --help`. The package is a dependency-free Node.js launcher (`bin/aep.mjs`); on first run it downloads the release archive for its own version and platform, checks the published SHA-256, caches the binary and runs it. Prebuilt binaries remain Linux x86_64 and macOS Apple Silicon; other platforms get a message pointing to the source build.
- `scripts/install.sh` (curl) and `cargo install` from source keep working as alternatives.
- The deferred dashboard Bun workspace moves from the repository root into `dashboard/`, so the root `package.json` can be the npm package.
- CI checks that the Cargo workspace version, `package.json` and this changelog agree, and installs the launcher with npm on Linux and macOS.
- A project's `cli_version` pin in `.aep/config.toml` now accepts any CLI with the same major and minor version: a 5.0.2 CLI opens a project pinned to 5.0.1, and the reverse, with no config edit. A different minor or major version, or a prerelease pin, still has to match exactly, as before. `aep doctor` reports `compatible` accordingly.

## [5.0.1] — 2026-11-02

- Retire OpenSpec commands, profile configuration, import/export and reference CLI execution; use native specification records.
- Add a Better-T-Stack / Vite+ web scaffold procedure with local runtime, checks and an automated smoke test.

- Release the standalone native CLI as stable; the optional v4 plugin keeps its independent version.
- Add typed runbooks, a six-step bug-fix runbook, four engineering principles, attempt-scoped guidance read receipts and `aep runbook check`. Existing project rules, ledger and lesson stores remain unchanged.

- Add `aep eval`, a neutral, read-only observation of a project's engineering process: `eval snapshot` collects structural facts (records, verification policy, reviews, deliveries, Git state, legacy residue, CI, secret scanning) into `~/.aep/eval/<project>/<run>/`; `eval report` applies fixed rules that name the practice behind each finding; `eval record` stores observer findings with notes; `eval list`/`show` read runs; `eval watch` starts a separate observer agent under Herdr with the new ninth built-in skill `eval`. `aep eval init` writes the machine-level `~/.aep/config.toml`; the installer's default home moves to `~/.aep`. Nothing is written into the observed project.

- After migration, a project may remove its installed v4 skills and replace the `AGENTS.md` route with the plain `aep --skill` entrypoint: `aep migrate verify` accepts either form, and `aep init` no longer treats a project with a migration receipt as legacy, so it does not reintroduce a v4 route. Retained legacy sources listed in the migration receipt still need to stay unchanged.

- `aep init` in a fresh project writes a two-sentence `AGENTS.md` (read `README.md`, run `aep --skill`) with no version route or v4 wording. An existing `AGENTS.md` only gains that pointer when it lacks one. The explicit v4/v5 route is now written only for detected legacy projects and by migration.

## [5.0.0-preview.1] — 2026-09-18

First native release. `aep` is a single Rust binary with embedded guidance; it replaces the v4 skill bundle as the maintained line. v4.1.0 stays available from its tag and the `v4` branch for existing installs and is being retired; see `docs/decisions/aep-v4-sunset.md`.

- Add `scripts/install.sh`: a `curl | bash` installer that picks the platform archive from the newest v5 GitHub release (or `AEP_VERSION`), verifies the published SHA-256, stores the binary under `~/.local/share/aep/builds/<sha16>/` with a manifest, and switches the `~/.local/bin/aep` link atomically.

- Native release targets are Linux x86_64 and macOS Apple Silicon; the macOS Intel (`x86_64-apple-darwin`) build is no longer produced.

- Record the reason for a write: every command accepts a global `--note <TEXT>`, stored as the description of the event that the write produces, so `aep timeline` and `aep context` show why a record changed without reading Git. Events keep their title, transitions and revisions; a note is optional and is not a verification input.

- Follow incoming edges in `aep context`: a container includes members that set `layer`/`wave`, and a record includes lessons and releases whose `refs` select it. Verification inputs are unchanged. Report a layer or wave without members as an `empty_container` warning from `aep check`; warnings do not fail the check or block writes. Guidance now asks for a release record per environment promotion and for CI/deployment gates to be registered as configured checks.

- Encapsulate a multi-story design in a layer: native roadmap, design, records, status and handoff guidance now say to create the concept's layer (observable outcome, member stories, source decision, design artifact) before its changes and stories, set story `layer`/`wave`, point roadmap `refs` at the layer, and express order through dependencies and waves instead of ordering fields in `data`.

- Add purpose-driven research to native roadmap/design guidance: investigate decision-changing evidence before recommending priorities or benchmarks, invite user feedback, then autonomously maintain canonical product context and carry authorized design/implementation forward. Keep unresolved exploration draft and preserve the eight-skill catalog.

- Publish specifications after context-only changes using fresh checks/review for the same confirmed integration tree, retaining the original delivery receipt and recording both fingerprints. Avoid reopening and remerging unchanged code solely to refresh publication evidence.
- Report integrated stories as awaiting closure rather than eligible for another delivery; apply local action prerequisites to dry runs. Record AEP executable digests on verification, review, delivery and publication evidence, and clarify shared-ledger conflict reconciliation.

- Label bundled and project-owned skills separately in the human catalog, retaining one discovery interface. Clarify reflect-to-project-skill authoring and shared-ledger delivery transport.
- Include incoming accepted decisions and their superseded history in task context, verification fingerprints and dispatch base requirements so later clarifications of immutable records remain discoverable and invalidate stale evidence. Preserve story-scope enforcement.
- Publish changed specifications with a single final newline while preserving untouched document content and no-op publication bytes.

- Carry the requested outcome and existing authorization through native implementation, validation, delivery and closure. Clarify that delivery-plan eligibility is candidate readiness; preserve explicit review/candidate/PR scope and report remaining authorization boundaries.

- Resolve native skill references by catalog name or their exact Markdown link path; show executable reference commands in guidance and errors.

- Redesign the clap CLI for human-readable help, status, context and operation results. Keep complete structured responses behind `--json`; preserve exit codes and mutation behavior. No TUI is added.
- Replace the unreleased `aep skills` command family with `aep --skill [NAME] [--ref NAME]`. The default emits a complete SKILL.md entrypoint; named procedures/references emit exact Markdown without metadata footers. Update active entrypoints and embedded guidance together.

- Exercise isolated adoption in three downstream projects. Preserve binary migration evidence and legacy hold states; map overlapping story/OpenSpec IDs with source-scoped provenance. Record project-specific cutover gaps separately from CLI fixture success.

- Add the native Rust CLI, embedded skill catalog/references, local procedure discovery, short AGENTS.md entrypoint, and tracked project configuration.
- Introduce project-ledger, project-roadmap/decisions, project-rules, and lesson-learned stores with versioned records, graph checks, revision conflicts, and transaction recovery.
- Implement isolated attempts, actual command verification, independent review, gate evaluation, Git/GitHub delivery receipts and reconciliation, specification publication, and evidence-based rule adoption.
- Integrate common OpenSpec 1.12.0 delta/BDD semantics without requiring its CLI. Retain custom context with explicit mapping, and support Git-backed current-context migration.
- Add native CI/release archives, lifecycle/failure fixtures, and independent review observations. Verify the copied executable with only Git on PATH; native archives contain the binary and license, with a separate checksum.
- Focus the 5.0 deliverable on the standalone CLI and embedded guidance. Defer dashboard integration and runtime bundling; inspect native state through status/query/context/timeline JSON. Migration converts old context into native stores.
- Prepare opt-in v5 preview alongside stable v4.1, preserving legacy migration sources and making the selected workflow explicit.
- Center native guidance on context construction, project-owned self verification, and evidence from prototypes; retain independent review when project policy requires it.
- Keep the optional v4.1 plugin distribution at its existing version. Native migration does not relabel old plugin files or update downstream projects automatically.

## [4.1.0] - 2026-09-03

Minor: the execution plane is re-baselined for Claude Fable 5.1 and the instruction
files a downstream receives become a versioned template with an upgrade path. Two
decision documents are the contract:
[`docs/decisions/fable-5-1-behavioral-rebaseline.md`](docs/decisions/fable-5-1-behavioral-rebaseline.md)
(F1–F6) and
[`docs/decisions/project-convention-and-upgrade-path.md`](docs/archive/v4/decisions/project-convention-and-upgrade-path.md)
(P1–P5). Downstream steps are in the shipped
`skills/project-setup/onboard/references/migrations.md`, tracked per release from here on.

### Changed

- **Two evaluator rounds, every tier (F1/F2).** `standard` and `deep` cap at 2; tiers
  differ in dogfood scope, full-suite timing, and judge family — never in round count.
  Round 2 is bought only by a `blocking` finding; `material` findings are fix-and-attest
  (fixed, evidenced in the eval-request addendum, verdict PASS with notes); `polish` still
  buys nothing. The `standard → deep` auto-escalation is removed; a blocking finding still
  open after round 2 is the human gate, whose record proposes the former ladder rungs —
  fresh generator, decompose — as options instead of spending them as rounds. The recovery
  ladder compresses to same fix → re-ground; the "same findings 3+ rounds" stop row is gone.
- **Pinned evaluator effort (F3).** Every evaluator spawn pins the mode's `high` effort
  instead of inheriting the operator's session default (`xhigh` on Claude Code, where an
  eval-response is drafted twice). `evaluator_effort` gains `high`; `default` and `highest`
  stay as deprecated aliases read as `high`, so a v4.0.0-generated recipe still validates.
  The rendered `derive-verification-recipe.sh` template emits `max_rounds: 2` /
  `evaluator_effort: high` (fixtures updated); a re-pin alone does not regenerate it —
  see the migration steps.
- **Evaluator prompt register (F4).** `gen-eval/references/agent-contracts.md`, the
  evaluator's spawn prompt, keeps every contract line and drops the volume: 18 all-caps
  MUST/NEVER lines and `CRITICAL: Score honestly` become plain requirements with reasons.
  `scripts/check-steering.mjs` now scans an explicit allowlist of gen-eval prompt payloads
  beside every `SKILL.md`; the baseline carries their entries.
- **`/aep-launch` bootstrap preamble (F5).** `templates/bootstrap-preamble.md` is prepended
  to every workspace bootstrap: the run is unattended and its stop list is
  `merge-decision-cases.md`, progress claims are checked against tool results before they
  are reported, the story sets the scope and the committed-test footprint.
- **No model-era fossils (F6).** The adw README capability diagram, the workflow
  pattern-catalog routing example (effort on one model, not opus/sonnet), and
  `/aep-workflow`'s sizing rule (duration alone is not a reason to split a context).
- **Corpus pass — F7 archaeology out, F8 one canonical home (all 24 skills).** Every skill
  reviewed against the Fable 5.1 guideline and for restatement inside the story loop. Skill
  text now states current rules without version numbers, PR numbers, incident IDs, or
  downstream project names (61 → 12 such phrases; the rest are ordinary English); protocols
  canonical in one file are pointer-only everywhere else; eleven contradictions fixed toward
  canon (five-round leftovers in eval-protocol, review-trigger, launch evaluator.md, and
  dispatch workflow-mode; a `pending` gate status and an `estimated_size` field that exist
  nowhere; a stale coherence-check location; a mis-pointed eval-response format; a wrong
  canonical install root). All-caps imperatives 51 → 15 (verbatim nudge payloads and bash
  text), steering 75/6 → 63/0. Authored prose −2.6%, story-loop path −4.6%; build's SKILL.md
  37.6 → 34.5 KB, gen-eval's verification-economics.md 39.5 → 34.2 KB. Product-context and
  patterns READMEs now list all their skills. Phase structure is untouched (horizon: a
  behavior eval before de-prescription).
- **`/aep-scaffold` audit** reads the `<!-- aep-agents-template: vX.Y.Z -->` marker instead
  of the prose `pinned at **vX**` note and checks `project-convention/README.md`.
- Stale Status lines closed: build-convergence-pipeline and deterministic-orchestration
  (shipped v2.7.0), human-alignment (shipped v3.3.0).

### Added

- **Versioned instruction-file templates (P1/P2).** `/aep-onboard` ships
  `templates/AGENTS.md.tmpl` (the generic working agreement, an `## AEP Workflow` section,
  and a `## Project Context` pointer to `project-convention/`), `CLAUDE.md.tmpl`
  (`@AGENTS.md`), and `project-convention/README.md.tmpl`. `AGENTS.md` opens with the
  template marker; new Phase 1.5 copies the files on a fresh repo or applies the migrations
  from the marker on an existing one. The README agent prompt and the scaffold converge
  flow point at the template instead of carrying their own wording.
- **`project-convention/` (P3).** The by-reference convention surface: how the project runs
  on AEP, the rule that all documents live under `docs/` with a routing table, the
  directories AEP owns and a downstream must not reorganize, a root-stays-clean rule, and
  one file per added convention linked from the index. Nothing project-specific is inlined
  into `AGENTS.md`; the downstream `## Project Conventions (authoritative)` pattern and the
  downstream-authored "Agent behavioral guidelines" block (whose "if uncertain, ask / if
  unclear, stop" lines contradict unattended operation on the current generation) are
  retired by migration.
- **`references/migrations.md`** in `/aep-onboard` — one section per release from v4.1.0,
  keyed to the marker; the v4.1.0 section carries the seven downstream steps.
- This repository dogfoods the template (P5): `AGENTS.md` is the template with the marker;
  repository conventions live in `project-convention/` (`README.md`, `skills.md`,
  `release.md`).

### Deprecated

- `tier_escalated` (recipe, status signal, convergence block): always `false`; kept so
  earlier consumers parse.
- `evaluator_effort: default | highest`: aliases of `high`.

### Not done (recorded as horizon in the Fable decision doc)

- Phase de-prescription of the large `SKILL.md` files — waits for a behavior eval.
- PR #17 (walking skeleton as a living artifact) — rebase or close is the owner's call.

## [4.0.0] - 2026-08-10

Major: the corpus is re-shaped for Claude 5 generation models, against
[`docs/decisions/claude-5-context-engineering.md`](docs/decisions/claude-5-context-engineering.md).
v3.0.0 asked how _much_ context a skill spends; this asks what _kind_ earns its
place. Four conversions, plus the ratchets that keep them.

### Added

- **One canonical vocabulary** — `_shared/references/aep-vocabulary.schema.json`
  declares every enumerated value more than one skill reads: `story_status` and
  the four-state `story_status_signal` a workspace may report, `layer_gate_status`,
  `dogfood_target`, `journey_target_type`, `journey_timing`, `e2e_tier`,
  `check_action_type`, `dimension_preset`, `evaluator_effort`, `finding_impact`,
  `verification_tier`, `failure_class`, `error_class` — fourteen in all. `coherence.mjs` and
  `derive.mjs` load it at runtime; `scripts/check-vocabulary.mjs` proves every
  other copy — in a schema (`x-aep-vocab`) or in prose (`(aep-vocab: <name>)`) —
  still matches, in CI.
- **Typed contracts where prose used to specify shape** —
  `autopilot-state.schema.json` (+ `validate-state.mjs`),
  `status-signal.schema.json` (+ `validate-signal.mjs`, which also enforces the
  pairings a schema cannot: `failed` needs a `failure_log`, `in_review` needs a
  `pr_url`), `tick-protocol.json` for the tick's thresholds and derived
  states (+ `derive-workspace-state.mjs`), `action-list.schema.json` (the
  CHECK → ACT contract — passed as the CHECK's structured-output schema), and
  `verification-recipe.schema.json` (the tier/preset/floors artifact, following
  the emitter that actually ships downstream). C2 as amended draws the line by
  **kind**: a shape may not live in prose; procedure and rationale may not be
  forced into JSON.
- **Executable probes where recipes used to be retyped** —
  `executor/scripts/detect-backend.sh` replaces 45 lines of detection bash and
  the mode-selection pseudocode, with `scripts/test-detect-backend.sh` covering
  every row of the mode matrix over stub hosts.
- **Ratchets** in `skills-check.yml`: cross-skill vocabulary agreement, backend
  detection fixtures, vocabulary-checker fixtures, and per-skill steering
  ceilings (`evals/steering-baseline.json` via `scripts/check-steering.mjs`) that
  may fall but not rise — held per skill so a failure names the file that grew a
  prohibition instead of moving a corpus total nobody owns.
- `skills/patterns/autopilot/templates/autopilot-status.md.tmpl` — the human
  status file was a template living inside a reference document.

### Changed

- **Constraints are classified, not softened.** Every imperative in a SKILL.md is
  a protocol invariant (kept, positively phrased, paired with its check), a
  backend floor, or taste (deleted). 123 negation-steered lines → 63, of which
  most are now prose describing behavior rather than steering; 5 hard imperatives
  remain in SKILL.md, each load-bearing. The two orchestrator-boundary
  prohibitions are documented as carrying no machine check, because none can
  exist for a rule about the agent's own tool use.
- `build-skills.sh` materializes shared resources into skills at **any depth**
  (the vocabulary's consumers are nested below the product-context skills the
  build was written for); the whole-kit `templates/` rule is scoped to
  product-context, which owns that kit.
- The minimal JSON-Schema validator is shared (`_shared/scripts/json-schema.mjs`)
  rather than living inside `derive.mjs`.
- `/aep-onboard` no longer authors a `## Memory & Learning Loop` section into a
  downstream `AGENTS.md` or routes users to a companion skill bundle. What
  belongs in the repo is what the host cannot know — the lessons themselves.
- Navigation-debt counting no longer treats a reference → typed-artifact link as
  a hop: it terminates a chain instead of extending one.

### Fixed

- **The layer-gate vocabulary shipped in three incompatible spellings.** The
  schema template had six values, `coherence.mjs` had those plus `waived`, and
  `derive.mjs` had neither `running` nor `failed` — so a gate legitimately
  `running` was reported by the brief as a vocabulary violation. One declaration
  now, and `waived` is documented in the schema template.
- `validate/references/protocol-specs.md`, whose stated job is the exact
  downstream contract, listed story statuses as `review | done` (no such states)
  and typed `business_value` as the `priority` enum.
- `signals-spec.md` bounded `phase` at 0–13 while the autopilot state bounded it
  at 0–12. Both are 0–13, and the schema records that a workspace's own run ends
  at 12 — Phase 13 (archive) runs from the main session.
- **Drift bug #5, found writing `verification-recipe.schema.json`:** the recipe
  spec in `verification-economics.md` disagreed with the derive script that
  actually ships — `evaluator_effort` omitted `none` (the light tier's value),
  the `inputs` field names differed (`declared_files_affected` vs the emitted
  `files_affected_declared`), and two emitted fields were undocumented. The
  schema follows the emitter; the stale prose block is now a pointer.
- `/aep-wrap`'s cross-skill pointer to the YAML guardrails is R3 prose rather
  than a bare path into another skill.

### Added (patterns)

- **`/aep-easy-explain`** — user-typed comprehension repair plus AEP's standing
  explain-to-a-human register (context first, ASD-STE100 Simplified Technical
  English, the project's own nouns), adapted from mattpocock/skills
  `wait-what`. `disable-model-invocation: true` is the design: only the human
  knows when they stopped following, and a model reaching for it would grade its
  own clarity. Orchestrator surfaces (autopilot status/escalations, the
  scaffolded AGENTS.md AEP Workflow section) adopt the register by default.
  `check-skills-package.sh` learns the user-invoked-only contract: no routing
  probe (the router never sees it), no metadata-budget charge, no digest entry —
  and the open-format validator's one unknown-field complaint about the Claude
  Code extension field is tolerated by exact match, nothing else. The contract
  is per-host: `agents/openai.yaml` carries the Codex half, and the checker
  requires the pair.

### Removed (install + memory design)

- **The canonical shared-symlink layout guidance is retired** — installs are
  plain per-agent `skills` CLI copies; the normalize-to-symlinks upgrade step
  and the `-a claude-code` symlink-copy gotcha are gone from README.
- **External skill supplements are removed from baseline onboarding**
  (`project-behavior`, `project-memory`, `memory-forge`): AEP's own loop captures
  (`/aep-build`), archives (`/aep-wrap`), and recalls (`/aep-launch`) lessons —
  the repo is the durable record, and host memory is an optional accelerator
  over it, never assumed present.
- **Third-party Claude Code plugins are optional integrations, not baseline
  setup.** `/aep-onboard` Phase 4 now installs only AEP's concurrency hooks for
  Claude projects and skips Claude settings in Codex-only projects.

### Changed (eval economics — impact routing)

- **A finding now says whether it matters.** `finding_impact`
  (`blocking | material | polish`) joins the vocabulary, evaluator-authored and
  anchored to acceptance criteria; the eval verdict is **derived** from the
  labels (FAIL ⇔ ≥1 blocking/material or a hard-floor breach), an all-polish
  round is mechanically PASS-with-notes, and the round cap is a ceiling, not a
  quota. Fixes the observed failure mode of loops round-tripping on nits without
  asking impact. `findings_by_impact` joins the verification accounting
  (record-only; calibration stays deferred) so a round count of five polish
  findings stops reading like five blocking ones. Amendment recorded in
  `docs/decisions/verification-economics.md`.

### Changed (routing metadata)

- **Description corpus 4,940 → 3,369 characters (-32%)**, and the CI cap follows
  it from 5,000 to 3,400 — every character is paid by every session of every
  downstream repo. Re-verified per R7 by an independent triggering run (a Sonnet
  subagent given only the 23 names, the 23 descriptions, and the 40 prompts,
  making no tool calls): **40/40 matched**, all 17 boundary probes included.
  `evals/skill-routing-observations.json` is re-bound to the new digest.
- **The proposal to de-advertise existing skills and add a router was dropped,
  not deferred.** `evals/skill-routing.json` asserts a direct probe for all 23
  advertised skills, so the recorded routing contract says each must stay
  selectable — de-advertising `/aep-onboard` would remove auto-discovery from
  exactly the users who do not yet know the command names, and a router would
  re-advertise, at its own cost, what it de-advertised. This is not a ban on
  the field: `/aep-easy-explain` joins as the 24th skill **born**
  user-typed-only (both hosts' native opt-outs), which de-advertises nothing —
  the original 23 and their 40 recorded probes are untouched.

### Fixed (release closure, 2026-08-09)

- **The first README install path now expresses the v4 contract directly.** It
  pins `skills@1.5.17` and AEP `v4.0.0`, shows Claude Code and Codex as peer
  runtimes, keeps plain per-agent copies, and hands the installed project to
  `/aep-onboard` without a companion skill bundle.
- **The scaffold audit/converge enforce the v4 install contract instead of the
  retired one.** Claude-only, Codex-only, and identical dual plain installs
  audit clean; the legacy symlink layout stays legal where it already exists;
  version skew (both agents carrying different copies of one skill) fails
  closed toward the category E re-pin. `converge.sh` category A moves, deletes,
  and links nothing — the promote/collapse machinery is gone, and `CLAUDE.md`
  is created only where a Claude skill install exists. The fixture suites cover
  both directions, keeping the fail-closed shapes (whole-directory alias,
  symlinked parent, foreign link).
- **`test-detect-backend.sh` is hermetic**: the fixture PATH is the stub dir
  alone with real tools allowlisted by symlink, so a Linux runner's
  `/usr/bin/tmux` can no longer turn the no-surface case into `legacy`.
- **`/aep-easy-explain` is user-typed-only on both hosts**: the Codex half is
  `agents/openai.yaml` (`policy.allow_implicit_invocation: false`) beside the
  Claude Code frontmatter field, and `check-skills-package.sh` enforces the
  per-host pair so a skill cannot be hidden from one router and implicitly
  invocable on the other.
- **Validator commands resolve on consumer paths**: `validate-state.mjs`,
  `validate-signal.mjs`, and `derive-workspace-state.mjs` are documented with
  the installed-skill-root resolver every packaged script uses, replacing
  source-repo-relative paths that exist in no downstream repo. They remain
  on-demand checks — mandatory producer-side validation is recorded as
  deliberately outside v4.0.0's scope.
- **Codex model names are roles, not generations**: the cheap high-frequency
  tick tier is `AEP_CODEX_TICK_MODEL` (defaulting to the current generation's
  cheap tier) in the two runnable recipes, and capability notes are
  generation-neutral, so the corpus no longer contradicts whatever model
  generation the host is on.

## [3.3.1] - 2026-07-27

Patch: v3.3.0 documented the one-page brief as unproven and then shipped a
skill whose default path generated one anyway.

The maturity table sat in a section above `## Steps`, and `## Steps` walked
straight from preflight to delivery with no gate. An agent following the
operative instructions never encountered the warning — so the stated posture
("use emissions 1 and 2") and the actual behaviour disagreed. That is exactly
the class of defect this skill exists to catch, shipped inside the skill itself.

### Fixed

- **`SKILL.md` now gates on the emission before any phase runs.** Step 0 defaults
  to the pulse and stops there; the fact plane and the brief each require a
  matching ask. The brief additionally requires telling the person that its prose
  failed two evaluations, that a passing audit does not mean verified claims, and
  that the output needs their review — and getting a yes. **A vague request is a
  pulse**, not a document.
- The brief's phases are now explicitly headed `Emission 3 · the brief
(unproven)` rather than presenting as the skill's main flow.

## [3.3.0] - 2026-07-27

`/aep-human-alignment` — a project pulse. One command answers where a project
stands, what is owed to a human and for how long, and what changed since you
last looked, derived from `product-context.yaml`.

The design went through ten revisions and two independent generator/evaluator
rounds, both of which failed the artifact it originally set out to produce. What
ships is what survived that: the deterministic half.

### Added

- **`skills/human-alignment/`** — a standalone top-level skill, a fifth
  marketplace plugin, emitting on three clocks rather than one:
  - **The fact plane** (`derive.mjs` + `census.mjs` + `facts.schema.json`) —
    every number the surface can state, derived from the plan file and git,
    validated against its own schema. `census.mjs` classifies every populated
    path in the consumer's plan file as derived / ignored-with-a-reason /
    unhandled, so what the tooling cannot see is a number rather than a
    surprise.
  - **The pulse** (`pulse.mjs`) — the read-time answer to _what happened since I
    last looked_. It writes nothing, asserts nothing, and deals in events rather
    than states. Four sections: obligations with their age, transitions since
    your cursor, what needs a human, and open work that has stopped moving.
  - **The deterministic architecture pipeline** (`scan-workspace.mjs` →
    `arch-rules.mjs` → `receipt-consumer.mjs`) — the real package topology, with
    concepts bound to code units by measurement from the work record, rendered
    through archify's layout gates and repaired only by its own receipts.
- **Two framework specs** in `skills/product-context/_shared/references/` —
  `attention-set.md` (what needs a human, its priority order, per-predicate
  schema tolerance) and `drift-facts.md` (where reality drifted).

### Changed

- **`/aep-validate` gains a blocking coherence precheck.** Five plan-file
  defects that want an action rather than a reader — completed work under a gate
  recorded as never started, an undefined gate status, a roll-up that disagrees
  with the record it summarizes, a module used but never declared, and fields a
  consumer invented — now run mechanically before any agent is spawned, and
  fail. They were previously narrated in a document while nothing stopped.
- **`scripts/build-skills.sh` materializes shared resources into top-level
  skills and shared `scripts/`**, on the same per-file rule it has always used
  for references. The coherence detector is shared rather than copied: two
  copies of a drift detector drift.
- **Pre-commit hooks no longer fail a docs-only commit.** oxlint and oxfmt error
  rather than no-op when handed nothing they handle; both now carry a glob and
  oxfmt guards on the post-filter set.

### Not yet ready

- **The one-page HTML brief (emission 3) ships unproven and is documented as
  such.** Two independent evaluations failed it — not on machinery, which
  passes, but on prose asserting more than the facts carried. Its per-layer
  regeneration trigger is unbuilt; today it generates per invocation, which the
  decision doc identifies as the central design error. The findings and the
  generated example brief came from a downstream project and are no longer
  published; they were evidence, not a model to copy. Use the pulse.

### Notes

- Only a `passed` gate yields an unchipped capability; `scripted_passed` appears
  solely under an EXP chip naming the acceptance run that would settle it, and a
  gate whose sign-off was withdrawn yields neither.
- A roll-up field being zero is a statement about the roll-up, not about the
  data. Spend derives from `stories[].cost_usd`; the concept-to-code binding
  derives from `stories[].module` × `files_affected`.
- Consumers must re-pin to `@v3.3.0` before `/aep-human-alignment` is available.

## [3.2.1] - 2026-07-18

Patch: the `secret_scan` example in the scaffolded `policy.md` named
`gitleaks protect --staged`. In current gitleaks (8.30.x) `protect` is a
hidden/deprecated alias absent from the documented command set — the supported
staged-scan form is `gitleaks git --staged`. This is a doc-string example only
(the scaffolder renders `{{SECRET_SCAN_CMD}}` from the project's actual tooling,
and no shipped script executes the comment), but it seeded the deprecated form
into consumers (surfaced by a downstream v3.2.0 Phase-3 review). Re-pin to `@v3.2.1`
before the remaining consumer migrations so they inherit the durable form.

### Fixed

- **`policy.md.tmpl` `secret_scan` example** — `gitleaks protect --staged` →
  `gitleaks git --staged --redact --no-banner`, matching the form downstream projects
  had already settled on
  (`skills/project-setup/e2e-skill-scaffolding/templates/policy.md.tmpl`).

## [3.2.0] - 2026-07-16

The economics half of
[`docs/decisions/verification-economics.md`](docs/archive/v4/decisions/verification-economics.md)
(P3 + P4): risk-tiered verification depth, the verification recipe, and the
dampened calibration loop. Authored back-to-back with v3.1.0 by owner decision;
the ≥2-layers field-data gate becomes a **downstream activation gate** — the
calibration loop stays record-only/proposal-only in a consumer until that
consumer has ≥2 layers of accounting data.

### Added

- **Two-point tier derivation** — `/aep-dispatch` computes a provisional
  `verification_tier` from plan fields into the machine-assembled brief
  (grouped changes take the max; `dispatch/references/context-assembly.md`);
  `/aep-build` Phase 5 entry re-derives **bindingly from the actual diff**,
  emits `.dev-workflow/verification-recipe.json`, and **refuses to start
  without it** — tier only ratchets up, `scope_drift` recorded, referee-asset
  floor + negative-assertion-delta rule applied (`build/SKILL.md`).
- **Tier-capped evaluation** — `max_rounds` is tier-derived (`light` 0 /
  `standard` 2 / `deep` 5; 5 with no recipe) with defined cap exhaustion:
  `standard` auto-escalates once to `deep` (`tier_escalated: true`) and the
  recovery-ladder rungs re-key to position past the cap (`eval-protocol.md`,
  `recovery-ladder.md`, `build/SKILL.md` Phase 5). `deep` stories replay the
  full prior-layer journey set per story (Phase 8 exception); Phase 12 re-runs
  the derivation on post-eval commits (sensitive-path drift ⇒ one fresh round
  at the upgraded tier).
- **Recipe-derived evaluator setup** — `/aep-launch` derives evaluator
  existence, criteria, and effort from the brief's tier (`light` → no criteria
  file; `standard` → derived preset; `deep` → nothing de-weighted at top
  effort), replacing the workflow-modes full/light heuristics as launch's
  decision rule and giving autonomous launches a deterministic criteria policy
  (`launch/SKILL.md`, `references/evaluator.md`);
  `scoring-framework.md`'s preset selection becomes recipe-derived with the
  ratchet-up-only customization rule; `executor.spawn_evaluator()` accepts a
  tier-derived effort hint (`deep` → highest available, preferring a different
  model family from the generator; `executor/references/backends.md`).
- **Tier-aware signals + autopilot** — `status.json` gains
  `verification_tier`, `tier_escalated`, per-finding `failure_classes` counts
  (deterministic conjunctive mixed-class routing — an environment refusal and a
  product defect in one round both route, neither masks the other), and the
  `light`-tier `self_review` completion signal
  (`launch/references/signals-spec.md`); autopilot ④b is tier-branched — a
  `light` workspace satisfies the quality gate via a current-sha `self_review`
  PASS (it never produces an eval-response), `standard`/`deep` via eval PASS —
  and `eval_not_converging` fires only after the published cap **plus** the
  automatic `standard → deep` escalation are spent; the stale-eval nudge
  carries the sensitive-path-drift upgrade (`tick-protocol.md`). Dynamic
  Workflow batches carry the tier in the STEP-0 brief and the verify stage
  honors the cap (`dispatch/references/workflow-mode.md`).
- **Runnable reference implementation** — the generated e2e skill ships
  `scripts/derive-verification-recipe.sh` (binding derivation + recipe
  emission: stateful `sensitive_paths` parser, full derivation-input → preset
  mapping with hard floors, `files_affected` scope-drift computation, absent
  provisional tier fails open to `deep`) and `scripts/preflight.sh`
  (named-refusal probe stubs), both project-owned templates
  (`e2e-skill-scaffolding`); AEP still ships no runtime. Functional fixtures
  (`scripts/test-derive-recipe.sh`, wired into CI) prove a sensitive-path diff
  derives `deep`, docs-only derives `light`, drift and fail-open behave as
  documented.
- **Dampened calibration** — layer distillation may propose tier-derivation
  loosening/tightening and journey retirement under the dampers (≥2 layers of
  `findings_by_round` + zero unresolved escapes, one notch per layer, the
  `sensitive_paths` floor never loosenable, proposals conditioned on model
  version; `wrap/references/convergence.md`); the layer budget box surfaces
  overruns as a scope-vs-verification question at the layer-advance gate
  (`layer-advance.md`).

### Changed

- **Light mode subsumption** — design-time Light mode's eval-loop behavior
  selects `verification_tier: light` instead of carrying its own toggle; the
  full/light selection signals become inputs to the dispatch-time derivation
  (`design/references/workflow-modes.md`), collapsing the repo's three "light"
  senses into the one glossary-defined term.
- **Binding tier decides evaluator existence** — `/aep-build` Phase 5 gates the
  evaluator on the recipe's binding tier, never on whether `/aep-launch`
  created a criteria file: a provisional-`light` story upgraded at binding gets
  its criteria assembled from the recipe on the spot (`build/SKILL.md`).
- **Tamper-evident evidence grace retired** — the v3.1 one-release migration
  warning ends: a layer gate whose evidence names no tamper-evident class now
  refuses the flip (`REFUSING [evidence-class-missing:<layer>]`) and stays
  `scripted_passed` (`wrap/references/layer-advance.md`, generated
  `layer-gate-loop.md` + `layer-gate-evidence.md.tmpl`).

## [3.1.0] - 2026-07-16

The incident-proven half of
[`docs/decisions/verification-economics.md`](docs/archive/v4/decisions/verification-economics.md)
(P1 + P2 + P2.5): failure taxonomy, environment preflight, deterministic
security gates, regression-replay placement, evaluator-independence fixes, and
verification-accounting instrumentation. The economics half (tiers, recipes,
calibration) ships as v3.2.0.

### Added

- **Canonical reference** `gen-eval/references/verification-economics.md` —
  validator placement matrix, failure taxonomy + classification authority,
  environment preflight gate, verification tiers + two-point derivation,
  verification recipe, accounting schema, tamper-evident evidence classes,
  worked examples, anti-patterns. Registered in the gen-eval SKILL.md tables.
- **Failure taxonomy carriers** — `failure_class`
  (`product-defect | environment | harness-flake | scope`) with per-class
  evidence requirements and the `product-defect` default: a required
  `**Failure-Class:**` line in the unified dogfood report
  (`executor/references/dogfood-validation.md`, `tool-selection.md.tmpl`);
  evaluator-authored `Failure-Class` in `eval-response-<N>.md`
  (`eval-protocol.md`, `agent-contracts.md`); `failure_class` in
  `status.json.failure_log` alongside `error_class` so autopilot can route
  Build/CI FAILs (`launch/references/signals-spec.md`); the `dogfood_report`
  adapter routes on class and **never auto-files** non-product classes
  (`_shared/references/telemetry-ingestion.md`); the recovery ladder's "When to
  Skip" is now the typed taxonomy step, mandatory at every FAIL
  (`recovery-ladder.md`, `build/SKILL.md` Phase 5).
- **Environment preflight gate** — deploy-independent probes pre-merge on every
  story; target-bound probes where journey execution runs; named refusals
  (`REFUSING [dogfood-secret-absent:<NAME>]`) with REFUSED ≠ SKIP ≠ FAIL
  semantics (`build/SKILL.md` Phase 6B, `wrap/references/layer-advance.md`,
  `autopilot/references/post-merge-guard.md`, `policy.md.tmpl`,
  `layer-gate-loop.md`, `three-tier-model.md`).
- **Autopilot REFUSED ≠ FAIL** — a refused gate pauses cheaply with an ops
  checklist via the new `environment_repair` escalation type, re-probes
  world-derived each tick (repair auto-resumes), and never files a code-fix
  recovery story (`tick-protocol.md`, `state-schema.md`).
- **Deterministic security gates** — secret-scan/SAST confirmed at scaffold as
  inner-loop typed gates (`policy.md.tmpl` `{{SECRET_SCAN_CMD}}`/`{{SAST_CMD}}`,
  e2e-skill-scaffolding SKILL.md Phase 2).
- **`live_policy` decision** (`every_gate | milestone_gates_only | none`)
  upstreamed into `policy.md` as its canonical home, propagated across the full
  enumerated site list (templates, build/wrap/executor/autopilot references,
  `product-context-schema.yaml` comments, `map/SKILL.md`,
  `scaffold/references/resulting-structure.md`).
- **`sensitive_paths`** — the human-owned deep-tier hard-floor list, seeded and
  confirmed at scaffold and rendered into `policy.md` via
  `{{E2E_SENSITIVE_PATHS}}` / `{{E2E_PREFLIGHT_PROBES}}` (`policy.md.tmpl`),
  with the referee-asset rule (test dirs / journeys / policy / CI never derive
  `light`).
- **Verification accounting instrumentation** — the `verification:` block in
  `execution-record.yaml` with a mandatory file-derivable sensor floor
  (tier/escalation/drift flags, generator/evaluator model ids, rounds,
  findings-by-round, scenarios, preflight refusals), per-round eval-response
  persistence, gather-source table (`wrap/references/convergence.md`), the
  human-owned layer budget box (record-only cold start;
  `layer-gate-evidence.md.tmpl`, `layer-advance.md`), and escape-rate ingestion
  via `/aep-reflect` (`telemetry-ingestion.md`).
- **Glossary** — new Verification Economics section: Verification Tier,
  Verification Recipe, Failure Class, Classification Authority, Environment
  Preflight Gate, Verification Accounting, Escape Rate, Tamper-Evident
  Evidence, Verification Ratchet, Perfect-Score Gate, Referee Asset, Recovery
  Ladder.

### Changed

- **Evaluator independence** — spawn authority leaves the generator where an
  orchestrating layer exists (the autopilot ④b nudge is the orchestrator-owned
  spawn); the machine-assembled evaluator prompt marks `eval-request.md` as the
  generator's **untrusted claim** (`build/SKILL.md` Phase 5,
  `agent-contracts.md`, `tick-protocol.md`).
- **Regression replay placement** — per-story replay (`build/SKILL.md` Phase 8)
  is impacted-only (selected against the merged diff, fail-open for journeys
  with no `paths:`) plus the walking-skeleton canary; **full** prior-layer
  replay moves to the `/aep-wrap` layer gate with a derived mid-layer
  checkpoint `k = min(5, ⌈N/3⌉)` (`layer-advance.md`, `layer-gate-loop.md`).
- **Layer gates require tamper-evident evidence** — `passed` needs at least one
  evidence class the generator cannot modify (SHA-bound CI with out-of-scope
  workflow definitions, wrap-executed journey, ledger-equality golden fixtures,
  telemetry); warning-not-refusal for one release (`layer-advance.md`,
  `three-tier-model.md`).
- **Zero-blocking PASS semantics** — a perfect aggregate score is never a gate
  condition; Perfect-Score Gate added to the scoring anti-patterns
  (`scoring-framework.md`).

## [3.0.0] - 2026-07-14

### Changed

- Skill routing metadata reduced from 6,711 to 4,697 characters (652 words,
  max 35 per skill), with a 5,000-character corpus budget and 36 recorded
  front-tier direct/boundary selections bound to the exact description digest.
- Selective-install documentation now states the `/aep-*` dependency-closure
  requirement; the product group list includes `aep-watch`.

### Fixed

- `/aep-scaffold` frontmatter is valid YAML and is again discoverable, taking
  the skills CLI from 21/22 to 22/22 installed skills.
- Scaffold converge now propagates write failures, repairs Claude-only and
  Codex-only layouts, collapses only content-and-mode-identical duplicates,
  rejects symlinked parent escapes, preserves divergent copies, resolves its
  scripts from the installed skill directory, and honors confirmed A/C/E categories.
- Scaffold audit safely handles arbitrary skill directory names, detects
  divergent AEP copies, requires exact gitignore entries, and prunes dependency
  and metadata trees from health-endpoint discovery.
- Generated-resource markers reject traversal, symlink, and directory targets
  before the first mutation; dedicated fixtures prove outside files survive.
- `/aep-onboard` ships its mandatory orientation, `/aep-build` resolves its
  progress template from the installed package, and launch/liveness preserves
  backend-specific handles and host-compatible fallbacks.
- CI now performs a real copied install, asserts the exact marketplace/source
  set, validates all installed units with the official Agent Skills validator,
  checks installed-link containment, enforces metadata/evidence budgets, and
  runs 11 converge, 4 audit, and 3 generated-resource regression fixtures.
- The upgrade guide no longer recommends deleting real Claude skill
  directories blindly; it routes normalization through scaffold's fail-closed
  converge.

### Lean Skills refactor

**Lean Skills** — the full corpus restructured to the authoring standard in
[`docs/decisions/skill-authoring-standard.md`](docs/decisions/skill-authoring-standard.md)
(per-skill moves in
[`docs/plans/2026-07-14-lean-skills-refactor.md`](docs/archive/v4/plans/2026-07-14-lean-skills-refactor.md)).
Major bump: every SKILL.md changed shape and several reference files moved or
became canonical. Signal files and schema fields are unchanged. One structural
exception is recorded: `/aep-reflect` Step 5.5 was folded into Step 2's Process
branch while retaining its actions. Final 22/22 scenario dry-runs and their
loaded-reference/postcondition evidence live in `evals/skill-behavior-parity.json`.

#### Corpus changes

- **All 22 SKILL.md files leaned**: 8,209 → 4,873 lines (-41%); largest file
  955 → 398; every file now under the 400-line budget. Steps stay inline and
  end in world-derived postconditions; branch-specific reference is disclosed
  to `references/*.md`; every duplicated meaning collapsed to a one-line
  pointer at its canonical home (the `$BASE` resolver alone was inlined ~21×
  in two spellings — it now lives only in `/aep-git-ref`).
- **Descriptions dieted**: 1,687 → 652 always-loaded words (-61%), one trigger
  per branch, every description ≤ 50 words.
- **Canonical homes established** (R2): git conventions → `/aep-git-ref`;
  gen/eval contracts → `/aep-gen-eval`; full/light mode criteria →
  `/aep-design` `references/workflow-modes.md`; tick machinery →
  `autopilot/references/tick-protocol.md`; merge taxonomy →
  `build/references/merge-decision-cases.md` (ownership flipped);
  `.5`-alignment-layer concept → `map/references/alignment-layers.md`;
  SPLIT/V1 file resolution → `_shared/references/file-resolution.md` (new).
- **`scripts/build-skills.sh` rewritten to per-file materialization**: the
  `.aep-generated` marker is now a managed-file manifest, so skill-owned
  disclosure files coexist with build-managed shared copies in the same
  `references/` dir, shared files materialize into authored dirs, and name
  collisions fail loudly. References are selected per-file (a consumer ships
  exactly the shared files its SKILL.md names).
- **Rationale left the hot path** (R5): inline "Design Decisions" essays moved
  to `docs/decisions/` (`gen-eval-rationale.md`, `workflow-rationale.md`,
  `design-lens-rationale.md` new; executor's essays folded into its existing
  decision docs).
- **Cross-skill links standardized** to `/aep-x` prose invocations (R3),
  killing the dual-path breakage class (`../../patterns/…` vs
  `.claude/skills/aep-…`).
- **CI**: `skills-check.yml` gains a SKILL.md line-budget check
  (warn > 400, fail > 500) and a `$BASE`-resolver single-home check with a
  three-file runtime-bash allowlist.
- **Glossary**: new "Skill Authoring (v3)" section (Lean Skill, Progressive
  Disclosure, Single Source of Truth (skills), No-Op Line, Negation Steering,
  Context Load, Leading Word).

### Removed

- `_shared/references/orchestration-patterns.md` (zero consumers; superseded
  by autopilot's tick-protocol / state-schema / deterministic-orchestration
  references).
- `build/references/worktree-onboarding.md` removed — the launch-assembled
  bootstrap prompt and `/aep-build` Phase 0 carry the onboarding; after the
  lean pass the file had no remaining consumers.
- `calibrate/references/design-brief-template.md` removed — orphaned since the
  per-dimension `references/briefs/<type>.md` templates superseded it (see
  `docs/decisions/generalized-calibration-workflow.md`).

### Fixed

- Dangling `references/evaluator-criteria.md` pointer in `/aep-validate`
  (file never existed) — repointed to `/aep-gen-eval` `scoring-framework.md`.
- Broken `specs/**/*.md` glob in the scaffolded OpenSpec `propose` command
  body (markdown-escape leak).
- Stale "Phase 7: E2E Test Scripts" name in `build/references/progress-template.md`.
- Watch's YAML validation pointed at `../reflect/…` instead of its own
  materialized `yaml-guardrails.md`.
- The evaluator bootstrap brief now receives the launch run's resolved `$BASE`
  instead of re-deriving it (machine-assembled-brief discipline).
- `/aep-design` added to git-ref's control-plane-commits enumeration; the
  integration-branch override set/unset commands documented at the canonical
  home.

Post-review hardening (adversarially verified review round, 16/16 findings
confirmed and fixed):

- `scripts/build-skills.sh` write mode no longer overwrites a skill-owned file
  on a `_shared` name conflict, nor adopts it into the manifest — the conflict
  stays in place and the error repeats until one side is renamed (previously
  the first pre-commit retry silently committed the clobber).
- Legacy dir-level marker migration no longer dies silently (`set -e` +
  `pipefail`) when the dir holds files that don't mirror `_shared/`.
- `_shared/references/` selection is recursive — nested shared files
  materialize instead of silently never shipping while `--check` stayed green.
- The pre-commit `skills-build` job now runs `--stage`, staging exactly the
  files the build changed (lefthook's `stage_fixed` cannot stage newly
  materialized copies or removals, so commits landed with a stale tree).
- The `$BASE` auto-detect bash surviving in `/aep-onboard` — a second resolver
  spelling that also skipped the config override, reporting the wrong branch
  under `aep.integration-branch` overrides — replaced with the `/aep-git-ref`
  pointer; the CI resolver check now also greps the develop-probe signature so
  literal-free copies can't evade it.
- Remaining cross-skill relative links in reference files (tick-protocol ×4,
  post-merge-guard ×2, backends, theory-catalog) converted to `/aep-x` prose
  invocations (R3 — they broke in flattened `.claude/skills/aep-*` installs).
- Dispatch scoring formulas, grouped-change rules, and routing bands
  single-homed in `/aep-dispatch` `references/scoring.md` (new § Routing
  Thresholds); autopilot tick Step ⑥ and validate `protocol-specs.md` point
  there, and CHECK prompts include the file verbatim at assembly time.
- Heavy/light calibration-dimension membership single-homed in `/aep-map`
  `references/alignment-layers.md`; reflect, calibrate, dispatch, and envision
  now point there (the file's consumer claim was previously false).
- `merge-decision-cases.md` no longer claims `worktree-onboarding.md` carries
  the autopilot-vs-interactive mode rule (`signals-spec.md` is the home).
- Watch's liveness probe is `/aep-executor`-qualified with a non-circular
  fallback (retry once, then inline for the tick — previously "fall back" named
  the mode that had just failed).
- YAML validation standardized on `npx js-yaml` everywhere (envision and model
  used PyYAML — a second spelling with YAML 1.1/1.2 edge-case divergence).
- Executor's Reference Files index now lists `references/dogfood-validation.md`
  and the `spawn-liveness-probe.sh` script; the CI allowlist comment corrected
  (three reference files, not two).
- R7 implementation note added to the decision doc recording the accepted
  per-skill target deviations (corpus 4,873 vs ~4,455; CI budget is the
  enforceable ceiling).

## [2.7.0] - 2026-07-10

**Build-convergence pipeline + deterministic orchestration** — one release
implementing both decision docs upstreamed from a downstream project's 21-layer run:
[`docs/decisions/build-convergence-pipeline.md`](docs/archive/v4/decisions/build-convergence-pipeline.md)
and
[`docs/decisions/deterministic-orchestration.md`](docs/archive/v4/decisions/deterministic-orchestration.md).
Build-time runtime signal (lessons, gen-eval rounds, review findings, cost/PR
identity) no longer dies at `git worktree remove`, and the mechanical/judgment
boundary of the orchestration loop is now named, with its invariants annotated
and a pattern reference for moving them behind project-owned typed gates.

### Added

- **Convergence Gather — `/aep-wrap` step 2.5** (`agentic-development-workflow/wrap/SKILL.md`):
  before `/opsx:archive`, converge the workspace's runtime signal into the
  pre-archive change dir (`openspec/changes/<name>/convergence/` +
  `execution-record.yaml`) so the archive move carries it in one commit. Every
  field best-effort → explicit `null`; the step 5.5 `lessons-learned/` copy
  stays additive. New guardrails: **gather before archive**, **distill is
  idempotent**, and world-derived postcondition annotations on the step chain.
- **Layer Distillation — `/aep-wrap` → Reflect and Advance** + the same trigger
  in `patterns/autopilot/references/tick-protocol.md` → Layer Completion
  (autonomous-path parity): when a layer completes and
  `lessons-learned/retrospectives/layer-<N>.md` doesn't exist (world-derived,
  idempotent — both sites share the rule verbatim), an isolated subagent writes
  the retrospective + a shape-validated, **proposal-only**
  `lessons-learned/distillations/layer-<N>.yaml` (`refinements` /
  `skill_amendments` / `weak_areas`). The distiller never edits skill files.
- **NEW `agentic-development-workflow/wrap/references/convergence.md`** — the
  producer contract: parameterized gather manifest, `execution-record.yaml` +
  `distillation.yaml` schemas, distiller subagent protocol, shape-validation
  checklist. (Authored in wrap — `build-skills.sh` materializes `_shared/` only
  into `product-context/*`.)
- **`distillation` source adapter**
  (`product-context/_shared/references/telemetry-ingestion.md`, propagated to
  the 5 generated copies): file glob `lessons-learned/distillations/*.yaml`,
  dedupe-only (`external_id = distillation:<layer>:<hash>`, no high-water
  mark), per-item `suggested_class` hints — `refinements` → refinement,
  `skill_amendments` → process (**never auto-filed, never auto-applied**),
  `weak_areas` → discovery/refinement. Wired into `/aep-reflect` Step 1 (new
  "Layer distillations" source) and `/aep-watch` (source listing + no-high-water
  exception + never-auto-file rule; schema comment under `watch.sources`).
- **NEW `patterns/autopilot/references/deterministic-orchestration.md`** — the
  typed-gate pattern reference: the empirical law (prose steps drift; typed
  gates hold), the mechanical/judgment split table, named refusals
  (`REFUSING [tag]` + exit-code contract), world-derived resumability
  (postcondition probe catalog; effectful steps skip, gates always re-run),
  machine-assembled dispatch briefs, and an incremental path for projects to
  grow their own verbs.
- **Glossary** — eight new entries: Convergence Pipeline, Execution Record,
  Layer Distillation, Typed Gate (Typed Verb), Named Refusal, World-Derived
  Resumability, Machine-Assembled Dispatch Brief, Mechanical/Judgment Split.

### Changed

- **`product-context/dispatch/SKILL.md`** — Dynamic Workflow mode: named
  **[stale-base]** hazard (host `isolation: "worktree"` bases on stale
  `origin/<base>`, missing the dispatch-lock commit) + machine-assembled STEP-0
  brief requirement; Dispatch Lock annotated as the **[lock-before-workspace]**
  mechanical ordering invariant.
- **`agentic-development-workflow/launch/SKILL.md`** — the unpushed-commit
  ABORT tied to the base-freshness invariant class; Step 3 bootstrap declared
  machine-assembled (worktree self-check, verbatim spec block,
  untrusted-output guard).
- **`patterns/executor/references/backends.md`** + **`patterns/workflow/references/pattern-catalog.md`** —
  the AEP-worktrees-vs-host-isolation notes now name **[stale-base]** and
  mandate the STEP-0 rebase line for host-managed worktrees.
- **`patterns/autopilot/SKILL.md`** guardrails +
  `references/tick-protocol.md` — tick ordering invariants named
  (**[wrap-before-dispatch]**, **[one-wrap-per-tick]**,
  **[one-launch-per-tick]**) and pointed at the pattern reference.
- `docs/skills-quick-reference.md` — `/aep-wrap` and `/aep-reflect` rows
  reflect gathered execution records and layer distillations.

## [2.6.0] - 2026-07-10

**Add `/aep-design-lens` — a `patterns/` skill that grounds UI/UX design in
established HCI/design theory.** AEP had skills for UI _structure_ (`/aep-model`,
object-first IA) and human _taste_ (`/aep-calibrate`, captured decisions), but nothing
owned the _why_ — the external, evidence-based design theory those two apply, or a
heuristic health-check of whether a design meets human expectations. This fills that
gap without touching any schema.

### Added

- **`skills/patterns/design-lens/`** — a utility pattern skill (directly invokable and
  referenceable). Given any product, it runs a **Munzner-style, product-agnostic method**
  (characterize → abstract the user's tasks + data → select lenses → synthesize) and emits
  three things: design suggestions, a **design guideline** to build against, and a
  **severity-scored (Nielsen 0–4) health-check table**. Two depths: a **quick check**
  (the Baseline Ten — ten distilled cross-family rows, with an escalation rule on any
  major finding) and the full **deep audit**. Output is **hybrid** — an advisory
  report by default, an opt-in standalone markdown file on request. It writes **no**
  `product-context.yaml` / schema fields (zero-drift leaf skill). SKILL.md states five
  explicit design goals: relevant (lens selection), traceable (`→ lens id` on every
  statement), honest (severity triage, observed evidence), actionable (Top 5), cheap
  to invoke (quick check).
- **`references/theory-catalog.md`** — an extensible catalog of ~40 established lenses in
  seven families: A usability heuristics (Nielsen, Shneiderman's golden rules, Norman) ·
  B cognitive/perceptual laws (Cognitive Load, Fitts, Hick, Gestalt, …) · C information
  seeking (Shneiderman's mantra, Information Foraging, Focus+Context) · D data
  visualization (Munzner, Graphical Perception, Heer & Shneiderman, Tufte) · E human-AI /
  agent UX (Gulf of Envisioning, Microsoft's 18 HAI guidelines, trust calibration,
  steerability) · F evaluation methods (heuristic evaluation, cognitive walkthrough,
  0–4 severity) · G accessibility & inclusive design (WCAG 2.2 POUR, keyboard & focus,
  contrast/color independence, the impairment spectrum — always fires, incl. terminal
  output). Documents how to add a lens.
- **`references/method-and-templates.md`** — the 7-step method, the family-selection rules,
  the Baseline Ten quick check, a live-UI evidence-gathering protocol (walk top tasks,
  evidence per finding, unhappy paths, cheap G probes; agent-browser for deployed UIs),
  worked selection examples, and the guideline / health-check / persisted-file templates.
- **Prose cross-links** (no schema/enum changes) from `/aep-model`, `/aep-calibrate`
  (ux-flow), and `/aep-validate` pointing to the new skill as the design-theory /
  design-quality complement. Glossary entries for **Design Lens** and **Heuristic
  Health-Check**.

### Fixed

- **Doc-listing drift (pre-existing):** README "All Skills" was missing `/aep-validate`,
  `/aep-watch`, and `/aep-workflow-feedback`; orientation and the quick reference were
  missing `/aep-executor`; stale skill counts ("17"/"20") corrected to 22. All listings
  now enumerate the same 22 skills.

## [2.5.0] - 2026-06-28

**Fix the autopilot "PR-ready stop" + "feat branch in the main checkout" failure
mode (latent since v1.6.0, surfaced on the Codex backend).** An autopilot worker
could build a story, open a CLEAN PR with no required checks, and **stop at "PR
ready"** instead of completing Phase 12 merge + wrap — and, upstream of that, could
build in the **main checkout** without ever creating a worktree. Root cause: the
worktree binding and the autopilot-mode decision were both unenforced soft
contracts inferred from cwd, `/aep-build` had no entry guard, and a global "always
confirm before merging" guardrail contradicted Phase 12's autopilot exception. On
Codex `codex-subagent` (`spawn_agent` has no cwd parameter) the failure was
near-deterministic.

### Added

- **Worktree entry guard** in `/aep-build` Phase 0 (and `worktree-onboarding.md`):
  verifies the worktree is exactly `.feature-workspaces/<name>` on `feat/<name>` and,
  if not, **enters the worktree `/aep-launch` already created** (anchored to the main
  repo root, so it works from any cwd). Worktree creation stays with `/aep-launch`;
  the guard never creates branches/worktrees and never mutates the main checkout — if
  no worktree exists it **escalates**. Being `<name>`-specific, it also catches a
  worker sitting in the wrong (sibling) feature worktree.
- **Explicit autonomy marker** `.dev-workflow/signals/mode` written by `/aep-launch`
  and read by Phase 12 (anchored to the worktree root) — a robust, backend-independent
  source of truth for the merge decision that does not depend on the worker's cwd.
  Documented in `signals-spec.md`.
- **`merge-decision-cases.md`** regression fixture pinning: clean PR + no required
  checks ⇒ worker merges (orchestrator wraps), not stop; worker outside its worktree
  ⇒ guard enters the launch-made worktree or escalates.

### Fixed

- **`/aep-build` self-contradiction:** the global "always confirm before merging"
  guardrail and the worker-facing onboarding Key Rule now carry the autopilot
  caveat (confirm only in **interactive** mode), no longer overriding Phase 12.
- **Phase 12 detection** uses the `mode` marker (read **anchored to the worktree
  root**) as the **sole authority** — cwd is never a mode signal (it's a soft contract
  under Codex `codex-subagent`, and a build phase may have `cd`'d into a subdir). A
  missing/ambiguous marker defaults to **interactive (ask)** — never auto-merge when unsure.
- **Readiness keys on `mergeStateStatus`**: CLEAN ⇒ proceed; UNKNOWN ⇒ re-read (the
  normal transient right after the rebase/force-push); UNSTABLE ⇒ proceed only if no
  check is **failing** (don't land red code even when the repo configured no _required_
  checks); BLOCKED/DIRTY ⇒ stop. Replaces the blunt "CI green" gate while still not
  parking a CLEAN, no-required-checks PR.
- **Asymmetric merge contract:** the orchestrator's "main NEVER merges" is now
  paired with an equally prominent positive worker obligation ("the worker MUST
  complete Phase 12; 'PR ready' is not a worker stop point"), so the main-only
  prohibition can't leak into a shared-session Codex worker. Merge nudges
  (`tick-protocol.md`, `autopilot/SKILL.md`) enumerate the full 6-item stop-condition
  list (including the human-approval gate and policy pause) — no half-applied subset.
- **Post-merge boundary:** the worker ends at merge + `status.json` `completed`; it
  must **not** run `/aep-wrap` itself (wrap's `/opsx:archive` runs on the integration
  branch — the human in interactive mode, the orchestrator's next tick in autopilot).
- **Codex `aep-builder` role** now verifies its worktree and points at the Phase 0
  guard as the backstop for the soft cd contract.
- **`.gitignore`:** the unanchored `build` pattern silently ignored new files inside
  the `build/` skill directory; replaced with root + per-workspace build-output
  anchors (`/build/`, `apps/*/build/`, `packages/*/build/`) that don't match the
  skill source dir.

## [2.4.0] - 2026-06-26

**Decouple journey AUTHORING from journey EXECUTION** so a layer's BDD journey is
a build-time deliverable, authored from acceptance criteria **before** dogfood and
committed pre-merge — never silently deferred. v2.3.0 coupled the two: `/aep-build`
Phase 6 ran the dogfood first and only "auto-remediated" coverage after, and Phase 7
"codified what Phase 6 exercised". Under `journey_timing: post-deploy` that deferred
**both** authoring and execution to the post-deploy gate, so a net-new layer could
reach its gate with **no journey file at all** — and with `full_auto: false` that
gate is a human handback, leaving the gap invisible. Now `journey_timing` governs
**only when the journey is EXECUTED** against the target; the journey FILE is always
authored pre-merge in the layer's build. Downstreams pick this up on their next
deliberate re-pin.

### Added

- **`cli` dogfood target — CLIs are now dogfoodable, not journey-less.** New
  `dogfood_target: cli` and journey `target: cli`, driven by a **bash** tool track in
  `tool-selection.md` / `e2e_tool()` — at the same level as choosing agent-browser or
  codex-native for web. A CLI journey runs the built binary as a user would and verifies
  **exit code / stdout / stderr / filesystem**; an agent invoking the CLI is the same as
  a human typing it. CLI/library projects move from `applicable_tiers: [1]` to `[1,2]`
  and get a real Tier-2 gate. `dogfood_target: none` now means **no runnable surface at
  all** (config / schema / docs repo) — a rare case, not the CLI default. Touches the
  canonical `e2e_tool()` (`patterns/executor/references/dogfood-validation.md`),
  `tool-selection.md` / `policy.md` / `three-tier-model` / `bdd-journeys` templates &
  references, and the `aep-e2e-skill-scaffolding` project-type decision.

### Changed

- **`/aep-build` Phase 6 is now journey-first.** Step A **authors/extends the journey
  from `stories[].acceptance_criteria`** (one scenario per criterion, each `Then` → a
  concrete `Verify`, tool-agnostic) **before any dogfood** and commits it pre-merge —
  unconditional and independent of `dogfood_target` / `journey_timing`. Step B then
  **executes** the authored journey per `dogfood_target` and confirms coverage. Under
  `journey_timing: post-deploy`, Phase 6 still authors + commits the journey now; only
  its execution against the deployed target is deferred to the `/aep-wrap` gate.
- **`/aep-build` Phase 7 renamed** "Codify the Journey" → **"Finalize the Journey"**:
  it refines the already-authored journey with reality discovered during execution
  (selector / route drift, extra `Verify` lines), then records the gate evidence.
- **`aep-map` records journeys as planned deliverables.** Each `layer_gates[N]`
  carries a new **`journeys:` list** (the pre-merge journey file(s) the build authors
  from that layer's acceptance criteria, one per capability area; an empty list when
  `dogfood_target == none`).
- **Docs aligned on "author pre-merge, execute per timing"** across `aep-map`,
  `aep-build` (Phase 6 & 7), `aep-wrap`, `aep-autopilot`, and the
  `aep-e2e-skill-scaffolding` `policy.md` template + `layer-gate-loop.md` /
  `three-tier-model.md` / `bdd-journeys.md` references.

### Fixed

- **`/aep-wrap` backstop:** a layer that reaches its gate with **no journey file** is
  now a **COVERAGE FAILURE** — `/aep-wrap` surfaces it and refuses to flip the gate to
  `passed` (it stays `scripted_passed` and routes back to build), instead of silently
  passing or assuming a journey that was never authored. The gate **executes, never
  authors**.

## [2.3.0] - 2026-06-25

Promote the downstream **BDD layer-gate E2E pattern** into AEP and make project
setup **idempotent**. The e2e-test skill a project gets is now a natural-language
**journey** library (Given/When/Then/**Verify**), tool-agnostic, with each journey
mapped to a **layer gate** so quality accrues layer by layer. Each gate is
**two-phase and coverage-checked** — `scripted_passed` (framework tests green) →
`passed` (all applicable tiers green _and_ every layer acceptance criterion proven by
a test); `/aep-build` **auto-authors** any missing scenario to close a coverage gap
and `/aep-wrap` asks the human before advancing. It ships in
**canonical cross-tool form** (real `skills/e2e-test/` + `.claude/skills` /
`.agents/skills` symlinks) so Claude Code, Codex, and Pi all see one copy. Which
browser/device tool drives the UI is resolved by a **separate `tool-selection.md`**
across four tracks (agent-browser/playwright/codex web set, webwright, agent-device
mobile, desktop/computer-use). Also retires `/aep-testing-guide` (its content is
redistributed, so no capability is lost) and the legacy `sync.sh` /
`sync-downstream.sh` / `migrate-downstream-layout.sh` scripts (canonical install is
the `skills` CLI). Downstreams pick this up on their next deliberate re-pin.

### Added

- **`/aep-e2e-skill-scaffolding` skill** (`project-setup`): generates/upgrades a
  project's `e2e-test` skill into the BDD layer-gate **three-tier** shape (scripted
  gates / journey dogfood / API drivers), in canonical cross-tool placement. Ships
  templates (`e2e-test.SKILL.md`, `journeys/README.md`, `00-walking-skeleton.md`,
  `tool-selection.md`, `seed.sh`) and references (`bdd-journeys.md`,
  `three-tier-model.md`, `layer-gate-loop.md`). Idempotent; migrates a legacy
  `.claude/skills/e2e-test` real dir into `skills/` and never overwrites hand-written
  journeys. Registered in `marketplace.json` `project-setup` plugin.
- **`scaffold/references/workspace-hook.md`**: the workspace-setup hook contract +
  template (salvaged from the removed testing-guide Part 1).
- **Coverage-checked layer gates**: the generated `e2e-test` skill ships a
  `layer-gate-evidence.template.md` (acceptance-traceability + scripted-coverage
  matrices + dogfood checklist + waivers), and journeys carry a `covers:` front-matter
  field tying each to the acceptance criteria it proves. "Coverage" is
  acceptance/requirements coverage — every layer criterion proven by ≥1 test — not a
  line/branch %.
- **Per-project E2E policy** (`policy.md` in the generated skill): single source of
  truth for _applicable tiers_, _dogfood target_ (`none` / `local` / `deployed:<url>`),
  and _journey timing_ (`pre-merge` / `post-deploy`). The generator proposes from the
  stack and **confirms with the user**; `/aep-build` and `/aep-wrap` read it — a
  CLI/`none` project gets no journey tier (and no `tool-selection.md`), while a
  pre-release app can dogfood post-deploy against a deployed (e.g. Cloudflare) URL.
  Skill-managed, never silently overwritten, and **no `AGENTS.md` copy** — the skill is
  canonical cross-tool, so every runtime reads the same file.

### Changed

- **`e2e_tool(target_type)`** (`patterns/executor/references/dogfood-validation.md`):
  generalizes the web-only `dogfood_method()` over **web / mobile / desktop** targets,
  adding **webwright** (web) and **agent-device** (mobile) plus per-target health
  probes and a `topology.routing.e2e.tool.*` pin. `dogfood_method()` is kept as a
  `:= e2e_tool('web')` wrapper, so `/aep-build` Phase 6 and the post-merge guard are
  unchanged. The generated `tool-selection.md` is a self-contained projection of it.
- **`/aep-scaffold`**: Phase 8 now **delegates** to `/aep-e2e-skill-scaffolding`; the
  existing-project path is an **idempotent audit → confirm → converge** flow that
  repairs drift (canonical skills layout, e2e-test shape, infra) and **recommends**
  (never auto-runs) the skills-CLI version re-pin.
- **`/aep-build`** Phases 6–8: reference BDD **journeys** + `e2e_tool(target_type)` and
  record the layer-gate evidence, instead of generating one-off bash `<feature>-e2e.sh`.
  Phase 6 now **computes the layer's coverage matrix and auto-authors missing tests** to
  close gaps; Phase 8 replays prior-layer journeys (regression) and checks coverage.
- **`layer_gates` schema** (`product-context-schema.yaml` + the generated gate loop):
  reconciled to one canonical list shape and enriched with a two-phase `status`
  (`scripted_passed` → `passed`), a `coverage` block (`criteria_total` /
  `criteria_covered` / `uncovered`), and structured `evidence` (`scripted` / `journeys`
  / `matrix`). Older gates without these keys still parse.
- **`/aep-dispatch` + `/aep-wrap`**: dispatch reports a `scripted_passed` gate as
  "machinery green, dogfood pending" (still blocks the next layer); wrap performs the
  **two-phase flip** (all applicable tiers green + coverage complete-or-waived +
  regression replay), then **asks the human before advancing** to the next layer.
- **`/aep-workflow-feedback`**: pushes skill improvements downstream via a deliberate
  skills-CLI **re-pin** (README upgrade flow) instead of the removed `sync-downstream.sh`.

### Removed

- **`/aep-testing-guide` skill** — content redistributed into
  `/aep-e2e-skill-scaffolding` references and `scaffold/references/workspace-hook.md`.
- **Legacy maintainer scripts** `scripts/sync.sh`, `scripts/sync-downstream.sh`,
  `scripts/migrate-downstream-layout.sh` — superseded by the `skills` CLI as the
  canonical install/upgrade mechanism.

## [2.2.0] - 2026-06-23

Add a **dynamic-workflow pattern** — `/aep-workflow` — that codifies "a harness for
every task": when (and when not) to have Claude write a custom multi-agent harness
for a task, plus the reusable sub-pattern catalog (classify-and-route,
fan-out-and-synthesize, adversarial verification, generate-and-filter, tournament,
loop-until-done). It frames workflows as a structural fix for three failure modes of
long single-context work — agentic laziness, self-preferential bias, and goal drift —
and cross-links the narrow `aep-executor` `workflow` backend, `/aep-gen-eval`
(adversarial verification), and `/aep-autopilot` (the long-lived loop) rather than
duplicating them. Source and rationale:
[`docs/research/dynamic-workflows.md`](docs/archive/v4/research/dynamic-workflows.md).

### Added

- **`/aep-workflow` skill** (`patterns`): dual library + standalone skill (same shape
  as `/aep-gen-eval`) covering the failure modes, the "should I even use a workflow"
  judgment, invocation (`ultracode`, "…with workflow", `/loop` + `/goal`, token
  budgets, save-as-template), and the AEP touchpoints. Registered in
  [`marketplace.json`](.claude-plugin/marketplace.json) `patterns` plugin.
- **Sub-pattern catalog** (`patterns/workflow/references/pattern-catalog.md`): the six
  sub-patterns with intent, the Workflow primitive to use (`parallel` barrier vs
  `pipeline` no-barrier vs loop), AEP examples, and skeletons; plus architectural
  levers (per-agent model, worktree isolation, quarantine, token budgets, resumability).
- **Research note** `docs/research/dynamic-workflows.md` (linked from the README
  Documentation list).

### Changed

- **`/aep-executor`** (SKILL.md + `references/backends.md`): the narrow "Mode:
  workflow" now points to `/aep-workflow` for the general pattern catalog and the
  "when to reach for a workflow" judgment.
- **`/aep-gen-eval`**: notes that adversarial verification in `/aep-workflow` is the
  generalized, N-verifier form of generator/evaluator separation.

## [2.1.0] - 2026-06-16

Add an **object-first design stage** — `/aep-model` — that turns the verb-first
story map into a noun-first **Object Map** (OOUX/ORCA) before UI is built, so build
agents stop inventing one-step-one-screen task-wizard UIs. The structural UI plan
(objects, attributes, relationships, CTAs, screens) is auto-drafted from artifacts
AEP already produces, human-approved at a short gate, then governs build — leaving
only taste (look/voice/journey) to `/aep-calibrate`. Background and the verb-first
vs noun-first analysis: [`docs/research/ooux-object-modeling.md`](docs/archive/v4/research/ooux-object-modeling.md).

### Added

- **`/aep-model` skill** (`product-context`): runs ORCA (Objects → Relationships →
  Calls-to-action → Attributes → screens) to draft an Object Map, takes a short
  human review gate (object boundaries, primary anchor, task-flow exceptions), and
  writes the approved noun-first blueprint. Sits between `/aep-map` and
  `/aep-dispatch` for UI-facing products. Registered in
  [`marketplace.json`](.claude-plugin/marketplace.json) `product-context` plugin.
- **Object Map artifacts + schemas**: `product/object-model.yaml` (cross-capability
  object ontology) and `product/maps/<capability>/object-map.yaml` (capability-scoped
  ORCA/IA projection), via `_shared/templates/object-model-schema.yaml` and
  `object-map-schema.yaml`. Object-first is the default; task-oriented flows are an
  opt-in escape hatch recorded with a reason.
- **ORCA reference** (`product-context/model/references/orca-process.md`):
  round-by-round derivation from AEP inputs + the object-first/task-oriented decision
  framework and the completeness checks.
- **Glossary terms**: Object Model, Object Map, ORCA, Call-to-Action (CTA), Nested
  Object Matrix, Object-First vs Task-Oriented.
- **Research note** `docs/research/ooux-object-modeling.md` and a `Research` category
  in [`docs/README.md`](docs/README.md).

### Changed

- **Schema** (`product-context-schema.yaml`): adds `stories[].object_model_refs`,
  `stories[].capability`, `architecture.modules[].kind`, and the `object-model`
  quality dimension. Object-map approvals are tracked as thin `calibration.history`
  references — the artifact bodies stay under `product/`, not inlined into
  `product-context.yaml`.
- **`/aep-envision`**: declares the `object-model` structural gate by default for
  UI-facing products.
- **`/aep-map`**: auto-drafts Object Maps after decomposition; sets `module.kind` +
  `story.capability`; flips an approved map to `stale` on re-decompose; routes Next
  Step to `/aep-model`.
- **`/aep-dispatch`**: injects the minimal Object Map slice into a story's context
  package and refuses UI-facing stories without an approved (non-stale) map.
- **`/aep-launch`**: aborts a UI-facing story when no approved Object Map covers it.
- **`/aep-build`**: UI implementation obeys the injected Object Map slice (object structure and CTA grammar; taste still from calibration).
- **`/aep-validate`**: Mode A gains Object Map completeness checks (coverage, object
  homes, anchors, task-flow justification, ref resolution).

All additions are backward-compatible — the object-model path only engages for
UI-facing products that opt in.

## [2.0.1] - 2026-06-16

Operationalize the **dogfood → reflect classifier → story** link so the G6
self-feeding loop fires for **every** dogfood trigger — not just the autopilot
post-merge guard. Previously "feed the report to the `/aep-reflect` classifier"
was prose-only: no adapter parsed the unified markdown report into the classifier's
normalized record, so a standalone / ad-hoc dogfood (and even the guard path) left
findings on disk with no auto-filing. A dogfood that surfaced real bugs would stop
and wait for a human to hand-author stories.

### Added

- **`dogfood_report` source adapter** (`product-context/_shared/references/telemetry-ingestion.md`):
  parses each `##` finding in `.dev-workflow/dogfood-*.md` (unified
  severity/category/repro format) into the normalized observation record the
  `/aep-reflect` Step 2 classifier consumes. Maps Severity → priority, Category →
  `suggested_class` hint, and assigns a deterministic
  `external_id = dogfood:<report>:<hash>` so re-running the same dogfood never
  duplicates stories. Self-describing file glob — not gated by `coverage_check`.
- **`dogfood_report` watch source** (`/aep-watch`): a standalone, local, or
  post-deploy dogfood report is now ingested headlessly — classified, deduped, and
  (under `full_auto` / `watch.auto_create`) auto-filed as a bug/refinement story
  that autopilot dispatches on its next tick. Calibration / discovery /
  opportunity-shift / process findings still surface to a human.

### Changed

- **`dogfood-validation.md`** "On issue" — replaced the prose assertion with the
  concrete adapter + watch ingestion path, and made the report-file path an
  explicit contract: findings left only in chat are a dead end.
- **`/aep-reflect` Step 1** — adds `.dev-workflow/dogfood-*.md` to the gathered
  feedback sources (was omitted), normalized via the same adapter `/aep-watch` uses.
- **`/aep-build` Phase 6** — write the dogfood report file even when findings are
  clean, since that path is the ingestion contract.

## [2.0.0] - 2026-06-16

The **autonomy loop** release. Closes the loop-engineering gaps identified in
`docs/research/loop-engineering-autonomy-gap.md` (G2–G7) and adds a `full_auto`
master switch. Every new capability defaults to **human-in-the-loop** — autonomy
is opt-in via `topology.routing` flags.

### Added

- **`/aep-watch` skill** (G6) — continuously ingests telemetry / error streams /
  bug trackers, classifies findings with the `/aep-reflect` classifier, and
  auto-files bug/refinement stories so reflect→dispatch becomes self-feeding.
- **Change-strategy recovery ladder** (G2) — `gen-eval/references/recovery-ladder.md`;
  on repeated eval FAIL the build climbs same-fix → re-ground → fresh
  `native-bg-subagent` generator → decompose **before** the `eval_not_converging`
  human gate.
- **Host-aware post-deploy dogfood** (G4b) — `executor/references/dogfood-validation.md`:
  `dogfood_method()` (Claude → agent-browser; Codex → native in-app browser /
  computer-use, or Playwright headless) + `target_url()` (config-first, CI fallback).
- **Post-merge guard** (G4a) — `autopilot/references/post-merge-guard.md` + tick
  Step ③.5: monitors merged stories' deploy health; dogfood issues → reflect story;
  hard regression → conservative `auto_revert` (default off, warn + escalate).
- **Telemetry-driven reflect** (G5) — `reflect/references/telemetry-ingestion.md`:
  automated source ingestion + quantitative outcome-contract auto-evaluation.
- **Telemetry source determination** — projects decide sources via a hybrid
  metric-driven rule: `/aep-scaffold`/`/aep-onboard` detect the observability stack
  (candidate sources); `/aep-map` binds each quantitative `success_metric` +
  `health_signal` to a source (`metric_map`); a shared `coverage_check()` lets
  `/aep-watch`, `/aep-reflect`, and the post-merge guard **block auto when the
  binding is incomplete** instead of silently no-op'ing.
- **Visual Design evaluator dimension** (G3) — vision-model scoring of screenshots
  against the design system, for both Claude and Codex (multimodal).
- **`full_auto` master switch** (A1) — `topology.routing.full_auto` (default false)
  gates the strategic human pauses (design escalation, qualitative outcome eval);
  implies `auto_design` + `auto_outcome_eval` + `watch.auto_create`. New config keys
  added to the product-context schema.

### Changed

- `/aep-build` Phase 5 climbs the recovery ladder; Phase 6 dogfood is host-aware
  (degrades instead of skipping when agent-browser is absent).
- `/aep-reflect` Step 1 supports automated ingestion; Step 2.75 auto-evaluates
  quantitative outcome contracts (qualitative still pauses unless `full_auto`).
- `/aep-autopilot` gains the post-merge guard step and `full_auto`-aware routing;
  loop hygiene unified on `--max-turns` (G7).

### Fixed

- Carries forward the v1.8.0 executor fix (claude-team removed; `native-bg-subagent`
  default + post-spawn liveness probe). Every new spawn path uses it.

## [1.8.0] - 2026-06-15

### Changed

- **Executor: removed the `claude-team` backend.** Its agent-teams spawn path
  fails silently on Claude Code ≥ 2.1.x — the launch command is truncated in a
  detached `claude-swarm` tmux pane and never submitted, so no worker starts,
  yet the team roster still reports the member "active". `native-bg-subagent`
  replaces it as the Claude Code default. The agent-teams env flag is no longer
  consulted and there is no "…with agent team" opt-in. See
  [`docs/decisions/remove-claude-team.md`](docs/archive/v4/decisions/remove-claude-team.md).
- Orphan/stuck detection now decides liveness by the **real-liveness probe**
  (process/agent exists AND worktree shows activity), never by roster/state
  membership.

### Added

- **`native-bg-subagent` executor backend** (Claude Code default): Agent tool
  with `run_in_background: true`, no team. Success signature is a bare-hex
  `agentId` + JSONL `output_file`; steered via `SendMessage(to: agentId)` +
  `feedback.md`; human gate is gate-and-park.
- **Mandatory post-spawn liveness probe** with auto-fall-back to
  `native-bg-subagent` on failure
  (`skills/patterns/executor/scripts/spawn-liveness-probe.sh`).
- Explicit **one launch = one worktree = one subagent = one story** invariant in
  `/aep-launch` (the `compile_mode: grouped_change` story group is the one
  documented exception).

### Fixed

- `claude-bg` is now gated on `BG_AVAILABLE`; documented that the `claude --bg`
  one-shot spawn flag was removed on Claude Code ≥ 2.1.x (so claude-bg is skipped
  there and native-bg-subagent is used).

## [1.7.0] - 2026-06-11

**Goal-driven autopilot driver**: `/aep-autopilot` now keeps itself ticking with
a **goal driver** by default — the host-native `/goal` primitive (Claude Code
v2.1.139+ and Codex's experimental `goals` feature) — which re-fires a tick when
there is work and **self-terminates** when the current layer is complete or a
human-judgment gate is hit. The fixed-interval `/loop` driver is retained as a
fallback (`--loop`). Only the _driver_ changes; the 7-step CHECK→ACT tick, the
delegated cheap CHECK, the signals protocol, and the orchestrator boundary are
unchanged. Decision record:
[`docs/decisions/goal-driven-autopilot.md`](docs/archive/v4/decisions/goal-driven-autopilot.md).

### Added

- **Goal driver (default)** — `/aep-autopilot` with no `--loop` flag builds a
  one-layer goal condition and drives it via `/goal`: "layer N complete (all
  stories merged + wrapped) OR autopilot paused". Scoped to **one layer per run**
  — it stops at the layer boundary so the human runs the layer gate / `/aep-reflect`
  and re-invokes for the next layer. Native and near-symmetric on both hosts
  (Claude Code Haiku-evaluator Stop hook; Codex persisted thread goal with
  `token_budget`).
- **Per-tick surface + wait tail (step ⑦, goal driver only)** — each tick
  surfaces a **signals-only** `AUTOPILOT …` status line for the goal evaluator to
  judge (boundary-safe: never workspace code), then waits a bounded **floor**
  (default `5m`, `--floor`) before ending the turn. The floor is the anti-hot-loop
  mechanism — CC uses `Monitor` with a hard timeout (a raw foreground `sleep` is
  blocked in a turn); Codex uses shell `sleep`.
- **Goal-driver flags** — `--floor <dur>` (per-tick wait floor) and
  `--max-turns <n>` (runaway backstop, default `200`); on Codex a `token_budget`
  is set as the hard wall (soft-stops to `budget_limited`).

### Changed

- **`/aep-autopilot` default behavior** — the default driver is now goal-driven
  and self-terminating per layer. The command surface is unchanged; `--loop
<interval>` selects the prior fixed-interval behavior exactly.
- **`/aep-autopilot stop`** — cancels whichever driver is active (`/goal clear`
  for the goal driver; `/loop` cancel or cron/launchd removal for the loop
  driver).
- **Driver × backend compatibility** (executor `backends.md`) — the long-lived
  session class now names two in-session variants, `/goal` (default) and `/loop`;
  the goal driver is in-session-only, so the cron/launchd row stays the
  `/loop` / `codex exec` path.

## [1.6.0] - 2026-06-10

**Native-first executor backends**: launch/dispatch/build/autopilot/wrap now
target each host's native parallel-agent machinery instead of tmux+cmux. The
B1–B4 ladder is replaced by named launch modes; every mode still runs its
worker in the AEP-created worktree at `.feature-workspaces/<ws>` with the
file-based signals protocol as the source of truth. Decision record:
[`docs/decisions/native-first-executor.md`](docs/archive/v4/decisions/native-first-executor.md).

### Added

- **`claude-team` mode** — Claude Code agent teams: one teammate per story in a
  **standing team** (TeamCreate once; spawn/shutdown teammates per tick), push
  steering via `SendMessage`, native display via `teammateMode`. Requires the
  experimental `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS` flag (project
  `.claude/settings.json` `env` block; `/aep-onboard` documents it).
- **`claude-bg` mode** — Claude Code native background sessions
  (`claude --bg` / `attach` / `logs` / `stop` / `respawn`): the GA fallback;
  OS-bound, cron-driver compatible, worktree-enforced by process cwd.
- **`codex-subagent` mode** — Codex multi_agent workers (desktop app + CLI)
  with shipped `aep-builder` / `aep-evaluator` roles (`.codex/agents/*.toml`),
  `send_input` steering, and the native approval overlay as a human gate.
- **`codex-exec` mode** — headless `codex exec --cd <worktree>` workers,
  steerable across sessions via `codex exec resume <id>`; the Codex mode for
  cron-driven autopilot and hard cwd isolation.
- **Human-gate protocol (hub-and-spoke)** — `.dev-workflow/signals/needs-human.md`
  - `status.json` `blocked_on: "human"`: host-agnostic record of decisions only
    the human can make. The **main agent is the canonical human console**: the
    question flows back to the orchestrator, the human answers there, and the
    answer is relayed per mode — by push on steerable modes
    (**block-in-place**), or by resuming a parked worker into its worktree on
    batch/pull modes (**gate-and-park**: the worker commits WIP, records the
    gate, and ends its run cleanly). Direct worker surfaces (teammate pane,
    `claude attach`, Codex thread, `tmux attach`) are optional conveniences.
    Gated workspaces count as waiting, not stuck.
- **Workflow mode is now a complete backend** — gate-and-park gives the
  dynamic-workflow fan-out a human-gate path: build agents return a structured
  `gated` result instead of guessing or stalling; the main agent collects
  gated stories after the run, asks the human, and resumes them into their
  existing worktrees (continuation via `resumeFromRunId` or re-launch). New
  "Mode: workflow" recipe in `backends.md`; the `/aep-dispatch … with
workflow` path now creates the `.feature-workspaces/<ws>` worktrees and
  announces gate behavior instead of "no mid-flight feedback".
- **Orphan re-adoption** — lead restarts no longer strand session-bound
  workers: autopilot re-spawns into the existing worktree with the recovery
  bootstrap instead of failing the story.
- New executor references: `claude-native.md`, `codex-native.md`,
  `tmux-session.md`; new `gate()` operation; driver × backend compatibility
  matrix (session-bound vs OS-bound worker lifetimes).
- Autopilot state: `backend`, `agent_id`, `last_liveness_hash` (generalizes
  `last_tmux_hash`), `human_gate` escalation type, `readopted` action.

### Changed

- **Behavior change:** Claude Code with tmux installed no longer auto-selects
  tmux — native modes win. Pin the old workflow with
  `git config aep.executor-backend tmux` (or "…with tmux"). tmux+cmux recipes
  are preserved verbatim as the **`legacy`** mode (generic-host fallback).
- Autopilot accepts any steerable, driver-compatible mode (was: B1/B2 only);
  Codex autopilot is now supported (in-thread ticks → codex-subagent; scheduled
  `codex exec` ticks → codex-exec).
- `/aep-build` Phase 5 evaluator spawn is mode-dispatched: foreground Task
  subagent (Claude native modes) or `codex exec --cd` with the aep-evaluator
  role (Codex modes); the evaluator prompt is delivered at spawn time — no
  sleep/poll/kill-pane on native modes.
- `/aep-wrap` teardown is mode-dispatched (teammate shutdown / `claude stop` /
  `close_agent` / no-op / `tmux kill-session`).
- **Command naming normalized to `/aep-*`** across all skills, README, and
  docs: every AEP skill is invoked by its canonical registered name
  (`/aep-autopilot`, `/aep-dispatch`, `/aep-launch`, …) — the unprefixed forms
  (`/autopilot`, `/launch`) no longer appear, eliminating the prefix confusion.
  Non-AEP commands (`/loop`, `/opsx:*`, Codex `/agent`, `/workflows`) are
  unchanged. (Changelog entries v1.5.0 and older keep their original wording
  as historical record.)

## [1.5.0] - 2026-06-09

Configurable **integration branch**: AEP no longer hardcodes `main`. The branch
that feature work is based off, rebased onto, PR'd into, and where control-plane
commits land is now resolved per-repo, with `main` as the default — so GitFlow
repos (`develop` = integration/staging, `main` = production) work out of the box.

### Added

- **Integration-branch resolution (`$BASE`).** Every git-touching skill resolves
  the integration branch in this order: explicit override
  `git config aep.integration-branch <name>` → auto-detect `develop` if it exists
  → `main`. `git config` is repo-local and shared across worktrees, so `$BASE`
  resolves identically in the main session and inside `.feature-workspaces/`.
- **Two modes, auto-detected.** _single-branch_ (no `develop`): integration =
  production = `main` (unchanged default behavior). _two-branch_ (`develop`
  exists): integration = `develop`; production `main` is promote-only and AEP
  never touches it — promotion `develop` → `main` stays the user's CI/CD or PR
  step, exactly like deployment.
- `aep-git-ref` gains an "Integration Branch" section documenting `$BASE`, the
  modes, the resolver, and the `aep.integration-branch` config key.
- `/onboard` Phase 5 detects the mode and persists `aep.integration-branch`;
  `/scaffold` sets it to `main` for fresh repos.

### Changed

- `/design`, `/launch`, `/build`, `/wrap`, `/dispatch`, `/reflect`, `/calibrate`,
  `/autopilot` (+ tick-protocol), and the executor backend recipe now substitute
  `$BASE`/`origin/$BASE` for the previously hardcoded `main`/`origin/main` in
  worktree creation, rebases, PR base (`--base "$BASE"` / `--target-branch`),
  and control-plane commits. Default-mode behavior is unchanged (`$BASE` = `main`).
- `.claude-plugin/marketplace.json` version `1.4.0` → `1.5.0`.

## [1.4.0] - 2026-06-05

Codex `/launch` now uses Codex-native, worktree-bound subagents for coding
launches by default, while Claude/generic executors keep the tmux session path.

### Changed

- `aep-executor` backend selection now chooses B3 for Codex hosts before checking
  cmux/tmux, so Codex coding launches no longer create tmux sessions just because
  tmux is installed.
- The B3 spawn recipe still creates the standard AEP worktree first
  (`.feature-workspaces/<name>` on `feat/<name>`), then starts the Codex
  worker/subagent with an explicit "operate only in this worktree" contract.
- `/launch`, `/dispatch`, `/build`, and `/autopilot` docs now distinguish Codex
  subagent launches from steerable tmux sessions. Autopilot remains B1/B2-only
  because it requires live `nudge()`/`liveness()`.
- `.claude-plugin/marketplace.json` version `1.3.2` → `1.4.0`.

## [1.3.2] - 2026-06-05

Fixes how `/launch` and the executor attach a cmux review surface (reported and
verified from a downstream session).

### Fixed

- **cmux detection no longer requires `$CMUX_SOCKET`.** A host where the `cmux` CLI
  is reachable but `$CMUX_SOCKET` is unset (Claude Code inside a cmux-managed tmux
  session) wrongly fell back to headless B2. Detection now keys on "cmux CLI
  reachable **and** a target pane resolves" (`cmux tree` `◀ here` / `$CMUX_PANE_ID`).
- **The review tab opens as a sibling of the orchestrator's own tab.** The old bare
  `cmux new-surface` defaulted to an unset `$CMUX_WORKSPACE_ID`; `/launch` now
  resolves the orchestrator's pane from `cmux tree` and opens the tab with
  `new-surface --workspace <ws> --pane <pane> --focus true`. `cmux new-workspace`
  (a separate top-level workspace) is kept out of the launch path.
- **Bootstrap is sent before the cmux surface attaches.** An attached cmux surface
  focuses the tmux composer and blocks external `send-keys`, so the bootstrap
  couldn't land. Reordered to: spawn tmux → wait ready → send bootstrap via
  `tmux send-keys` → then attach the cmux tab.
- `.claude-plugin/marketplace.json` version `1.3.1` → `1.3.2`.

## [1.3.1] - 2026-06-05

Onboarding refinements: OpenSpec is now a required install step, and the optional
memory supplement is wired as a thin layer over AEP's native lessons loop.

### Changed

- `/onboard` and the README "Agent prompt" now install the **OpenSpec CLI** as a
  REQUIRED step (`npm install -g @fission-ai/openspec@latest`, Node >= 20.19). AEP's
  skills shell out to `openspec`, but the delegated install never ensured it.
- The optional **memory supplement** (`project-memory` + `memory-forge`) now layers onto
  AEP's existing lessons loop instead of a parallel one. AGENTS.md gets a concise
  `## Memory & Learning Loop` section mapping recall → `/dispatch`, persist → `/wrap`, and
  distill → `/reflect` / pre-PR. AEP still captures via `/build` → `.dev-workflow/lessons.md`
  → `/wrap` → `lessons-learned/`; the supplement adds qmd semantic recall plus
  distillation-to-skills on top.
- `.claude-plugin/marketplace.json` version `1.3.0` → `1.3.1`.

### Fixed

- Corrected the OpenSpec install command in the `/onboard` and `/scaffold` tool tables:
  both listed `bun add -g openspec`, which installs the wrong npm package (OpenSpec's CLI
  is published as `@fission-ai/openspec`).

## [1.3.0] - 2026-06-04

Adds an optional supplement and modernizes onboarding to the `npx skills` installer.

### Added

- Optional **supplement** pointer to [`memorysaver/skills`](https://github.com/memorysaver/skills)
  in the README and `/onboard`: `project-behavior` (scaffold an `AGENTS.md` behavior pack),
  `project-memory` (git-committable memory system), and `memory-forge` (distill lessons into
  skills). The `/onboard` and README "Agent prompt" flows now **always ask** whether the user
  wants the `AGENTS.md` behavior config and the memory system before installing either.

### Changed

- `/onboard` (aep-onboard) Phase 1 install modernized from the legacy
  `/plugin marketplace add` and `/plugin install` commands to project-level
  `npx skills add memorysaver/agentic-engineering-patterns@<latest-tag>` (pin to the latest
  release, commit the installed files), matching the README install guide.
- `.claude-plugin/marketplace.json` version `1.2.0` → `1.3.0`.

## [1.2.0] - 2026-06-04

Host-agnostic executor: the feature lifecycle now runs under Claude Code **or**
Codex, with or without tmux/cmux, and (on explicit opt-in) as a Claude Code
dynamic workflow. `B1` (tmux + cmux) reproduces the prior behavior byte-for-byte,
so existing installs are unaffected. Decision record:
[`docs/decisions/host-agnostic-executor.md`](docs/archive/v4/decisions/host-agnostic-executor.md).

### Added

- New `aep-executor` utility skill (in the `patterns` group) with a uniform
  operation contract (`detect` / `spawn` / `spawn_evaluator` / `nudge` /
  `liveness` / `check` / `monitor` / `present` / `teardown`) and a recipe per
  backend.
- `executor.check(prompt, schema)` — run a read-only analysis prompt in a
  **cheap, context-isolated** agent (Claude Code Haiku subagent / Codex
  `codex exec` cheap one-shot) and return only its compact JSON result.
- Four execution backends, selected automatically from env markers
  (`$CLAUDECODE`, `$CODEX_*`, `$CMUX_SOCKET`, `$TMUX`) plus `command -v`:
  **B1** session in tmux + cmux tab, **B2** session in tmux (no cmux),
  **B3** native subagent (Desktop / no-tmux fallback), **B4** dynamic-workflow
  fan-out (explicit "…with workflow" opt-in, Claude Code only).
- Codex as a first-class executor alongside Claude Code.

### Changed

- `/launch`, `/build` (Phase 5 evaluator), `/autopilot`, `/dispatch`, `/onboard`,
  and `/wrap` now delegate spawning/steering/teardown to the executor abstraction.
- `/autopilot` ticks now split into **CHECK → ACT**: the read-heavy analysis
  (state, workspace signals, PR status) and the state write run in a cheap delegate
  via `executor.check()`, so the long-lived orchestrator session's context/token
  cost stays low; the orchestrator only executes the few emitted actions (nudge,
  wrap, launch, escalate). The default tick interval stays **5m**.
- Periodic driver is now documented per host: Claude Code `/loop` (in-session);
  Codex has no `/loop`, so schedule `codex exec "/autopilot tick"` via launchd / cron
  / a sleep-loop (each tick already runs isolated + cheap).
- `cmux` is now optional (auto-detected) rather than a hard dependency; `tmux` is
  recommended but no longer an abort-on-missing requirement in `/onboard`.
- `.claude-plugin/marketplace.json` version `1.1.0` → `1.2.0`.

### Fixed

- Removed the bogus `--rc` flag (not a real Claude Code parameter).
- Corrected the per-host CLI invocations, verified against Claude Code 2.1.161 and
  Codex 0.130.0: session backends use the interactive command
  (`claude --dangerously-skip-permissions` / `codex --dangerously-bypass-approvals-and-sandbox`),
  headless paths use `claude -p …` / `codex exec …`. Codex sessions no longer
  (incorrectly) used the non-interactive `codex exec`.
- Readiness probe is executor-aware (`❯` for claude, timed wait for codex).
- Multi-line prompts/nudges sent via `tmux send-keys -l` + a separate `Enter`
  (was submitting line-by-line).
- The gen/eval evaluator is always worktree-bound (eval-protocol Context labels
  name the spawn mechanism, not a read-only or CI use case).
- `/wrap` now kills the tmux session before removing the worktree, fixing an
  orphaned-session leak across autopilot runs.

## [1.1.0] - 2026-06-03

### Added

- Installable via the open [Agent Skills](https://agentskills.io/) format —
  `npx skills add memorysaver/agentic-engineering-patterns -a claude-code --skill '*'`.
- `aep-` prefix on all skill names for namespace isolation.
- Shared-resource materialization (`skills/product-context/_shared/` +
  `scripts/build-skills.sh`) keeping each skill self-contained, with a
  `skills:check` drift guard wired into the pre-commit hook.

### Changed

- README install docs refocused on `npx skills add` (maintainer `sync.sh` /
  `sync-downstream.sh` retained for the downstream-projects workflow).
- `.claude-plugin/marketplace.json` version `1.0.0` → `1.1.0`.

## [1.0.0] - 2026-04-29

First stable baseline after the Jujutsu → git migration. Decision record:
[`docs/decisions/migrate-from-jj-to-git.md`](docs/archive/v4/decisions/migrate-from-jj-to-git.md).

### Added

- Pure git + `git worktree` execution model (`.feature-workspaces/<name>` on a
  `feat/<name>` branch per parallel agent).
- Idempotent `/launch` pre-launch orphan-cleanup (orphan branch + worktree
  registration).
- `scripts/smoke-test-worktree.sh` for reproducible worktree-mechanics checks.
- `/git-ref` skill documenting the AEP git + worktree conventions and recovery.

### Changed

- Linear commit-per-task implementation: `tasks.md` rows map 1:1 to commits,
  squash-merged at PR time.

### Removed

- Jujutsu (one-shot migration, no dual-mode period) and the `/jj-ref` skill.

[4.1.0]: https://github.com/memorysaver/agentic-engineering-patterns/compare/v4.0.0...v4.1.0
[4.0.0]: https://github.com/memorysaver/agentic-engineering-patterns/compare/v3.3.1...v4.0.0
[3.0.0]: https://github.com/memorysaver/agentic-engineering-patterns/compare/v1.5.0...v3.0.0
[1.5.0]: https://github.com/memorysaver/agentic-engineering-patterns/compare/v1.4.0...v1.5.0
[1.4.0]: https://github.com/memorysaver/agentic-engineering-patterns/compare/v1.3.2...v1.4.0
[1.3.2]: https://github.com/memorysaver/agentic-engineering-patterns/compare/v1.3.1...v1.3.2
[1.3.1]: https://github.com/memorysaver/agentic-engineering-patterns/compare/v1.3.0...v1.3.1
[1.3.0]: https://github.com/memorysaver/agentic-engineering-patterns/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/memorysaver/agentic-engineering-patterns/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/memorysaver/agentic-engineering-patterns/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/memorysaver/agentic-engineering-patterns/releases/tag/v1.0.0
