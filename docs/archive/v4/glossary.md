# AEP Glossary — Ubiquitous Language

Precise definitions for every term used across AEP skills. Following [Domain-Driven Design](https://martinfowler.com/bliki/UbiquitousLanguage.html), a shared vocabulary eliminates ambiguity — when a skill says "layer" or "slice", it means exactly what this glossary defines.

Terms are grouped by domain and alphabetized within each group. **Bold terms** indicate cross-references to other glossary entries.

---

## Structural / Architectural

### Activity

A discrete step in the user's journey, representing a user-facing verb (e.g., "Upload Selfie", "Generate Avatar"). Activities form the horizontal axis of a Jeff Patton story map. Each activity has an `id`, `name`, `description`, `order` (left-to-right sequence), and `layer_introduced` (which **Layer** first enables it).

**Where it appears:** `product-context.yaml` → `product.activities`; `/aep-envision` extracts them; `/aep-map` maps **Stories** to them.

> "The horizontal axis of a Jeff Patton story map. Each activity is a discrete step in the user's journey, ordered left-to-right."
> — product-context-schema.yaml

See also: **Activity Backbone**, **Story**, **Layer**

### Activity Backbone

The ordered sequence of **Activities** representing the core user journey, read left-to-right. Extracted during `/aep-envision` before defining **Layers** — backbone first, releases second. Infrastructure **Stories** that don't map to any activity leave their `activity` field as `null`.

**Where it appears:** `/aep-envision` Phase 1; `/aep-map` Step 2 (activity mapping).

See also: **Activity**, **Walking Skeleton**

### Context Document

The precise product definition produced by `/aep-envision` Phase 1. Contains the problem statement, persona with JTBD (Jobs to Be Done), MVP boundary (in-scope, out-of-scope, deferred), stack constraints, **Layer** definitions, success criteria, open questions, decisions, and stress-test results. Every statement must be convertible into a verification condition.

**Where it appears:** `product-context.yaml` → `product` section.

> "Every assumption left implicit will be resolved by a downstream agent through guesswork. This phase makes every assumption explicit."
> — /aep-envision SKILL.md

See also: **Opportunity Brief**, **product-context.yaml**

### Execution Slice (Wave)

A batch of **Stories** within a **Layer** that have no mutual dependencies and can run fully in parallel. Also called a **Wave** — the user-facing term used in autopilot reporting (e.g., "Wave 1 launched: auth-setup, db-schema, api-scaffold"). Waves are numbered sequentially — Wave 1 runs first, then Wave 2 after Wave 1 completes. `/aep-dispatch` can batch-dispatch all ready stories in a wave at once.

**Where it appears:** `product-context.yaml` → `stories[].slice`; `/aep-map` Step 3 computes them; `/aep-dispatch` uses them for batch dispatch. Presented as "Wave N" in user-facing output.

See also: **Story**, **Layer**, **Dispatch**

### Interface Contract

The exact API surface between two **Modules** — endpoints, request/response data structures, error codes, and SLA expectations. These are not documentation; they are executable specifications enforced by contract tests. An amendment log tracks when boundaries need to change.

**Where it appears:** `product-context.yaml` → `architecture.interfaces`; `/aep-map` Step 1 defines them.

> "For every module-to-module connection, define the exact API surface — endpoints, data shapes, error contracts."
> — /aep-map SKILL.md

See also: **Module**, **System Map**

### Layer

A horizontal slice of enrichment across the **Activity Backbone**. Layer 0 is the **Walking Skeleton** — the thinnest end-to-end path. Integer layers (1, 2, ...) add capabilities. `.5` layers (0.5, 1.5, 2.5) are **Alignment Layers** — human checkpoints where the team pauses agent execution to **Calibrate** one or more **Quality Dimensions**. All stories within a layer are built before advancing to the next. Advancement is gated by a **Layer Gate**.

**Where it appears:** `product-context.yaml` → `product.layers` and `stories[].layer`; `/aep-envision` defines them; `/aep-map` assigns stories to them.

See also: **Walking Skeleton**, **Layer Gate**, **Release Line**, **Alignment Layer**

### Layer 0 (Walking Skeleton)

The first and most important **Layer**. A horizontal slice across the **Activity Backbone** — the thinnest story from each user activity, strung together so a user can complete the crudest possible end-to-end journey. Validates the architecture at minimum cost before going deep into any module.

**Where it appears:** `/aep-envision` Phase 1 (defines the Layer 0 MVP contract); `/aep-map` Step 2 (ensures every activity has at least one Layer 0 story).

> "Build a skeleton that can walk before building a perfect leg."
> — /aep-map SKILL.md

See also: **Layer**, **Layer Gate**, **Activity Backbone**

### Layer Gate

An integration test that verifies a completed **Layer** works as a whole — testing emergent behavior at integration boundaries, not the sum of individual story tests. Layer 0's gate tests the exact MVP user journey end-to-end. Must pass before advancing to the next layer.

**Where it appears:** `product-context.yaml` → `layer_gates[]`; `/aep-dispatch` checks gate status before advancing; `/aep-autopilot` pauses on gate failure.

See also: **Layer**, **Walking Skeleton**

### Module

A major component with a clear responsibility boundary. Each module defines what it does, what it does NOT do (boundary definition), what state/resources it owns, what it depends on, and its technology stack. Wrong module boundaries cost more than any implementation bug.

**Where it appears:** `product-context.yaml` → `architecture.modules`; `/aep-map` Step 1 defines them.

See also: **Interface Contract**, **System Map**

### Opportunity Brief

A deliberately short (one-page) document produced by `/aep-envision` Phase 0 that captures the core bet: "I believe [target user] has [problem], and I can build [solution] because [advantage]." Includes counter-arguments, kill criteria, and an explicit proceed/kill/defer decision.

**Where it appears:** `product-context.yaml` → `opportunity` section.

See also: **Context Document**, **Kill Point**

### Release Line

A horizontal boundary separating **Layers** in the story map. Conceptually, cutting a release line means "everything above this line is shippable." Layer assignments are pencil marks — `/aep-reflect` can promote or demote stories between layers (re-slicing) without requiring an architecture review, unless **Interface Contracts** changed.

**Where it appears:** `docs/release-line-adjustments.md`; `/aep-reflect` Step 2.5 (re-slice the map).

See also: **Layer**, **Feedback Classification**

### Story

The atomic unit of work in AEP. A self-contained spec that a single agent can implement without asking questions. Each story includes: what changes (observable behavior), acceptance criteria (automatable as tests), layer, module, activity, slice, dependencies, interface obligations, files affected, and verification strategy. Stories follow a state machine: `pending → ready → in_progress → in_review → completed` (or `blocked` / `failed` / `deferred`).

**Where it appears:** `product-context.yaml` → `stories[]`; `/aep-map` creates them; `/aep-dispatch` scores and assigns them; `/aep-build` implements them.

See also: **Execution Slice (Wave)**, **Dispatch Score**, **Story Graph**

### Story Graph

A directed acyclic graph (DAG) of **Stories** organized by **Layer**, showing dependencies and parallelism opportunities. Produced by `/aep-map` Step 3. The graph determines the **Critical Path**, **Execution Slices**, and **Dispatch Scores**.

**Where it appears:** `/aep-map` Step 3 produces it; `/aep-dispatch` Step 3 computes scores from it.

See also: **Story**, **Execution Slice**, **Critical Path**

### System Map

The architectural blueprint produced by `/aep-map` Step 1. Contains **Modules** with responsibility boundaries, **Interface Contracts**, data flows for each user journey, third-party integration points with failure modes, and architecture decision records (ADRs). Requires human review and approval before proceeding to story decomposition.

**Where it appears:** `product-context.yaml` → `architecture` section.

See also: **Module**, **Interface Contract**

### User Story Map

The visual structure that organizes all AEP work, based on [Jeff Patton's User Story Mapping](https://www.jpattonassociates.com/user-story-mapping/). Read left-to-right for the user journey (**Activity Backbone**), top-to-bottom for enrichment (**Layers**). Within each layer, **Waves** group stories that can run in parallel. `.5` **Alignment Layers** insert human calibration checkpoints between integer build layers. **Release Lines** cut horizontally across the map to define shippable increments.

**Where it appears:** README.md (full ASCII diagram); the structure is implicit in `product-context.yaml` via `product.activities` (columns), `stories[].layer` (rows), and `stories[].slice` (waves).

See also: **Activity Backbone**, **Layer**, **Execution Slice (Wave)**, **Story**, **Alignment Layer**, **Release Line**

---

## Execution / Workflow

### Control Plane

The "thinking" half of the AEP workflow — where humans and AI collaborate on high-leverage decisions: goals, decomposition, architecture, priorities, and feedback. Produces `product-context.yaml` as its primary artifact. Skills: `/aep-envision`, `/aep-map`, `/aep-validate`, `/aep-dispatch`, `/aep-reflect`.

**Where it appears:** README mental model; `/aep-dispatch` bridges Control Plane to **Execution Plane**.

> "You + AI collaborate on high-leverage decisions: goals, decomposition, architecture, priorities, feedback."
> — README.md

See also: **Execution Plane**, **Two-Session Model**

### Convergence Pipeline

The three-phase pipeline that carries build-time runtime signal past worktree teardown and back into the feedback loop: **Convergence Gather** (deterministic, per story — `/aep-wrap` step 2.5 writes an **Execution Record** into the pre-archive change dir so the archive move carries it), **Layer Distillation** (judgment, per layer, isolated, proposal-only), and reflect ingestion (the `distillation` adapter). Determinism boundary: mechanism decides WHEN and validates SHAPE; an isolated agent owns the judgment; skill amendments are proposal-only.

**Where it appears:** `/aep-wrap` step 2.5 + Reflect and Advance; `aep-wrap` `references/convergence.md` (producer contract); `docs/archive/v4/decisions/build-convergence-pipeline.md`.

See also: **Execution Record**, **Layer Distillation**

### Critical Path

The longest dependency chain through the **Story Graph** within the active **Layer**. A critical-path story delayed by one hour delays the entire layer by one hour. Stories on the critical path receive maximum urgency in the **Dispatch Score** formula.

**Where it appears:** `/aep-dispatch` Step 3 (critical_path_urgency scoring dimension).

See also: **Dispatch Score**, **Story Graph**

### Dispatch

The act of selecting a **Story** from the ready queue, locking it (`status → in_progress`), creating an **OpenSpec Change** with a **Context Package**, and handing off to `/aep-design` or `/aep-launch`. Follows a 7-step protocol: sync signals → cascade states → score stories → present queue → dispatch lock → create OpenSpec change → hand off.

**Where it appears:** `/aep-dispatch` skill; `/aep-autopilot` Step 6.

See also: **Dispatch Score**, **Dispatch Lock**

### Dispatch Lock

The mechanism that prevents double-dispatch. When a story is selected, its status is updated to `in_progress` and the YAML is committed to git _before_ the workspace is created. A second `/aep-dispatch` run reads `in_progress` from the committed YAML and skips the story.

**Where it appears:** `/aep-dispatch` Step 5.

### Dispatch Score

The priority formula used to rank **Stories** in the ready queue:

```
dispatch_score = (business_value + unblock_potential + critical_path_urgency + reuse_leverage) / (complexity_cost + ambiguity_penalty + interface_risk)
```

- **Business value** (1–10): from `story.business_value` if set, otherwise derived from priority (critical=10, high=7, medium=4, low=1)
- **Unblock potential** (0–10): min(10, count_of_dependent_stories × 2)
- **Critical path urgency** (0–10): 10 if on critical path, otherwise decreasing with slack
- **Reuse leverage** (0–10): min(10, count_of_modules_depending_on_output × 3) — for shared enablers
- **Complexity cost** (denominator): S=1, M=2, L=4
- **Ambiguity penalty** (0–5): +2 if <3 acceptance criteria, +1 each for missing interfaces/files/open questions
- **Interface risk** (0–3): +1 per interface contract touched

**Where it appears:** `/aep-dispatch` Step 3; `/aep-autopilot` Step 6; `product-context.yaml` → `stories[].dispatch_score`.

See also: **Critical Path**, **Dispatch**

### Execution Plane

The "doing" half of the AEP workflow — where agents receive precise specs and build autonomously. Agents work in isolation, communicate through structured artifacts and **Signal Files**, and produce merged PRs. Skills: `/aep-design`, `/aep-launch`, `/aep-build`, `/aep-wrap`.

**Where it appears:** README mental model.

See also: **Control Plane**, **Two-Session Model**

### Execution Record

The deterministic per-story manifest the **Convergence Pipeline**'s gather phase writes to `openspec/changes/<name>/convergence/execution-record.yaml` before the OpenSpec archive: story identity (`story_id`, `merge_commit`, `pr_url`, `cost_usd`), `lessons_present`, `gathered_files`, gen-eval round summaries, review findings. Every field is best-effort — a missing source degrades to explicit `null`; the gather never fails a wrap.

**Where it appears:** `/aep-wrap` step 2.5; schema in `aep-wrap` `references/convergence.md`.

See also: **Convergence Pipeline**, **Layer Distillation**

### Layer Distillation

The judgment phase of the **Convergence Pipeline**: when a layer completes (≥1 story, all `completed`/`deferred`, ≥1 `completed`) and no `lessons-learned/retrospectives/layer-<N>.md` exists (the world-derived, idempotent trigger — shared verbatim by `/aep-wrap` and autopilot so they cannot double-fire), an isolated subagent reads the layer's archived **Execution Records** and writes a prose retrospective plus a shape-validated, **proposal-only** distillation (`refinements` / `skill_amendments` / `weak_areas`). The distiller never edits skill files; `/aep-reflect` ingests the output via the `distillation` adapter and a human confirms every classification.

**Where it appears:** `/aep-wrap` → Reflect and Advance → Layer Distillation; `aep-autopilot` `references/tick-protocol.md` → Layer Completion; `references/telemetry-ingestion.md` → Distillation adapter.

See also: **Convergence Pipeline**, **Execution Record**, **World-Derived Resumability**

### Main Session

The interactive Claude Code session where the human works. Runs on the **Integration Branch** (`$BASE` — `main`, or `develop` in two-branch mode). Manages the **Control Plane** — dispatching stories, designing features, launching workspaces, wrapping completed work, and reflecting on feedback. Never reads workspace source code directly; observes workspace progress through **Signal Files** only.

**Where it appears:** Every skill specifies its session context; `/aep-dispatch`, `/aep-design`, `/aep-launch`, `/aep-wrap`, `/aep-reflect` run here.

See also: **Workspace Session**, **Two-Session Model**, **Orchestrator Boundaries**

### Phase

A numbered stage in the feature lifecycle. Phases 1–3 (explore, propose, review) happen on main via `/aep-design`. Phase 0 (workspace init) and Phases 4–12 happen in the **Workspace Session** via `/aep-build`:

| Phase | Name                                     | Session              |
| ----- | ---------------------------------------- | -------------------- |
| 0     | Initialize tracking                      | Workspace            |
| 1–3   | Explore, propose, review                 | Main (`/aep-design`) |
| 4     | Implement linearly (one commit per task) | Workspace            |
| 5     | Code review (gen/eval loop)              | Workspace            |
| 6     | Browser testing (dogfood)                | Workspace            |
| 7     | E2E test script generation               | Workspace            |
| 8     | Review results                           | Workspace            |
| 9     | Cleanup & publish                        | Workspace            |
| 10    | Create PR                                | Workspace            |
| 11    | PR review feedback loop                  | Workspace            |
| 11.5  | Human evaluation (optional)              | Workspace            |
| 12    | Pre-merge checks & merge                 | Workspace            |
| 13    | Archive & cleanup                        | Main (`/aep-wrap`)   |

**Where it appears:** `/aep-design` (1–3); `/aep-build` (0, 4–12); `/aep-wrap` (13).

See also: **Two-Session Model**

### Signal Files

File-based communication between the **Main Session** and **Workspace Sessions**. Located at `.feature-workspaces/<name>/.dev-workflow/signals/`. The concurrency protocol: generators write signals, the main session reads them.

| File                    | Writer       | Reader       | Purpose                                         |
| ----------------------- | ------------ | ------------ | ----------------------------------------------- |
| `status.json`           | Generator    | Main session | Phase, completion %, story status, PR URL, cost |
| `feedback.md`           | Main session | Generator    | Mid-flight instructions                         |
| `eval-request.md`       | Generator    | Evaluator    | Trigger evaluation round                        |
| `eval-response-<N>.md`  | Evaluator    | Generator    | Scoring dimensions, PASS/FAIL                   |
| `ready-for-review.flag` | Generator    | Main session | Signal human review ready                       |

**Where it appears:** `/aep-build` Phase 0 (creates them); `/aep-dispatch` Step 1 (syncs them); `/aep-autopilot` Step 2 (syncs them); `/aep-wrap` (reads them).

See also: **Concurrency Protocol**, **Generator**, **Evaluator**

### Tick

One iteration of the **Autopilot** orchestration loop (default interval: 5 minutes). Each tick is idempotent and targets < 60 seconds of execution. Follows a 7-step protocol: read state → sync signals → wrap completed → guide completion → detect stuck → dispatch new → write state.

**Where it appears:** `/aep-autopilot` skill; `references/tick-protocol.md`.

See also: **Autopilot**, **Tick Lock**

### Tick Lock

A timestamp (`tick_in_progress`) written to `autopilot-state.json` at the start of each **Tick** and cleared at the end. If a new tick fires while a previous one is still running (timestamp < 4 minutes old), it skips. Prevents overlapping ticks.

**Where it appears:** `references/tick-protocol.md` Steps 1 and 7.

See also: **Tick**

### Two-Session Model

The architectural separation between the **Main Session** (human + AI on main branch) and the **Workspace Session** (autonomous agent in an isolated git worktree on a `feat/<name>` branch). Design happens on main (human judgment). Implementation happens in workspace (autonomous execution). Separation eliminates context reset between planning and building.

**Where it appears:** README; `/aep-launch` creates the workspace session; `/aep-build` runs in it; `/aep-wrap` cleans it up.

See also: **Main Session**, **Workspace Session**, **Control Plane**, **Execution Plane**

### WIP Limit

The maximum number of parallel **Workspace Sessions** (default: 5, from `topology.routing.concurrency_limit`). Based on Little's Law: `Lead Time = WIP / Throughput`. Exceeding WIP limits creates traffic jams, not speed — the bottleneck is usually human PR review, not agent velocity.

**Where it appears:** `/aep-dispatch` Step 5; `/aep-autopilot` Step 6.

See also: **Dispatch**, **Workspace Session**

### Workspace Session

An autonomous agent worker bound to an isolated **Git Worktree** on a fresh `feat/<name>` branch — a Claude Code bg subagent (`native-bg-subagent`) or background session, a Codex subagent or exec worker, or (legacy/pinned) a tmux-hosted session, per the executor launch mode. Created by `/aep-launch`, executes `/aep-build` phases 0–12 without user interaction. Communicates progress via **Signal Files**. One worktree per **Story**.

**Where it appears:** `.feature-workspaces/<name>/`; `/aep-launch` creates it; `/aep-build` runs in it; `/aep-wrap` removes it.

See also: **Main Session**, **Two-Session Model**, **Signal Files**

---

## Agent / Pattern

### Autopilot

The fully autonomous orchestration mode. A tick-based state machine that runs the dispatch → launch → monitor → review → wrap → dispatch cycle on a configurable interval (default 5 minutes). Invoked via `/aep-autopilot`. Pauses only for **Design Escalation** or **Layer Gate** failures.

**Where it appears:** `/aep-autopilot` skill; `references/tick-protocol.md`.

See also: **Tick**, **Orchestrator Boundaries**, **Design Escalation**

### Context Assembly

The process of constructing the exact context each agent needs for a **Story**. Consists of three parts: **Stable Prefix** (shared product/architecture context, ~10K tokens, cacheable), story-specific payload (full spec + module + adjacent interfaces + dependency outputs, ~20K tokens), and retrieval instructions (~500 tokens). Measured against the role's token budget to prevent overflow.

**Where it appears:** `/aep-dispatch` Step 6; `product-context.yaml` → `topology.roles[].context_composition`.

See also: **Stable Prefix**, **Context Package**

### Context Package

The pre-assembled directory of context files created by `/aep-dispatch` for each dispatched **Story**. Located at `openspec/changes/<story-id>/.context/` with three files: `stable-prefix.md`, `dependencies.md`, and `retrieval.md`.

**Where it appears:** `/aep-dispatch` Step 6; `/aep-build` Phase 0 reads it.

See also: **Context Assembly**, **Stable Prefix**, **OpenSpec Change**

### Design Lens

The pattern skill (`/aep-design-lens`) that grounds UI/UX design in established HCI/design theory instead of gut feel. Maintains an extensible theory catalog (seven families: usability heuristics, cognitive/perceptual laws, information seeking, data-viz encoding, human-AI/agent UX, evaluation methods, accessibility) plus a product-agnostic method that classifies the user's **tasks + data** to select which lenses apply, then emits design suggestions, a design guideline to build against, and a **Heuristic Health-Check**. Advisory leaf skill — reports by default, persists a standalone markdown file only on request, never writes `product-context.yaml`.

**Where it appears:** `/aep-design-lens` skill; referenced by `/aep-model` (Round 4), `/aep-calibrate` (ux-flow/visual-design), `/aep-validate` (design-quality complement).

See also: **Heuristic Health-Check**, **Calibration**

### Dynamic Workflow

A **Harness** that Claude writes itself, on the fly, for a single task — a deterministic JS script (the Claude Code _Workflow_ tool) that spawns and coordinates context-isolated subagents, instead of running the task in the one default coding harness. Used to counter agentic laziness, self-preferential bias, and goal drift on large/unbounded work. Has a catalog of sub-patterns (classify-route, fan-out/synthesize, adversarial verify, generate-filter, tournament, loop-until-done). Distinct from **Workflow Feedback**.

**Where it appears:** `/aep-workflow` skill; `/aep-executor` `workflow` backend mode; invoked via `ultracode` or "…with workflow".

See also: **Harness**, **Generator/Evaluator Separation**, **Orchestrator**

### Evaluator

The separate agent that reviews a **Generator**'s work. Calibrated toward skepticism because agents praise their own work. Scores across dimensions (e.g., Completeness, Correctness, UX Quality, Security, Code Quality) on a 1–5 scale with hard failure thresholds. Spawned at **Phase** 5 by the generator via `executor.spawn_evaluator()` (foreground Task subagent, `codex exec --cd`, or tmux split per launch mode), not at launch.

**Where it appears:** `/aep-build` Phase 5; `/aep-gen-eval` skill; `/aep-launch` (brainstorms criteria).

> "When asked to evaluate work they've produced, agents tend to respond by confidently praising the work — even when, to a human observer, the quality is obviously mediocre."
> — Anthropic, "Harness Design for Long-Running Application Development"

See also: **Generator**, **Generator/Evaluator Separation**

### Feature Verification

A structured JSON file (`.dev-workflow/feature-verification.json`) listing all verification checks for a feature — each acceptance criterion mapped to a testable condition. Only the **Evaluator** or a human modifies this file; the **Generator** cannot mark its own work as verified.

**Where it appears:** `/aep-build` Phase 0 (created); Phase 5 (**Evaluator** checks against it).

See also: **Evaluator**, **Sprint Contract**

### Generator

The agent that creates artifacts — implements code, writes designs, produces proposals. In the **Two-Session Model**, the workspace agent acts as generator. Cannot honestly evaluate its own work, which is why the **Evaluator** exists as a separate agent.

**Where it appears:** `/aep-build` (workspace agent); `/aep-gen-eval` skill.

See also: **Evaluator**, **Generator/Evaluator Separation**

### Generator/Evaluator Separation

The single most durable pattern from Anthropic's research on agent harnesses. The agent that creates work (generator) and the agent that evaluates it (evaluator) must be separate. Self-evaluation produces inflated scores and rationalized problems. The cost of a second agent is trivial compared to shipping broken work.

**Where it appears:** `/aep-gen-eval` skill (defines the pattern); `/aep-build` Phase 5 (applies it); `/aep-validate` (uses it).

See also: **Generator**, **Evaluator**

### Harness

The infrastructure surrounding an agent to help it succeed — tracking files, signal protocols, recovery scripts, evaluation criteria, verification checklists. Each harness component exists because of a specific failure mode observed in Anthropic's research. Components should be stress-tested as models improve and removed when no longer needed.

**Where it appears:** `/aep-build` Phase 0 (sets up the harness); `.dev-workflow/` directory contains harness artifacts.

| Problem                         | Harness artifact          | Solution                        |
| ------------------------------- | ------------------------- | ------------------------------- |
| Agents self-evaluate leniently  | evaluator-criteria.md     | Separate evaluator              |
| Agent builds wrong thing        | contracts.md              | Sprint contracts                |
| Agent doesn't test thoroughly   | feature-verification.json | Verification checklist          |
| Agent can't resume after reset  | init.sh                   | Session recovery script         |
| No visibility into progress     | status.json               | Signal files                    |
| No mid-flight course correction | feedback.md               | Main session sends instructions |

See also: **Dynamic Workflow** (a harness Claude writes per-task), **Generator/Evaluator Separation**, **Sprint Contract**, **Feature Verification**

### Heuristic Health-Check

The severity-scored audit table produced by the **Design Lens** skill: one row per checkable design expectation, each traced to a theory lens (e.g. `A1` visibility of status, `G3` color independence) and scored on Nielsen's 0–4 severity scale, summarized into an honest verdict on whether the design meets human expectations. Pre-build products get `target` rows instead of scores. A quick-check variant (the Baseline Ten) scores ten distilled cross-family rows and escalates to the full audit on any major finding.

**Where it appears:** `/aep-design-lens` health-check template; opt-in persisted files under `docs/design-review/` (downstream projects).

See also: **Design Lens**, **Generator/Evaluator Separation**

### Machine-Assembled Dispatch Brief

A worker's bootstrap brief whose load-bearing content — the post-lock base SHA (with its STEP-0 rebase line), the worktree self-check, the untrusted-output guard, the verbatim story spec block — is assembled by commands and file reads at dispatch time, never recalled or re-typed by the orchestrating LLM. Anything an LLM re-types drifts; the brief closes the stale-base hazard of host-managed worktree isolation structurally.

**Where it appears:** `/aep-dispatch` (Dynamic Workflow stale-base note); `/aep-launch` Step 3; `aep-autopilot` `references/deterministic-orchestration.md`.

See also: **Typed Gate**, **Mechanical/Judgment Split**

### Mechanical/Judgment Split

The classification underlying deterministic orchestration: **mechanical** steps have a deterministic WHEN and SHAPE (preconditions, state flips, ordering invariants, prompt assembly) and belong behind mechanism — typed gates — because they drift under prose recall; **judgment** steps (implementation, scoring, grouping, prose, diagnosis) belong to agents and skills. The empirical law: every orchestration step living only as recallable prose eventually gets skipped; no step behind a typed gate ever was.

**Where it appears:** `aep-autopilot` `references/deterministic-orchestration.md`; `docs/archive/v4/decisions/deterministic-orchestration.md`.

See also: **Typed Gate**, **Named Refusal**, **World-Derived Resumability**

### Named Refusal

The failure contract of a **Typed Gate**: on unmet preconditions it refuses with named tags (`REFUSING [dependencies-completed]: …`), collecting **every** unmet precondition into one refusal, with an exit-code contract (0 success / 1 refusal / 2 bad invocation). A refusal is a success mode of the gate — the orchestrator fixes the named things and re-runs — never an error to route around.

**Where it appears:** `aep-autopilot` `references/deterministic-orchestration.md` (Pillar 1); `/aep-dispatch` dispatch-lock annotation.

See also: **Typed Gate**, **Mechanical/Judgment Split**

### Orchestrator

The main session agent (or **Autopilot**) that coordinates work across **Workspace Sessions**. Decides what to build, dispatches stories, monitors progress, and triggers wraps. Operates strictly within **Orchestrator Boundaries**.

**Where it appears:** `/aep-dispatch`; `/aep-autopilot`; `/aep-wrap`.

See also: **Orchestrator Boundaries**, **Autopilot**

### Orchestrator Boundaries

The strict separation rules the **Orchestrator** must follow:

1. **Never read workspace source code** — only read **Signal Files**
2. **Never spawn Agent tools for code review** — use `executor.nudge()` instead
3. **Never call `gh pr merge`** — workspace agents own **Phase** 12
4. **Never write eval-response files** — that is the **Evaluator**'s job

These boundaries prevent the orchestrator from becoming an executor and eliminate cross-cutting concerns.

**Where it appears:** `/aep-autopilot` SKILL.md (STOP section); `references/tick-protocol.md`.

See also: **Orchestrator**, **Two-Session Model**

### One-Commit-per-Task Pattern

The Phase 4 implementation pattern: read `tasks.md`, then implement each task in order, committing once per task with a conventional-commit message. The resulting commit history mirrors `tasks.md` 1:1, which makes the PR's commit list a readable table of contents matching the spec. Squash-merge at PR-merge time keeps the integration branch's history clean while preserving the per-task review trail in the PR's commits tab.

**Where it appears:** `/aep-build` Phase 4; `/aep-git-ref` (documents the pattern).

See also: **Feature Branch**, **Git Worktree**

### Sprint Contract

A file (`.dev-workflow/contracts.md`) that explicitly states what success looks like for the current feature — the definition of done, key behaviors, integration requirements. Exists because without explicit success criteria, agents build the wrong thing.

**Where it appears:** `/aep-build` Phase 0 (generated from OpenSpec artifacts).

See also: **Feature Verification**, **Harness**

### Stable Prefix

The shared portion of **Context Assembly** (~10K tokens) that is identical across all agents working in the same **Layer**. Contains: problem statement, constraints, active layer MVP contract, and architecture overview. Cacheable — when dispatching multiple stories, write it once.

**Where it appears:** `/aep-dispatch` Step 6 → `openspec/changes/<id>/.context/stable-prefix.md`.

See also: **Context Assembly**, **Context Package**

### Typed Gate (Typed Verb)

A mechanical lifecycle step moved out of prose and behind mechanism a project owns — a CLI verb, script, or hook — that checks preconditions and refuses with **Named Refusals** instead of trusting the orchestrating LLM to remember instructions. The proven cure for orchestration drift: schema-validated submits, validate-then-write transactions, and exit-code gates held under load where prose checklists did not. AEP ships the pattern, not a runtime — the verbs belong to the project.

**Where it appears:** `aep-autopilot` `references/deterministic-orchestration.md`; `docs/archive/v4/decisions/deterministic-orchestration.md`.

See also: **Named Refusal**, **World-Derived Resumability**, **Mechanical/Judgment Split**

### World-Derived Resumability

Deriving a step's completion from observable world state (git, filesystem) instead of a state file: merged = `git merge-base --is-ancestor`, archived = change dir gone + archive dir exists, torn down = worktree gone. Effectful steps skip when their postcondition already holds — an interrupted run heals by re-running the same command; **gates always re-run** (a gate that can be bypassed by crashing is no gate). State files record intent; the world records fact; they diverge exactly when a run dies mid-step. The **Layer Distillation** trigger (retrospective-file-exists → skip) is an instance.

**Where it appears:** `aep-autopilot` `references/deterministic-orchestration.md` (Pillar 2); `/aep-wrap` guardrails (step-chain postconditions).

See also: **Typed Gate**, **Layer Distillation**

---

## Verification Economics

### Classification Authority

The tamper-resistance rule on the **Failure Class** taxonomy: a FAILing party cannot label its own failure into a spend-reducing class. Each cheaper class has an evidence requirement — `environment` needs a **Named Refusal** tag from a preflight probe; `harness-flake` needs world-derivable reproduction evidence ratified by wrap/reflect; `scope` needs a human acknowledgment — and anything without qualifying evidence defaults to `product-defect`, the class that spends verification.

**Where it appears:** `aep-gen-eval` `references/verification-economics.md`; `docs/archive/v4/decisions/verification-economics.md`.

See also: **Failure Class**, **Named Refusal**, **Environment Preflight Gate**

### Environment Preflight Gate

Probes that run **before any journey/dogfood spend**, checking the preconditions a gate requires — deploy-independent probes (secret names in CI, account fingerprint, env-var wiring) pre-merge on every story, target-bound probes (reachable, bindings, seedable) where journey execution runs. An unmet required precondition is a **Named Refusal** (`REFUSING [dogfood-secret-absent:<NAME>]`) — `environment` by construction, zero scenarios spent. REFUSED (required precondition unmet) ≠ SKIP (optional capability absent) ≠ FAIL (product misbehaved). Probes are declared in the generated e2e skill's `policy.md`, derived per gate from **`live_policy`**.

**Where it appears:** `/aep-build` Phase 6 Step B; `/aep-wrap` layer gate; `aep-autopilot` post-merge guard; `policy.md.tmpl`.

See also: **Classification Authority**, **Failure Class**, **Named Refusal**

### Escape Rate

Post-merge defects traced back to the story that introduced them, per story per **Verification Tier** (escapes ÷ stories at that tier — well-defined even for `light`'s zero rounds). `/aep-reflect` appends each classified escape to the introducing story's `escaped_defects` in its **Execution Record**; ambiguous multi-story escapes attribute to the layer, never to no one. The tightening signal of the calibration loop.

**Where it appears:** `execution-record.yaml` → `verification.escaped_defects`; `telemetry-ingestion.md` (escape-rate ingestion).

See also: **Verification Accounting**, **Verification Tier**

### Failure Class (Failure Taxonomy)

The typed routing label every FAIL acquires per finding, **before any repair spend**: `product-defect` (the built thing is wrong → gen-eval/story path), `environment` (unmet precondition outside the worktree → ops checklist, never a code story, never an eval round), `harness-flake` (test machinery misbehaved → quarantine + harness story), `scope` (the criterion/spec itself is wrong → `/aep-reflect` re-slicing). Distinct from `error_class` (execution mechanics), which stays and maps into it. Carried in typed fields: the dogfood report's `**Failure-Class:**` line, the evaluator's `eval-response-<N>.md`, and `status.json` failure logs.

**Where it appears:** `aep-gen-eval` `references/verification-economics.md` (canon); `dogfood-validation.md`; `eval-protocol.md`; `recovery-ladder.md`.

See also: **Classification Authority**, **Environment Preflight Gate**, **Recovery Ladder**

### Perfect-Score Gate (anti-pattern)

A merge gate requiring a perfect aggregate score ("exactly 5.00/5.00 with zero findings"). What Goodhart's law predicts: it trains the generator to satisfy the evaluator rather than the product, and turns ordinary convergence into round exhaustion. PASS is **zero blocking findings** against the hard-failure thresholds — never perfection.

**Where it appears:** `scoring-framework.md` (Hard Failure Thresholds + Anti-Patterns); `docs/archive/v4/decisions/verification-economics.md` (the project-b `l31-014` counterexample).

See also: **Quality Dimension**, **Verification Ratchet**

### Recovery Ladder

The escalating change-strategy ladder for a stalled eval loop: same fix → re-ground (re-read the full spec from scratch) → fresh generator ("the previous approach failed on X") → decompose (smallest viable slice) → human gate (`eval_not_converging`). Rungs key to position relative to the **Verification Tier**'s round cap. The ladder is `product-defect` machinery only — the **Failure Class** taxonomy step runs at every FAIL before any rung is chosen, and security FAILs / spec contradictions / environment refusals skip it entirely.

**Where it appears:** `aep-gen-eval` `references/recovery-ladder.md`; `/aep-build` Phase 5; `aep-autopilot` ④b escalation.

See also: **Failure Class**, **Verification Tier**, **Generator/Evaluator Separation**

### Referee Asset

Any artifact later verification stands on: test directories, journey specs (including their `paths:` front-matter), the e2e skill's `policy.md`, CI workflow definitions. A diff confined to referee assets is a change to the _referee_, not a cheap change — it floors at the `standard` **Verification Tier**, a negative assertion delta (more test/`Verify` lines removed than added) always forces an evaluation round, and generator edits to CI workflows / journey `paths:` re-scoping trigger a scope refusal. "A generator that edits its own referee is not evidence."

**Where it appears:** `aep-gen-eval` `references/verification-economics.md` (derivation function + evidence classes); `policy.md.tmpl`.

See also: **Verification Tier**, **Tamper-Evident Evidence**

### Tamper-Evident Evidence

Evidence the generator cannot modify. A **Layer Gate** flips to `passed` only with at least one such class in its record: a CI run bound to the merged SHA (workflow definitions outside the diff scope), a journey executed by `/aep-wrap` (executes-never-authors), read-only golden fixtures with a ledger-equality oracle (before/after SHA-256 equality of durable state; screenshots stay diagnostic), or production telemetry via `/aep-watch`.

**Where it appears:** `aep-gen-eval` `references/verification-economics.md`; `wrap` `references/layer-advance.md`; `layer-gate-loop.md`.

See also: **Referee Asset**, **Layer Gate**, **Generator/Evaluator Separation**

### Verification Accounting

The priced, recorded half of verification: the `verification:` block in the **Execution Record** (tier, escalation/drift flags, generator/evaluator model ids, rounds, findings-by-round, scenarios, preflight refusals, cost) with a **mandatory file-derivable sensor floor** — fields computable from artifacts the workflow already writes may not be left null. Suite-level economics live in the human-owned **layer budget box** in the gate evidence doc (expected vs. actual; cold start records actuals only). Unpriced verification grows until it displaces the product.

**Where it appears:** `wrap` `references/convergence.md` (schema + gather sources); `layer-gate-evidence.md.tmpl` (budget box).

See also: **Execution Record**, **Escape Rate**, **Verification Ratchet**

### Verification Ratchet (anti-pattern)

A lessons loop that only ever adds verification — thresholds, scripts, evidence docs — and never prunes it, converging on a process that verifies instead of shipping. Broken by dampened bidirectional calibration: loosening proposals need ≥2 layers of findings evidence and zero unresolved escapes, move one notch per layer, never touch the `sensitive_paths` hard floor, and must condition on model version; tightening has no damper. Proposals only; a human applies them.

**Where it appears:** `aep-gen-eval` `references/verification-economics.md` (calibration rules); `docs/archive/v4/decisions/verification-economics.md`.

See also: **Verification Accounting**, **Perfect-Score Gate**, **Layer Distillation**

### Verification Recipe

The complete output of the tier derivation — **Verification Tier + dimension preset + dimension hard floors** — derived from one input set so depth and rubric never decouple (a `sensitive_paths` story cannot derive `deep` while its evaluator runs a preset without the Security floor). Emitted as the typed artifact `.dev-workflow/verification-recipe.json`; `/aep-build` Phase 5 refuses to start without it. Customization only ratchets up: add dimensions or raise thresholds, never drop a derived hard floor.

**Where it appears:** `aep-gen-eval` `references/verification-economics.md`; `scoring-framework.md` (recipe-derived preset selection); `/aep-launch` (criteria assembly).

See also: **Verification Tier**, **Quality Dimension**, **Typed Gate**

### Verification Tier

The risk-derived verification depth of a story — `light` (0 evaluator rounds, generator self-review, render-smoke dogfood) / `standard` (2 rounds — one decisive fix-and-reverify cycle, impacted-surface journey + canary) / `deep` (up to 5 rounds + full **Recovery Ladder**, full journey + prior-layer replay, highest evaluator effort, cross-family judge preferred). Derived **twice**: provisionally at dispatch from plan fields, bindingly at Phase 5 entry from the actual diff — and at binding a tier may only go **up**. `sensitive_paths` matches, walking-skeleton layers, and human overrides force `deep`; **Referee Assets** floor at `standard`; cap exhaustion auto-escalates `standard → deep` once. This entry subsumes the repo's three prior "light" senses: design-time Light mode selects `verification_tier: light`, and launch's full/light evaluator-offer heuristics are inputs to the dispatch-time derivation — one term, one derivation, not three switches.

**Where it appears:** `aep-gen-eval` `references/verification-economics.md` (canon); `verification-recipe.json`; `status.json` → `verification_tier`; the dispatch brief.

See also: **Verification Recipe**, **Referee Asset**, **Recovery Ladder**

---

## Product / Planning

### Alignment Layer

A `.5` **Layer** (0.5, 1.5, 2.5) where the team pauses agent execution to recalibrate human intent across one or more **Quality Dimensions**. Formerly called "UI polish layers" — the concept was generalized because the gap between "works correctly" and "is what we actually want" exists across many dimensions, not just visual design.

**Where it appears:** `product-context.yaml` → `stories[].layer` (fractional values); `/aep-map` Step 3 plans them; `/aep-reflect` Step 2 identifies the need; `/aep-calibrate` executes them.

See also: **Layer**, **Calibration**, **Quality Dimension**

### Calibration

The act of pausing agent execution to let a human inspect what was built and capture what "right" actually means in a format agents can consume. Agents optimize for correctness against spec, but specs are lossy compressions of human intent. Calibration corrects the loss. Each calibration targets a specific **Quality Dimension** and follows a two-phase pattern: generate brief → capture decisions.

Calibrations split into two classes:

| Class     | Dimensions                                                    | Method                             | Artifact                                    |
| --------- | ------------------------------------------------------------- | ---------------------------------- | ------------------------------------------- |
| **Heavy** | visual-design, ux-flow, copy-tone                             | External tools or deep exploration | Standalone YAML in `calibration/` directory |
| **Light** | api-surface, data-model, scope-direction, performance-quality | Conversation + code review         | Inline updates to `product-context.yaml`    |

**Where it appears:** `/aep-calibrate` skill (executes); `/aep-envision` (declares quality dimensions); `/aep-reflect` (identifies needs); `product-context.yaml` → `calibration.history`.

See also: **Quality Dimension**, **Alignment Layer**, **Calibration Artifact**

### Calibration Artifact

The machine-readable output of a **Calibration** capture. Heavy calibrations produce standalone YAML files in `calibration/` (e.g., `calibration/visual-design.yaml`, `calibration/ux-flow.yaml`, `calibration/copy-tone.yaml`). Light calibrations update existing sections of `product-context.yaml` directly (e.g., `architecture.interfaces`, `architecture.domain_model`, `product.success_criteria`). Agents query these artifacts for specific values (`palette.dark.primary`, `voice.personality`, `components.border_radius`).

**Where it appears:** `calibration/` directory (heavy types); `product-context.yaml` sections (light types); `/aep-dispatch` Step 6 includes them in **Context Packages** for calibrated stories.

See also: **Calibration**, **Context Assembly**

### Changelog

A semantic history of how `product-context.yaml` evolved. Unlike git diffs (which show _what_ changed), the changelog records _why_ things changed. Types include: initial, envision_update, map_update, dispatch, reflect, build, wrap, layer_gate_pass/fail, architecture_review. Appended by every skill that modifies the YAML.

**Where it appears:** `product-context.yaml` → `changelog[]`.

### Concurrency Protocol

The rule that only the **Main Session** writes to `product-context.yaml`. **Workspace Sessions** report status through **Signal Files** only. The main session (via `/aep-wrap`, `/aep-dispatch`, `/aep-reflect`) reads signals and updates the YAML. This prevents git merge conflicts from concurrent writers.

**Where it appears:** `product-context.yaml` header comment; `/aep-build` (workspace agent respects it); `/aep-wrap` (reads signals, writes YAML).

See also: **Signal Files**, **Main Session**, **Workspace Session**

### Cost Tracking

Accumulated execution cost data in `product-context.yaml` → `cost` section. Tracks total USD, cost by layer, by module, and by story. Alerts flag anomalies: cost overruns, retry concentration, and timeout patterns. Reviewed by `/aep-reflect` for optimization opportunities.

**Where it appears:** `product-context.yaml` → `cost`; `/aep-build` reports cost via signals; `/aep-wrap` syncs to YAML; `/aep-reflect` reviews.

### Design Escalation

A condition that causes **Autopilot** to pause and request human input via `/aep-design`. Triggers:

- Complexity L with fewer than 3 acceptance criteria
- UI-heavy activity with complexity M or L
- `attempt_count >= 2` (repeated failures)
- Fewer than 3 acceptance criteria with missing interface details

**Where it appears:** `/aep-autopilot` Step 6; `/aep-dispatch` Step 7 (routes ambiguous stories to `/aep-design`).

See also: **Autopilot**, **Dispatch**

### Feedback Classification

The categories used by `/aep-reflect` to route real-world observations back to the right phase:

| Type                         | Definition                                | Action                                                                                               |
| ---------------------------- | ----------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| **Bug**                      | Specified behavior that doesn't work      | New high-priority fix story in current layer                                                         |
| **Refinement**               | Working behavior that needs improvement   | New story in next layer (or promote earlier)                                                         |
| **Refinement → Calibration** | Works as specified but doesn't feel right | `/aep-calibrate <dimension>` — heavy types create `.5` layer stories, light types update YAML inline |
| **Discovery**                | New requirement or invalidated assumption | Update product/architecture via `/aep-envision` or `/aep-map`                                        |
| **Opportunity Shift**        | Fundamental bet is wrong                  | Back to `/aep-envision` Phase 0                                                                      |
| **Process**                  | Workflow/tooling observation, not product | Document in `lessons-learned/`, propose skill amendments                                             |

**Where it appears:** `/aep-reflect` Step 2.

See also: **Release Line**, **Calibration**, **Quality Dimension**

### Kill Point

The explicit decision point at the end of `/aep-envision` Phase 0 where the **Opportunity Brief** is challenged. If the opportunity does not survive an honest five-minute challenge, it should not consume further resources. Options: proceed, kill, or defer with a revisit condition.

**Where it appears:** `/aep-envision` Phase 0.

See also: **Opportunity Brief**

### OpenSpec

A spec-driven development CLI tool that manages feature specifications as structured artifact bundles. Provides commands: `explore` (research), `propose` (generate specs), `apply` (implement), `archive` (preserve). AEP uses OpenSpec to manage the lifecycle of each dispatched **Story**.

**Where it appears:** `/aep-scaffold` Phase 5 (initializes OpenSpec); `/aep-design` (runs explore/propose); `/aep-wrap` (runs archive).

See also: **OpenSpec Change**

### OpenSpec Change

A specification artifact bundle created by `/aep-dispatch` for each dispatched **Story**. Located at `openspec/changes/<story-id>/` containing:

```
proposal.md          — story description + business value
design.md            — module definition + interface contracts
specs/<module>.md    — acceptance criteria + interface obligations
tasks.md             — implementation tasks
.context/            — pre-assembled Context Package
```

**Where it appears:** `/aep-dispatch` Step 6 (creates); `/aep-design` (refines); `/aep-build` Phase 0 (reads); `/aep-wrap` (archives).

See also: **OpenSpec**, **Context Package**

### Quality Dimension

An aspect of a product where human judgment is needed that agents cannot provide — where "correct" and "right" diverge. Declared during `/aep-envision` Phase 1. Seven standard dimensions:

| Dimension               | The gap agents can't judge                                        |
| ----------------------- | ----------------------------------------------------------------- |
| **visual-design**       | Brand identity, color, typography, layout                         |
| **ux-flow**             | User journey, information architecture, page transitions          |
| **api-surface**         | Endpoint naming, grouping, error contracts                        |
| **data-model**          | Entity naming, field semantics, domain language                   |
| **scope-direction**     | Whether what was built matches what the PM actually wanted        |
| **copy-tone**           | Brand voice, error messages, empty states, terminology            |
| **performance-quality** | Latency thresholds, retry behavior, caching, degradation strategy |

**Where it appears:** `product-context.yaml` → `product.quality_dimensions`; `/aep-envision` Phase 1 declares them; `/aep-reflect` checks them; `/aep-calibrate` addresses them.

See also: **Calibration**, **Alignment Layer**

### product-context.yaml

The single source of truth for the entire product. A YAML file committed to git that evolves incrementally across skills:

| Section        | Populated by                                        |
| -------------- | --------------------------------------------------- |
| `opportunity`  | `/aep-envision` Phase 0                             |
| `product`      | `/aep-envision` Phase 1 (incl. quality_dimensions)  |
| `calibration`  | `/aep-envision` (plan) + `/aep-calibrate` (history) |
| `architecture` | `/aep-map` Step 1 + `/aep-calibrate` (light types)  |
| `stories`      | `/aep-map` Steps 2–3                                |
| `topology`     | `/aep-map` Step 4                                   |
| `layer_gates`  | `/aep-map` Step 3                                   |
| `cost`         | `/aep-build` → `/aep-wrap`                          |
| `changelog`    | All skills that modify the file                     |

Version format: major (opportunity shift), minor (architecture/map change), patch (dispatch/build/wrap). Only the **Main Session** writes to this file (**Concurrency Protocol**).

**Where it appears:** Root of the project directory; referenced by every AEP skill.

See also: **Concurrency Protocol**, **Changelog**

### Upstream Candidate

A lesson or observation from a downstream project build that may warrant changes to AEP skills, documentation, or patterns. Marked during `/aep-workflow-feedback` capture. Only upstream candidates are reviewed during the AEP-side pull process. Items classified as `process` or `tech-stack` are almost always upstream candidates; `discovery` items are upstream only if they reveal a pattern applicable beyond one project.

**Where it appears:** `.dev-workflow/feedback.md` (downstream); `/aep-workflow-feedback` review mode (AEP).

See also: **Workflow Feedback**

### Workflow Feedback

The standardized process for capturing and routing observations about AEP workflow effectiveness. Downstream projects write feedback during or after builds using `/aep-workflow-feedback` capture; the AEP repo reviews and pulls improvements using `/aep-workflow-feedback` review. Distinct from product feedback (handled by `/aep-reflect`): workflow feedback concerns the development process, not the product being built.

**Where it appears:** `/aep-workflow-feedback` skill; `.dev-workflow/feedback.md` (downstream output); `docs/lessons/` and `docs/tech-stack/` (AEP destinations).

See also: **Upstream Candidate**

---

## Tools

### Better-T-Stack

A full-stack TypeScript monorepo scaffold engine used by `/aep-scaffold`. Default stack: Hono + TanStack Router + Drizzle + SQLite + Better Auth + tRPC + Turborepo + Biome + Bun. Supports customization of frontend, backend, database, ORM, auth, API layer, runtime, package manager, and addons. Has built-in template presets (t3, pern, mern, uniwind).

**Where it appears:** `/aep-scaffold` Phase 3.

### cmux

A Claude Code tab multiplexer that creates visual tabs for parallel **Workspace Sessions** under the pinned **legacy** (tmux) launch mode. Each tmux-hosted workspace gets its own cmux tab for terminal display. Optional — native launch modes have their own surfaces (`TaskOutput`, `claude attach`, Codex threads).

**Where it appears:** `/aep-launch` legacy mode (creates cmux tab for new workspace).

See also: **tmux**, **Workspace Session**

### Feature Branch

The git branch a workspace agent works on, named `feat/<name>` and created by `/aep-launch` together with the worktree (`git worktree add -b feat/<name>`). One feature branch per **Story**. PRs target the **Integration Branch** (`$BASE`) and are squash-merged with `--delete-branch`, after which `/aep-wrap` removes the corresponding worktree and the local branch.

**Where it appears:** `/aep-launch` (creates branch + worktree); `/aep-build` (commits to it); `/aep-wrap` (removes it).

See also: **Integration Branch**, **Git Worktree**, **One-Commit-per-Task Pattern**, **Workspace Session**

### Integration Branch

The branch AEP integrates feature work into — feature worktrees are created from it, rebased onto it, PR'd into it, merged into it, and all control-plane commits (`/aep-dispatch`, `/aep-design`, `/aep-wrap` archive, story status) land on it. Referred to as `$BASE` across the skills. **Auto-detected:** in _single-branch mode_ (no `develop`) it is `main` (also the production branch); in _two-branch mode_ (`develop` exists) it is `develop` (staging) while `main` is the promote-only production branch that AEP never touches. Override the detected name with `git config aep.integration-branch <name>`. Distinct from the production branch: promotion (e.g. `develop` → `main`) is the user's CI/CD or PR step, like deployment, which is outside AEP's scope.

**Where it appears:** `/aep-onboard` Phase 5 (detect + persist); `/aep-git-ref` → "Integration Branch" (resolver + config key); every git-touching skill resolves `$BASE` from it.

See also: **Feature Branch**, **Git Worktree**, **Control Plane**

### Git Worktree

A `git worktree` is a separate working tree backed by the same `.git/objects` store as the main checkout. AEP creates one per parallel agent at `.feature-workspaces/<name>/` — sharing history (no duplication) but with its own independent working tree and checked-out branch. Created by `/aep-launch`, removed by `/aep-wrap`. Replaces the previous jj-workspace abstraction.

**Where it appears:** `/aep-launch` (`git worktree add -b feat/<name> .feature-workspaces/<name> "$BASE"`); `/aep-wrap` (`git worktree remove`); `/aep-git-ref` (full lifecycle reference).

See also: **Feature Branch**, **Workspace Session**, **/aep-git-ref**

### OpenSpec CLI

The command-line tool for spec-driven development. Commands: `openspec init` (initialize), `openspec explore` (research phase), `openspec propose` (generate specs), `openspec apply` (implementation), `openspec archive` (preserve completed work). Installed as a project dependency and aliased via `/aep-scaffold`.

**Where it appears:** `/aep-scaffold` Phase 5; `/aep-design` (explore/propose); `/aep-wrap` (archive).

See also: **OpenSpec**, **OpenSpec Change**

### tmux

A terminal multiplexer that hosts **Workspace Sessions** under the **legacy** launch mode (explicit pin via `git config aep.executor-backend tmux`, or generic-host fallback). In that mode the **Orchestrator** communicates with workspace agents via `tmux send-keys` — one of the per-mode transports behind `executor.nudge()`, the enforcement mechanism for **Orchestrator Boundaries**. Native launch modes (Claude Code `native-bg-subagent` / background sessions, Codex subagents / exec workers) need no tmux.

**Where it appears:** `/aep-launch` legacy mode (creates tmux session); `/aep-autopilot` (nudges via tmux when legacy); `/aep-build` Phase 5 (legacy evaluator in tmux split).

See also: **cmux**, **Orchestrator Boundaries**, **Workspace Session**

---

## Skill Authoring (v3)

The vocabulary of the Lean Skills standard — [docs/decisions/skill-authoring-standard.md](../../decisions/skill-authoring-standard.md) (adopted from [mattpocock/skills](https://github.com/mattpocock/skills) `writing-great-skills`). Every skill that names one of these terms says it identically.

### Context Load

The always-loaded cost a skill's frontmatter `description` imposes on every session — it sits in the context window every turn, in every downstream repo. The budget R7 exists to protect: descriptions ≤ 50 words, one trigger per branch.

See also: **Leading Word**, **Progressive Disclosure**

### Leading Word

A compact concept already in the model's pretraining (e.g. _walking skeleton_, _gen/eval_, _layer gate_) that anchors a whole region of behavior in few tokens. In a skill body it stabilizes execution; in a description it stabilizes invocation. AEP's canonical leading words are this glossary's headings.

See also: **Context Load**

### Lean Skill

A SKILL.md that is steps every run executes — each ending in a checkable, world-derived postcondition — plus only the reference every branch needs, with everything else disclosed to `references/*.md`. The shape rules R1–R9 in the skill-authoring standard define it; the CI line check (warn > 400, fail > 500) enforces its outer bound.

**Where it appears:** every SKILL.md since v3.0.0; enforced by `.github/workflows/skills-check.yml`.

See also: **Progressive Disclosure**, **Single Source of Truth (skills)**

### Negation Steering

_Failure mode._ Steering an agent by prohibition ("do NOT X") — which names the banned behavior into context and makes it more available, not less. The cure is stating the target behavior positively; a prohibition survives only as a hard guardrail that cannot be phrased positively, stated once, paired with its positive action.

See also: **No-Op Line**

### No-Op Line

_Failure mode._ An instruction the model already follows by default ("be thorough", "don't rush") — it spends context load to change nothing. The test: does the line change behavior versus the default? Deleted on sight during skill authoring.

See also: **Negation Steering**, **Context Load**

### Progressive Disclosure

Moving branch-specific reference out of SKILL.md into a `references/*.md` file behind a pointer whose wording states _when_ to load it. Protects the step spine's legibility; licensed by branching — inline what every run needs, disclose what only some runs reach.

See also: **Lean Skill**, **Single Source of Truth (skills)**

### Single Source of Truth (skills)

The R2 rule: each meaning has exactly one canonical home (e.g. `$BASE` resolution lives in `/aep-git-ref`; tick nudge prompts in `autopilot/references/tick-protocol.md`); every other site is a one-line pointer. Duplication is the propagation surface behind half-applied taxonomy changes — AEP's #1 historical bug class.

**Where it appears:** the canonical-home table in [skill-authoring-standard.md](../../decisions/skill-authoring-standard.md) R2.

See also: **Lean Skill**, **Progressive Disclosure**

---

## v2 Roadmap (Proposed)

> The following terms are defined in the [v2 Improvement Roadmap](aep-v2-improvement-guideline.md) and are **not yet implemented**. When shipped, these terms will move to their proper sections above.

### Capability Map

A per-capability set of files (`frame.yaml` + `map.yaml`) that tells one complete user narrative. Each map covers a single user journey or value stream with its own backbone, layers, and story stubs. Used when a product has 2+ distinct user journeys. `product-context.yaml` remains the single operational file — capability maps are additive narrative structure, not a replacement.

```
product/
  index.yaml                    # Program frame (opportunity, personas, capabilities)
  maps/<capability>/
    frame.yaml                  # Scope + boundary + outcome contract
    map.yaml                    # Backbone + layers + story stubs
```

### Object Model (OOUX)

The cross-capability, user-facing **object ontology** — the things the user perceives and acts on (e.g. ORDER, REPORT, AVATAR), distinct from backend data entities (**System Map** `domain_model`). Produced by `/aep-model` via OOUX noun foraging. The noun-first counterpart to the verb-first **User Story Map**.

**Where it appears:** `product/object-model.yaml` (stable, under `product/`); `/aep-model` creates it; thin reference in `product-context.yaml` → `calibration.history`.

See also: **Object Map**, **ORCA**, **User Story Map**, **System Map**

### Object Map (OOUX)

A capability-scoped projection of the **Object Model** into implementable structure: which objects appear, their attributes (core/secondary/metadata), how they nest (**Nested Object Matrix**), the **Calls-to-Action** on each, and structural screens. It is the noun-first bridge from the story map to the UI — what stops build agents from inventing one-step-one-screen task-wizard UIs. Structural only: visual/voice/journey stay in **Calibration Artifacts**. Lifecycle: `/aep-map` drafts (`status: draft`), `/aep-model` approves (`status: approved`), `/aep-dispatch` injects only the slice a story touches.

**Where it appears:** `product/maps/<capability>/object-map.yaml`; gated by `/aep-dispatch` and `/aep-launch` for UI-facing stories.

See also: **Object Model**, **ORCA**, **Capability Map**, **Calibration**

### ORCA (OOUX process)

Sophia Prater's four-round OOUX process — **O**bjects → **R**elationships → **C**alls-to-action → **A**ttributes — answered before designing any screen. `/aep-model` runs an artifact-grounded version over AEP's existing inputs (`product.activities`, `stories[].description`, `architecture.domain_model`). See `skills/product-context/model/references/orca-process.md` and `docs/archive/v4/research/ooux-object-modeling.md`.

See also: **Object Map**, **Call-to-Action**, **Nested Object Matrix**

### Call-to-Action (CTA)

An action a user can take _on an object_, tagged by role/persona (object × role matrix). In AEP, the **verbs** mined from stories/activities become CTAs hung on the objects they act on — the verb-first→noun-first join. Each CTA records placement (collection/detail/inline/global), priority, and the `from_story` it came from.

**Where it appears:** `product/maps/<capability>/object-map.yaml` → `ctas`.

See also: **Object Map**, **ORCA**

### Nested Object Matrix (NOM)

An objects-by-objects matrix describing relationships in the intersections (cardinality + whether one object nests inside another's view) — a scalable entity-relationship diagram from OOUX Round R. Relationships pave the navigation paths and drive detail-view composition.

**Where it appears:** `product/object-model.yaml` (cross-capability) and `product/maps/<capability>/object-map.yaml` (capability-local) → `relationships`.

See also: **Object Map**, **ORCA**

### Object-First vs Task-Oriented

The interaction-grammar choice: **object-first** (noun→verb — pick an object, then act; the AEP default) vs **task-oriented** (verb→noun — a guided wizard). Object Maps default every flow to object-first and record per-flow `task_oriented` deviations with a reason (e.g. onboarding, checkout). See the decision framework in `docs/archive/v4/research/ooux-object-modeling.md` §6.

See also: **Object Map**, **ORCA**

### Readiness Score

A per-story spec completeness score (0.0–1.0) computed during `/aep-dispatch` (Step 3). Components: acceptance criteria count, interface obligations defined, files affected identified, verification defined, no unresolved open questions. Routes stories: < 0.5 → `/aep-design`, >= 0.7 → `/aep-launch`, between → user decision.

### Outcome Contract

A testable hypothesis attached to each layer in `product-context.yaml`. Format: "If users can do X, then Y business outcome follows" with a success metric, target, and decision rule (keep_if / otherwise). Evaluated by `/aep-reflect` after layer completion — not automated test results, but product-level learning.

### VCS Abstraction (resolved — 2026-04)

The original v2 proposal was a dual-backend abstraction (jj-backend.md + git-backend.md). It was superseded in 2026-04 by a single-shot migration to pure git + worktree — see [docs/archive/v4/decisions/migrate-from-jj-to-git.md](decisions/migrate-from-jj-to-git.md). The "VCS abstraction" entry in the v2 roadmap is closed.
