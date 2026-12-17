# Record inputs

Native records use `schema_version`, `kind`, `id`, `title`, `status`, `description`, explicit references, and optional `data` for kind-specific content. Inspect a current record with `aep <kind> show <id> --json`; its revision is required by `update --expect`.

For an update, start from the returned `data.record` rather than the response envelope or a partial patch. Preserve its ID, kind, status, creation time and unrelated fields, edit the intended content, and pass `data.revision` to `--expect`. Lifecycle status changes use their dedicated commands.

Several records can be created together: put `---`-separated YAML documents (or a JSON array) in one file. The whole batch is validated as one set, so records may refer to each other, and it is written in one transaction or not at all; `--dry-run` previews it the same way. `aep <kind> new` accepts records of that kind; `aep new --file` accepts any mix, each document naming its `kind`. When `id` is omitted, AEP allocates the next free number for the kind's prefix and prints it; give an explicit `id` to records that others in the same batch refer to.

Create the change before its story so the story can reference an existing ID. A minimal change input is:

```yaml
kind: change
id: C-42
title: Describe the intended behavior
description: Outcome, scope, constraints, and verification reasoning.
data:
  specs:
    - capability: example
      path: project-ledger/changes/C-42/specs/example/spec.md
      baseline: null
```

Create the declared delta file, validate, and accept the change under the task's authority. Then create its story:

```yaml
kind: story
id: S-42
title: Implement the accepted behavior
description: Implementation scope and explicit non-goals.
change: C-42
paths: [apps/example]
required_checks: [tests]
```

Configure the named checks in `.aep/config.toml` with explicit command argument arrays. Acceptance prose belongs in the change and scenarios; the story supplies work organization and references. IDs remain stable across layers, waves, releases, and attempts.

When a design or decision breaks into several stories, create the layer before the changes and stories, then set each story's `layer` (and `wave` when a batch needs its own coordination). Point the roadmap record's `refs` at the layer instead of repeating story order in `data`. A minimal layer input is:

```yaml
kind: layer
id: L-42
title: Name the concept
description: Observable outcome once every member story is integrated.
refs: [S-42, S-43, ADR-42]
data:
  design_artifact: docs/design/2026-09-11-concept.md
```

A wave lists its member stories in `refs`, names the preceding wave in `depends_on`, and describes the batch's intent. Members inherit container `depends_on` and `required_gates` in readiness; `aep context <layer>` expands to members (through `refs` or each member's `layer`/`wave` field), changes and the source decision, and `aep check` reports a container without members as a warning. A layer completes when its members are integrated, its gates are current and its outcome has observed evidence.

A story may add `changes: [other-contract]` alongside its primary `change`. All linked contracts must be accepted. Release records can select story IDs through `refs`; their `required_gates` govern promotion. Story/layer/wave prerequisite gates govern dispatch.

Attribute delivery limits and non-goals to the user's request or applicable project policy. Separate an implementation worker's assignment from the overall requested endpoint.

When a pending or ready story was already built outside AEP, for example by a hand-made commit on the integration branch, record that instead of cancelling it: inspect the code, then run `aep story reconcile <id> --commit <sha> --by <who> --outside-aep` (see `aep --skill migrate`). The story leaves the ready list as integrated, with the inspection as its receipt.

When a plan changes before its work is delivered, cancel what will not be built: `aep story cancel <id> --by <who> --note "<reason>"`, adding `--replaced-by <id>` when another record takes its place (stored in `data.replaced_by`, followed by `aep context`). Cancel stories first, then their change and layer: a change or layer is cancelled once its stories are. Cancel refuses while live work still depends on the record; update that work's `depends_on` first. A story with an active attempt is cancelled after `aep attempt recover <attempt> --cancel`. A cancelled story leaves Current work and no longer holds back publication, closure, release promotion or gate evaluation for its siblings; `aep story reopen <id>` returns it to pending while its change and containers are current. A cancelled change or layer is final, and so is a story inside one; create a new record when the work returns. A cancelled change is no longer checked against the published specifications, so a replaced contract stops failing `aep check` after its successor publishes.

Each write records an event naming the affected records and their transitions; add `--note "<reason>"` to the command so the event states why, and `aep timeline <id>` shows that history. Keep concept-level status and decision lists in the layer and decision records; members link back through `refs` instead of copying status prose. Accepted or active records retain their historical content. For a later clarification, create a decision with `refs` pointing to the affected story, change or earlier decision, explain the source of the correction, and accept it under the user's authority. Inspect `aep context <story> --json`: it includes accepted decisions that refer back to linked context, together with the original records. For a replacement decision, use `aep decision supersede <old-id> --by <new-id>` after accepting the new record; context retains the superseded history and successor. Reconcile their meaning against the current request; a newer record alone grants no additional authority. These decisions also participate in verification freshness. A changed acceptance contract or implementation scope needs a new change/story and current verification, rather than a contextual decision used to bypass scope checks.
