<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/cover-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/brand/cover-light.png">
    <img src="assets/brand/cover-dark.png" alt="aep, Agentic Engineering Patterns: context, work, evidence" width="1280">
  </picture>
</p>

# Agentic Engineering Patterns

AEP is a command-line tool, `aep`, for people who build software with coding agents. It keeps a project's plans, work and verification results in the repository, next to the code, so any agent can pick up the work, see what is ready, and prove what it delivered. The agent decides what to do; `aep` serves the procedures, keeps the records, gives each piece of work its own Git worktree, runs your project's checks and records what actually happened.

Current release: **5.0.1**. [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md)

## Install

**Linux (x86_64) and macOS (Apple Silicon):**

```bash
curl -fsSL https://raw.githubusercontent.com/memorysaver/agentic-engineering-patterns/main/scripts/install.sh | bash
```

The script downloads the newest v5 release for your platform, checks its SHA-256 and links `aep` into `~/.local/bin` (add that folder to your `PATH` if it is not there). The only runtime requirement is `git`. To pin a version, set `AEP_VERSION=v5.0.1`; `AEP_HOME` and `AEP_BIN_DIR` change where it installs.

On Windows, use WSL and the Linux command above (not yet tested there).

**Other platforms, such as macOS on Intel or Linux on ARM:** build from source. Install [rustup](https://rustup.rs); it picks up the Rust version this repository pins.

```bash
git clone https://github.com/memorysaver/agentic-engineering-patterns
cd agentic-engineering-patterns
cargo install --locked --path crates/aep-cli
```

`cargo install` puts `aep` in `~/.cargo/bin`. Check the install with `aep --version`.

## Quick start

In any Git repository:

```bash
aep init      # adds .aep/config.toml, AGENTS.md, project-rules/README.md
aep doctor    # checks the install and the project
aep --skill   # the guide your coding agent reads first
```

Then open your coding agent in the repository and give it a task. The `AGENTS.md` that `aep init` wrote tells it to run `aep --skill` and follow the procedure for the task. You can follow along with `aep status`, `aep context <id>` and `aep timeline`. Running `aep init` again changes nothing, and existing `AGENTS.md` content is kept.

## How it works

1. **Plan**: the agent records direction, decisions and a change contract with BDD scenarios, then breaks it into stories.
2. **Implement**: `aep dispatch start` checks that a story is ready and opens an isolated worktree for the attempt.
3. **Verify**: `aep verify run` runs the checks declared in `.aep/config.toml` and records evidence tied to the exact revision.
4. **Deliver**: `aep deliver` records the merge or pull request with a receipt tied to the verified tree.
5. **Learn**: observations become lessons and project rules for the next piece of work.

Everything is plain YAML or Markdown under folders such as `project-ledger/` and `project-roadmap/`, kept by Git. `aep check` validates every record and link. More: [How AEP works](docs/how-it-works.md) and the [CLI and configuration reference](docs/workflow/aep-v5-cli.md).

## Documentation

- [How AEP works](docs/how-it-works.md): records, lifecycle, commands, verification, observing a project
- [CLI and configuration reference](docs/workflow/aep-v5-cli.md)
- [Moving a v4 project to v5](docs/workflow/aep-v5-migration.md)
- [Design decisions](docs/decisions/), starting with the [5.0 architecture](docs/decisions/aep-v5-rust-cli-architecture.md)
- [Roadmap](ROADMAP.md) and [changelog](CHANGELOG.md)
- [Documentation index](docs/README.md)

## Coming from v4

v4 was a set of Agent Skills installed with `npx skills`. It stays on the [`v4` branch](https://github.com/memorysaver/agentic-engineering-patterns/tree/v4) and its tags for existing installs, gets no new features and is being retired ([decision](docs/decisions/aep-v4-sunset.md)). Installing the v5 binary does not change a v4 project; `aep migrate` moves it over explicitly ([guide](docs/workflow/aep-v5-migration.md)). The v4 documents, including the [v4.1 guide](docs/archive/v4/workflow/aep-v4.1-guide.md), are in [docs/archive/v4](docs/archive/v4/README.md).

## Built with AEP

Open-source projects developed with AEP:

| Project | What it is | How it uses AEP |
| --- | --- | --- |
| [bungo](https://github.com/memorysaver/bungo) | A system that helps AI agents write copy, implemented as a single-file Node CLI. | Its `AGENTS.md` sends agents to `aep --skill` and its rules index; `.aep/config.toml` declares its stores, checks and policy. |

To add your project, open a pull request that adds a row to this table: its name with a link, one line on what it is, and how it uses AEP.

## Contributing

Issues and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to build and test AEP.

## License

MIT. See [LICENSE](LICENSE).
