# AEP documentation

## Start here

- [How AEP works](how-it-works.md)
- [Native CLI and configuration](workflow/aep-v5-cli.md)
- [Migration to native records](workflow/aep-v5-migration.md)
- [Architecture and accepted design](decisions/aep-v5-rust-cli-architecture.md)
- [Human-readable CLI](decisions/aep-v5-human-cli.md)
- [Skill classification: context and self verification](decisions/aep-v5-context-and-self-verification.md)
- [Purpose-driven research and product context](decisions/aep-v5-purpose-driven-research.md)
- [Layer and wave encapsulation](decisions/aep-v5-layer-wave-encapsulation.md)
- [Context reverse edges and container completeness](decisions/aep-v5-context-reverse-edges.md)
- [Delivery continuity and closure](decisions/aep-v5-delivery-continuity.md)
- [Publication after integration context changes](decisions/aep-v5-publication-reverification.md)
- [Preview adoption and v4/v5 coexistence](decisions/aep-v5-preview-adoption.md)
- [Migration cleanliness and projects new to AEP](decisions/aep-v5-migration-cleanliness.md)
- [Install with npm from a GitHub tag (5.0.2)](decisions/aep-v5-npm-install.md)
- [Changelog](../CHANGELOG.md)

## Where new documents go

Rules for organizing documentation in this directory.

## Categories

| Category       | Directory     | What goes here                                                                                        | Naming convention                                               |
| -------------- | ------------- | ----------------------------------------------------------------------------------------------------- | --------------------------------------------------------------- |
| **Decisions**  | `decisions/`  | ADRs, post-mortems, improvement proposals that change AEP itself                                      | Descriptive slug (`aep-v5-human-cli.md`)                        |
| **Workflow**   | `workflow/`   | How AEP patterns work — process docs, not decisions about them                                        | Descriptive slug (`aep-v5-cli.md`)                              |
| **Tech-stack** | `tech-stack/` | Technology-specific gotchas, deployment patterns, library quirks                                      | `<technology>-<topic>.md` (`rust-keyring-platform-features.md`) |
| **Lessons**    | `lessons/`    | Date-prefixed observations from AEP's own or public runs; private downstream runs stay out            | `YYYY-MM-DD-<context>.md`                                       |
| **Plans**      | `plans/`      | Implementation plans                                                                                  | `YYYY-MM-DD-<topic>.md`                                         |
| **Research**   | `research/`   | Exploratory studies, source reviews, and gap analyses before a decision or implementation plan exists | Descriptive slug (`<topic>.md`)                                  |
| **Audits**     | `audits/`     | Point-in-time compatibility and implementation evidence for a specific downstream or release          | `YYYY-MM-DD-<scope>.md`                                         |
| **Archive**    | `archive/`    | Documents from retired release lines, kept for history (`archive/v4/`)                               | Same layout as `docs/`                                          |
| **Articles**   | `article/`    | Self-contained write-ups distilled from decisions/research, written to be shareable outside the repo  | Descriptive slug (`three-mechanisms-….md`)                      |

## Key Distinctions

- **Lessons** = raw observations from running builds. They capture what happened, not what to change. Observations from private downstream projects stay in those projects; only the generic finding, without project details, is written here as a decision or audit.
- **Decisions** = reasoned changes to AEP itself. They explain why a pattern changed and what was decided.
- **Tech-stack** = reusable technical knowledge that applies across projects. Not tied to a specific build run.
- **Workflow** = how AEP patterns work day-to-day. Reference material for understanding the system.
- **Research** = evidence gathering and synthesis. It can recommend follow-up work, but it is not itself an accepted design decision.

## Archive

Documents from the skill-bundle releases (v1 to v4.1) live in [`archive/v4/`](archive/v4/README.md), in the same folder layout as here. They are kept for history and are not updated. New documents never go there; when a whole release line is retired, its documents move there in one change.

## Routing Guide

When adding new documentation, ask:

1. **"Did this come from a specific build run?"** → `lessons/` (date-prefix it) if the project is public; otherwise keep it in that project and write only the generic finding here
2. **"Is this a technology gotcha that applies to any project?"** → `tech-stack/`
3. **"Does this change how AEP works?"** → `decisions/`
4. **"Does this explain an existing AEP pattern?"** → `workflow/`
5. **"Is this a forward-looking design for a feature?"** → `plans/`
6. **"Is this still exploratory evidence or gap analysis?"** → `research/`
7. **"Is this a point-in-time compatibility or implementation check?"** → `audits/`
8. **"Is this a self-contained story for readers outside this repo?"** → `article/`
