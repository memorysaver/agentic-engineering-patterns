---
name: implement
description: Select ready work and implement an accepted story in its worktree, preserving task context, verification, and recovery information.
---

# Implement

Read the story and linked change with `aep context <story>`. Check readiness with `aep dispatch plan --story <story>`. Select work using requested priority, value, dependency unlocks, and uncertainty; CLI readiness establishes mechanical prerequisites. Resolve missing intent through `aep --skill design` when needed.

Read [Task handoff](references/handoff.md) (`aep --skill implement --ref handoff`) when assembling context, starting work or resuming it; read [Git and worktree operations](references/git.md) (`aep --skill implement --ref git`) for base selection, conflicts or recovery. Commit accepted design and dependencies so the chosen base is reproducible.

Claim the story with `aep dispatch start --story <id> --base <commit> --owner <actor>`; it records the attempt's base and branch. When work starts, `aep worktree create --attempt <id>` checks the branch out (under `.aep/worktrees/`, or `--path`) and returns the launch request with the worktree and shared store path; recording the attempt as running also creates it. Work there yourself or use the host's agent mechanism when delegation is authorized. A prepared claim reports preparation only.

Keep code in the assigned worktree and use `aep --root <shared-store>` for coordinated attempt/verification records. Record `aep attempt record <id> --status running` once work actually starts; record `--status review` when the candidate is ready for validation. On resume, inspect `aep attempt status <id>` and `aep worktree inspect --attempt <id>` before reconciling an existing claim with the host.

Exercise changed behavior during implementation using the project's verification procedure. Read `aep --skill validate` to establish completion evidence. Carry the actual commit, performed checks, findings, remaining gaps and requested delivery endpoint into `aep --skill deliver`. Continue authorized delivery and closure after validation. A worker returning a verified candidate hands responsibility back to the coordinating agent, which continues toward the user’s outcome.
