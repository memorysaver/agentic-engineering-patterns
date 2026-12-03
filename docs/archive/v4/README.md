# AEP v4 and earlier: archived documents

These are the documents from AEP's skill-bundle releases, v1.0.0 to v4.1.0, when AEP was installed as Agent Skills with `npx skills` and driven by slash commands such as `/aep-envision` and `/aep-launch`. Since 5.0, AEP is the native `aep` CLI. See the [README](../../../README.md).

They are kept here for history and for projects that still run v4. They are not updated, and their instructions do not apply to v5. The folder layout matches `docs/`, so `decisions/` here holds v4-era decisions, `workflow/` holds v4-era workflow guides, and so on.

## Where to start

- [v4.1 guide](workflow/aep-v4.1-guide.md): the v4 README, with installation from the `v4.1.0` tag or the `v4` branch.
- [Orientation](orientation.md), [Glossary](glossary.md) and [Skills quick reference](skills-quick-reference.md): the v4 skill set and its vocabulary.
- [Migrating a v4 project to v5](../../workflow/aep-v5-migration.md) and the [v4 sunset decision](../../decisions/aep-v4-sunset.md) are current documents, outside this archive.

## What stayed outside the archive

A few documents from before 5.0 still apply and stay where they were:

- `docs/decisions/skill-authoring-standard.md`, `claude-5-context-engineering.md` and `fable-5-1-behavioral-rebaseline.md`: the authoring rules and steering ceilings that `project-rules/skills.md` and CI still enforce for every skill, including the native ones.
- `docs/decisions/project-ledger-roadmap-and-memory.md` and `project-rules-and-story-workflow-refactor.md`: the research that the 5.0 architecture is built on.
- `docs/decisions/aep-v4-sunset.md`: the decision that governs how v4 is retired.

The [Astra 6 design guidance](decisions/astra6-v4.1-design-guidance.md) is archived here on purpose: it reviews v4.1, although the 5.0 architecture decisions cite it as an input.
- `docs/article/` and `docs/tech-stack/`: not tied to a release line.

The v4 skill sources (`skills/` outside `skills/native/`, and `.claude-plugin/marketplace.json`) also stay where they are, because the repository's skill checks, and installs without a version ref, read them from there.
