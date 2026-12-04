#!/usr/bin/env node
// npm launcher for the native `aep` CLI.
//
//   npm i -g github:memorysaver/agentic-engineering-patterns#v5.0.2
//   npx github:memorysaver/agentic-engineering-patterns#v5.0.2 --help
//
// On first run it downloads the release archive for this package's version and
// platform (the same aep-<target>.tar.gz and .sha256 that scripts/install.sh
// uses), checks its SHA-256, caches the binary and runs it. Later runs use the
// cache. It needs Node.js 20 or newer, `tar` and network access on first run;
// it has no dependencies and no install scripts.
//
// Environment:
//   AEP_LAUNCHER_VERSION   Release tag to run instead of this package's version (e.g. v5.0.1 or 5.0.1).
//   AEP_LAUNCHER_BASE_URL  http(s) directory URL holding aep-<target>.tar.gz and its .sha256
//                          (default: the tag's GitHub release assets).
//   AEP_LAUNCHER_CACHE     Cache directory (default: $XDG_CACHE_HOME/aep/npm or ~/.cache/aep/npm).
// The SHA-256 check always applies: the archive must match the .sha256 published
// next to it, whichever tag or base URL is used.
//
// All launcher messages go to stderr, so `aep --json ... > file` stays clean on a first run.

import { spawn, spawnSync } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import {
  chmodSync,
  existsSync,
  mkdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const REPO = "memorysaver/agentic-engineering-patterns";
const SOURCE_BUILD = `https://github.com/${REPO}#install`;

const log = (message) => process.stderr.write(`aep-launcher: ${message}\n`);
const fail = (message) => {
  log(`error: ${message}`);
  process.exit(1);
};

function target() {
  const key = `${process.platform}/${process.arch}`;
  if (key === "linux/x64") return "x86_64-unknown-linux-gnu";
  if (key === "darwin/arm64") return "aarch64-apple-darwin";
  return fail(
    `no prebuilt aep for ${key}; prebuilt binaries exist for Linux x86_64 and macOS Apple Silicon. ` +
      `Build from source with cargo instead: ${SOURCE_BUILD}`,
  );
}

function packageTag() {
  const manifest = join(dirname(fileURLToPath(import.meta.url)), "..", "package.json");
  return `v${JSON.parse(readFileSync(manifest, "utf8")).version}`;
}

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

const DOWNLOAD_TIMEOUT_MS = 300_000;

async function download(url) {
  try {
    const response = await fetch(url, {
      redirect: "follow",
      signal: AbortSignal.timeout(DOWNLOAD_TIMEOUT_MS),
    });
    if (!response.ok) return fail(`download failed: ${url} (HTTP ${response.status})`);
    return Buffer.from(await response.arrayBuffer());
  } catch (error) {
    return fail(
      `download failed: ${url} (${error.cause?.message ?? error.message}). ` +
        "Behind an HTTP proxy, Node.js 24 or newer uses HTTPS_PROXY only with NODE_USE_ENV_PROXY=1.",
    );
  }
}

async function install(tag, base, triple, destination) {
  const archive = `aep-${triple}.tar.gz`;
  log(`downloading aep ${tag} for ${triple}`);
  const bytes = await download(`${base}/${archive}`);
  const published = (await download(`${base}/${archive}.sha256`))
    .toString("utf8")
    .trim()
    .split(/\s+/)[0];
  if (!/^[0-9a-f]{64}$/.test(published ?? ""))
    return fail(`malformed checksum file: ${base}/${archive}.sha256`);
  const actual = sha256(bytes);
  if (actual !== published)
    return fail(`checksum mismatch for ${archive} (expected ${published}, got ${actual})`);

  // Unpack in a private folder next to the destination, then rename into place,
  // so concurrent first runs never see a partial binary.
  const work = join(dirname(destination), `.tmp-${process.pid}-${randomBytes(4).toString("hex")}`);
  mkdirSync(work, { recursive: true });
  try {
    writeFileSync(join(work, archive), bytes);
    const tar = spawnSync("tar", ["-xzf", archive, "aep"], {
      cwd: work,
      stdio: ["ignore", "ignore", "inherit"],
    });
    if (tar.error) return fail(`tar is required to unpack ${archive} (${tar.error.message})`);
    if (tar.status !== 0 || !existsSync(join(work, "aep")))
      return fail(`${archive} did not contain aep`);
    chmodSync(join(work, "aep"), 0o755);
    renameSync(join(work, "aep"), destination);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
  log(`cached ${destination}`);
}

function run(binary, args) {
  const child = spawn(binary, args, { stdio: "inherit" });
  // A terminal delivers Ctrl-C (SIGINT) and hang-up (SIGHUP) to the whole
  // foreground process group, so the child already has them: forwarding would
  // deliver them twice. Without a terminal, and always for SIGTERM, forward.
  const viaTerminal = new Set(process.stdin.isTTY ? ["SIGINT", "SIGHUP"] : []);
  const forward = ["SIGINT", "SIGTERM", "SIGHUP"].map((signal) => {
    const handler = () => {
      if (!viaTerminal.has(signal)) child.kill(signal);
    };
    process.on(signal, handler);
    return [signal, handler];
  });
  child.on("error", (error) => fail(`cannot run ${binary} (${error.message})`));
  child.on("exit", (code, signal) => {
    for (const [name, handler] of forward) process.removeListener(name, handler);
    if (signal) process.kill(process.pid, signal);
    else process.exit(code ?? 1);
  });
}

async function main() {
  const triple = target();
  const requested = process.env.AEP_LAUNCHER_VERSION;
  const tag = requested ? (requested.startsWith("v") ? requested : `v${requested}`) : packageTag();
  const base = (
    process.env.AEP_LAUNCHER_BASE_URL || `https://github.com/${REPO}/releases/download/${tag}`
  ).replace(/\/+$/, "");
  if (!/^https?:\/\//.test(base))
    return fail(`AEP_LAUNCHER_BASE_URL must be an http(s) URL: ${base}`);
  const cacheRoot =
    process.env.AEP_LAUNCHER_CACHE ||
    join(process.env.XDG_CACHE_HOME || join(homedir(), ".cache"), "aep", "npm");
  // The source URL is part of the cache key, so a binary fetched through an
  // override never stands in for the official release of the same tag.
  const slot = join(cacheRoot, `${tag}-${triple}-${sha256(base).slice(0, 12)}`);
  const binary = join(slot, "aep");
  if (!existsSync(binary)) {
    mkdirSync(slot, { recursive: true });
    await install(tag, base, triple, binary);
  }
  run(binary, process.argv.slice(2));
}

main().catch((error) => fail(error.stack ?? String(error)));
