#!/usr/bin/env python3
"""Check that the release version agrees everywhere it is written.

The Cargo workspace version (Cargo.toml) and the npm launcher version
(package.json) must be equal, README.md's "Current release: **<version>**"
line must name the same version, and CHANGELOG.md must have a `## [<version>]`
entry. With --tag, the tag must be `v<version>` and the changelog entry must
carry a release date (YYYY-MM-DD), not "Unreleased".

Usage: python3 scripts/check-version.py [--tag v5.0.2]
"""

import argparse
import json
import pathlib
import re
import sys
import tomllib

root = pathlib.Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser()
parser.add_argument("--tag", help="release tag being published, e.g. v5.0.2")
args = parser.parse_args()

cargo = tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"]["version"]
npm = json.loads((root / "package.json").read_text())["version"]
errors = []
if cargo != npm:
    errors.append(f"Cargo.toml workspace version {cargo} != package.json version {npm}")

readme = re.search(r"^Current release: \*\*([^*]+)\*\*", (root / "README.md").read_text(), re.MULTILINE)
if not readme:
    errors.append("README.md has no 'Current release: **<version>**' line")
elif readme.group(1) != cargo:
    errors.append(f"README.md 'Current release' {readme.group(1)} != Cargo.toml workspace version {cargo}")

entry = re.search(rf"^## \[{re.escape(cargo)}\](.*)$", (root / "CHANGELOG.md").read_text(), re.MULTILINE)
if not entry:
    errors.append(f"CHANGELOG.md has no '## [{cargo}]' entry")
if args.tag is not None:
    if args.tag != f"v{cargo}":
        errors.append(f"tag {args.tag} != v{cargo}")
    if entry and not re.search(r"\d{4}-\d{2}-\d{2}", entry.group(1)):
        errors.append(f"CHANGELOG.md entry for {cargo} has no release date: '{entry.group(0)}'")

for error in errors:
    print(f"check-version: {error}", file=sys.stderr)
if errors:
    sys.exit(1)
print(f"check-version: {cargo} agrees in Cargo.toml, package.json, README.md and CHANGELOG.md" + (f" (tag {args.tag})" if args.tag else ""))
