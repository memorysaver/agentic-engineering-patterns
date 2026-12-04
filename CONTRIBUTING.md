# Contributing to AEP

Issues and pull requests are welcome. For a bug, include the `aep --version` output, your platform and the command that failed. For a larger change, open an issue first so the design can be agreed before the code.

## Develop AEP

The Rust workspace has three crates: `aep-core` (records, validation, readiness), `aep-store` (transactions, Git, worktrees) and `aep-cli` (commands, embedded guidance from `skills/native/`).

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
bun run skills:check-steering   # guidance stays within its steering ceilings
bun run skills:check            # generated resources are in sync
```

Install-path changes: `python3 scripts/check-version.py` (Cargo.toml, package.json and the changelog agree) and `bash scripts/test-npm-launcher.sh` (packs, installs and runs the npm launcher). The deferred dashboard is a separate Bun workspace in `dashboard/`; run its commands from that folder.

Releases are tagged `v5.*` on `main`; CI builds both platforms and publishes the archives with checksums; the npm launcher and the install script pick them up. Before tagging, give the version's changelog entry its release date. Read [project-rules/README.md](project-rules/README.md) before changing source. AEP's own design decisions live in `docs/decisions/`; a downstream project's ADRs live in its `project-roadmap/decisions/`.

To list a project in [Built with AEP](README.md#built-with-aep), open a pull request that adds a row to that table.
