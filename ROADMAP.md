# AEP roadmap

What we plan to build next, described by what you get. This is a plan, not a promise: order, scope and version numbers can change as we learn. Feedback is welcome. If something here matters to you, or something you need is missing, [open an issue](https://github.com/memorysaver/agentic-engineering-patterns/issues).

Current release: **5.0.5**. Shipped changes are listed in the [changelog](CHANGELOG.md).

## Already shipped

Several items from earlier versions of this roadmap shipped in 5.0.x patch releases:

- **Retire planned work with the reason recorded**, and **mark one change as replaced by another**: `aep story|change|layer cancel --by <who> [--replaced-by <id>]` (5.0.3).
- **Roadmap progress:** `aep status` and `aep context` show whether a roadmap record's linked work is not started, in progress or delivered (5.0.3). Storing a delivered or closed state on the record itself is still planned below.
- **Help that fits the record:** each record kind's help lists only the operations it supports (5.0.3).
- **Clearer kind errors**, for example `RM-1 is a roadmap, not a story` (5.0.3).
- **A clear answer at the parallel limit:** the capacity reason names the attempts holding the slots, and attempts whose story is integrated, released or cancelled no longer count (5.0.3).
- **One read-only briefing:** `aep brief` shows where the project stands, drafts awaiting acceptance, the next step and recent decisions with their notes (5.0.3).
- **Work done in a different order or outside AEP:** `aep attempt refresh-base` after a rebase, and `aep story reconcile --outside-aep` (5.0.5).

## v5.1: Records you can carry and trust

AEP's records are committed to your repository. 5.1 makes them stay correct once they leave the machine that wrote them: another clone, another computer, CI, or a reviewer who was not there.

1. **No local paths in records** ([#115](https://github.com/memorysaver/agentic-engineering-patterns/issues/115)): attempts no longer store the worktree's or the store's absolute path. AEP finds an attempt's worktree by its branch, still reads attempts written by 5.0.x, and offers an explicit, previewable command to clear old paths. `aep check` warns about local paths left in records.
2. **Worktrees only when work needs them** ([#116](https://github.com/memorysaver/agentic-engineering-patterns/issues/116)): dispatching or reconciling a story records its base and branch; the worktree is created when someone starts working or verification runs.
3. **Native CI provenance** ([#111](https://github.com/memorysaver/agentic-engineering-patterns/issues/111)): a required check can carry verifiable evidence that it ran on CI for exactly the candidate commit, instead of only a label.

Track progress on the [5.1 milestone](https://github.com/memorysaver/agentic-engineering-patterns/milestone/1).

## v5.2: Finish what you started

Close work cleanly, so the project shows only what is still open.

- **Mark a roadmap record delivered or closed**, and **close a layer** once all its stories are integrated or retired ([#51](https://github.com/memorysaver/agentic-engineering-patterns/issues/51)).
- **Two changes that add the same capability** no longer block each other after one is published ([#109](https://github.com/memorysaver/agentic-engineering-patterns/issues/109)).

## v5.3: Clearer feedback

When AEP refuses something or stops, it tells you why and what to do.

- **Refusals that say what was expected**, for example that `refs` take record IDs, not file paths, or which field a partial update is missing ([#53](https://github.com/memorysaver/agentic-engineering-patterns/issues/53), [#55](https://github.com/memorysaver/agentic-engineering-patterns/issues/55), [#75](https://github.com/memorysaver/agentic-engineering-patterns/issues/75)).
- **Questions that wait for you:** a decision can be recorded as proposed and waiting on its owner, and the briefing lists it until you answer ([#77](https://github.com/memorysaver/agentic-engineering-patterns/issues/77)).

## v5.4: Safer records

- **No duplicate IDs:** parallel worktrees can no longer create the same record ID, and a duplicate can be renumbered ([#82](https://github.com/memorysaver/agentic-engineering-patterns/issues/82)).
- **Evidence that stays valid:** verification evidence is invalidated only by decisions about the same work, not by unrelated ones.

## Later

Ideas we intend to take up, not yet scheduled:

- **A release audit step**, for the changes since the last release and for the whole project, with recorded receipts.
- **Project rule templates** written by `aep init`.
- **A `DESIGN.md` scaffold** that keeps a project's visual design consistent.

Open documentation and smaller enhancement requests are tracked as [issues](https://github.com/memorysaver/agentic-engineering-patterns/issues).
