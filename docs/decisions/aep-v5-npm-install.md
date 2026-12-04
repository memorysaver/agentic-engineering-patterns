# AEP 5.0.2: install with npm from a GitHub tag

Status: accepted for 5.0.2 (2026-12-04). AEP stays a single Rust binary; 5.0.2 changes how it is installed, not what it does.

## Decision

`npm i -g github:memorysaver/agentic-engineering-patterns#v5.0.2` (or `npx github:...#v5.0.2`) puts `aep` on `PATH`. No npm registry is involved: npm clones the tag and packs the repository's root `package.json`. `npm i -g` works with npm 10 and newer; `npx` with a Git spec needs npm 11 or newer, because npm 10 stops with "GitFetcher requires an Arborist constructor".

That package is a launcher, `bin/aep.mjs`: plain Node.js (20 or newer), no dependencies, no install scripts. On first run it:

1. maps the platform to a release target: Linux x86_64 → `x86_64-unknown-linux-gnu`, macOS Apple Silicon → `aarch64-apple-darwin`; anything else stops with a message pointing to the source build;
2. downloads `aep-<target>.tar.gz` and `aep-<target>.tar.gz.sha256` from the GitHub release named by the package's own version, the same assets `scripts/install.sh` uses;
3. refuses the archive unless its SHA-256 equals the published one;
4. unpacks `aep` with `tar` into a private temporary folder and renames it into a cache slot `<cache>/<tag>-<target>-<source digest>/aep`, so concurrent first runs never run a partial file;
5. runs it with the same arguments, stdin, stdout and stderr, and exits with its exit code (or re-raises its signal). SIGTERM is forwarded; SIGINT and SIGHUP are forwarded only without a terminal, because a terminal already sends them to the child. Launcher messages go to stderr only.

Downloads time out after five minutes. Node's `fetch` honours `HTTPS_PROXY` only on Node.js 24 or newer with `NODE_USE_ENV_PROXY=1`; behind a proxy without that, use the curl script.

Later runs find the cached binary and only start it. Upgrading is installing again with a newer tag; the new package version selects a new cache slot.

## Why not a postinstall download

npm skips lifecycle scripts under `--ignore-scripts`, which many environments set, and `npx` must work on a cold cache. Downloading on first run works in both cases.

## Why the dashboard moved

When npm installs from Git and the package's manifest declares `workspaces` or a `build`, `prepare`, `prepack`, `preinstall`, `install` or `postinstall` script, it first runs a full `npm install` inside the clone. The root `package.json` was the deferred dashboard's Bun workspace root, whose `workspace:*` and `catalog:` specifiers npm cannot resolve (`EUNSUPPORTEDPROTOCOL`). npm cannot install from a Git subdirectory, so the root manifest has to be the launcher package. The Bun workspace moved unchanged into `dashboard/`. The root manifest keeps only the skills scripts and the lint tools for the pre-commit hook as `devDependencies`, which npm does not install for a Git dependency.

## Test override

A release's assets exist only after its tag is published, so CI cannot run the tree's own version before release. Two environment variables point the launcher elsewhere:

- `AEP_LAUNCHER_VERSION`: the release tag to download instead of the package version (CI uses the newest published release);
- `AEP_LAUNCHER_BASE_URL`: an http(s) directory holding the archive and its `.sha256`.

Neither skips the SHA-256 check. The source URL is part of the cache key, so a binary fetched through an override never stands in for the official release of the same tag. `AEP_LAUNCHER_CACHE` moves the cache. `scripts/test-npm-launcher.sh` packs the launcher, checks the package holds only the launcher, manifest, README and license, installs it globally into a private prefix, runs `aep --version` and an embedded-guidance query, checks exit-code passthrough, and serves a corrupted archive from a local HTTP server to prove it is refused. CI runs it on Ubuntu and macOS and also installs the commit itself with `npm i -g github:<repo>#<sha>` and `npx`.

## Release order

The README's npm command names the new tag, which exists only once the release is published, and CI before the tag proves the launcher against the previous release. So the order is: merge, tag, let the release job publish the archives, then run `npx github:memorysaver/agentic-engineering-patterns#<tag> --version` once and check it prints the new version. After that, move `AEP_LAUNCHER_VERSION` in CI and in `scripts/test-npm-launcher.sh` to the new release.

## Versions

The launcher downloads the release named by `package.json`, so that version must equal the Cargo workspace version. `scripts/check-version.py` checks Cargo.toml, package.json and the changelog entry on every CI run; the release job runs it with `--tag`, which also requires the tag to match and the changelog entry to carry its date.

## Platforms

5.0.2 keeps the two released targets. Adding one more would cost:

- **Linux arm64** (`aarch64-unknown-linux-gnu`): one matrix row on GitHub's Linux arm64 runner, one line each in `scripts/install.sh` and `bin/aep.mjs`, a launcher CI row, and documentation. Natively built and tested; extra CI time per run.
- **macOS Intel** (`x86_64-apple-darwin`): the same file changes, plus a build choice: GitHub's Intel macOS runner images are being phased out, so the row would either use the last Intel image while it lasts or cross-compile on Apple Silicon and test only under Rosetta. The target was last built before 5.0.0-preview.1.

Until then both use the source build (`cargo install --locked --path crates/aep-cli`).
