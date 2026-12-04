# Project rules

Read this index, then the files relevant to the task. Keep project-specific code, testing, packaging, DevOps, and release rules here. `AGENTS.md` carries the short working agreement and guidance entrypoint.

This repository authors AEP. `crates/` owns the Rust CLI; `skills/native/` supplies embedded instructions; the other skill directories supply the optional legacy v4.1 plugin. The `dashboard/` Bun workspace (`dashboard/apps/`, `dashboard/packages/`) is outside the current native CLI deliverable; dashboard work is deferred. It lives in its own folder because the repository root `package.json` must stay installable by npm from a Git tag: npm runs a full dependency install of a Git dependency whose manifest declares `workspaces` or a build script, and it cannot resolve Bun's `workspace:` and `catalog:` specifiers. Source changes use design documents and implementation branches; do not create a synthetic downstream story loop for repository maintenance.

- [rust.md](rust.md): native ownership, evidence, platform boundaries, and checks.
- [skills.md](skills.md): skill authoring, generated resources, vocabulary, and observation evidence.
- [release.md](release.md): native/legacy versions, changelog, packaging, and release operations.

AEP design decisions stay in `docs/decisions/`. [docs/README.md](../docs/README.md) routes the other documentation. Downstream project ADRs go in `project-roadmap/decisions/`.

Add a rule with its reason and check, then index it here. Project-owned skills can live in `project-rules/skills/<name>/SKILL.md` or in paths registered by `.aep/config.toml`.
