---
name: migrate
description: Convert useful legacy context into native stores, preserve source provenance, and explicitly switch the project's workflow owner.
---

# Migrate an existing project

Record the Git base and inspect current work, instructions, rules, consumers and active attempts. Select useful stories and dependencies, preserving ongoing constraints, accepted decisions and relevant lessons. Keep installed legacy skills and original data as source snapshots; native stores become the live owner after cutover.

Use `aep migrate plan --story <id> --output <plan>` to preview conversion. Repeat `--story` for more subjects or inspect the default scope. Review writes, source identity, store overlap, target collisions, unresolved references, custom fields and consumer changes. Classify semantic content yourself; CLI conversion handles known structures.

Commit exact source files before cutover so imported context remains retrievable by commit/path/digest. Apply with `aep migrate apply --plan <plan>` and run `aep migrate verify`. Resolve source drift with a fresh plan and preserve edited native targets. Inspect copied rules/lessons and their relative links alongside retained originals.

Switch affected readers/writers together and finish or explicitly restart old-contract attempts. Use `aep --skill project` to reconcile instruction discovery, project constraints and the selected workflow. Legacy workflow commands remain historical context; subsequent work updates native stores. Reading native guidance alone leaves migration unapplied.

Once `aep migrate verify` passes and the migration is committed, remove the installed legacy skills the agent hosts still load (`.claude/skills/aep-*`, `.agents/skills/aep-*`, their `skills-lock.json` entries) and replace the AGENTS.md version route with the plain `aep --skill` entrypoint; Git retains the removed files. Legacy sources listed in the migration receipt stay unchanged until a later cleanup records their removal.

Commit the coherent migration after context and checks work. Git revert or selective restore supplies recovery; returning to a legacy workflow after native work requires an explicit handoff of new facts. Use `aep recover` for interrupted CLI file transactions.

An imported completion remains unverified. Inspect code/Git evidence, then use `aep story reconcile <id> --commit <sha> --by <actor>` to record an attributed integration claim; `aep verify run` creates the worktree at that commit when current validation runs. Configure and execute current checks and any required review before evaluating covering gates.

A native story can also be completed outside AEP, for example by a hand-made commit on the integration branch. Read the code first, then record it with `aep story reconcile <id> --commit <sha> --by <actor> --outside-aep`. The commit must be in the integration history and change the story's paths, the story must be pending or ready with no active attempt, and its changes must be accepted. The receipt records an attributed inspection; validate it like an imported completion.
