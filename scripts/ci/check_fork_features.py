#!/usr/bin/env python3
"""Check fork/features.toml against the tree.

Every Synth Term fork feature is registered in fork/features.toml. This script fails when an
upstream merge (or a careless edit) drops a fork gate, deletes its guard test, or brings back a
file the fork removed:

  1. each `anchors` file contains `SYNTH-FORK(<id>)`;
  2. each `SYNTH-FORK(<id>)` in the tree names a registered id;
  3. each `tests` entry `path::name` resolves to a Rust `fn name` or Python `def name` in that
     file; an entry without `::name` is a whole test script and must exist;
  4. each `docs` file exists, `reapply` is non-empty, and `absent` files stay deleted;
  5. with --upstream REF, every file that differs from REF is claimed by a feature's
     `files`/`anchors`/`absent` or by an `[[incidental]]` entry, and every claim still matches a
     file that differs. A claimed file equal to REF means a merge took upstream's side of it.
     Files that only an `[[incidental]]` entry claims are counted; --list-incidental names them.

REF is compared with the working tree, so it also works before a merge is committed. Use the last
upstream commit merged into the fork, or FETCH_HEAD while merging it; a commit that is not merged
also lists upstream's own changes.

Features with no tests are reported as unguarded; --require-tests turns that into an error.

Usage:
  python -I scripts/ci/check_fork_features.py [--upstream REF] [--require-tests]
"""

from __future__ import annotations

import argparse
import fnmatch
import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REGISTRY = ROOT / "fork" / "features.toml"
MARKER = re.compile(r"SYNTH-FORK\(([a-z0-9-]+)\)")
ID_SHAPE = re.compile(r"^[a-z0-9]+(-[a-z0-9]+)*$")


def git(*args: str) -> list[str]:
    out = subprocess.run(
        ["git", "-c", "core.quotepath=off", *args],
        cwd=ROOT,
        check=True,
        capture_output=True,
        encoding="utf-8",
    ).stdout
    return [line for line in out.splitlines() if line]


def read(rel: str) -> str | None:
    path = ROOT / rel
    if not path.is_file():
        return None
    return path.read_text(encoding="utf-8", errors="replace")


def claims(patterns: list[str], rel: str) -> bool:
    # fnmatch's `*` already crosses `/`; also let `dir/**/x` match `dir/x`.
    return any(
        fnmatch.fnmatchcase(rel, p) or fnmatch.fnmatchcase(rel, p.replace("/**/", "/"))
        for p in patterns
    )


def check(
    registry: dict, upstream: str | None, require_tests: bool
) -> tuple[list[str], list[str], dict[str, list[str]]]:
    errors: list[str] = []
    incidental: dict[str, list[str]] = {}
    warnings: list[str] = []
    features = registry.get("feature", [])
    ids: set[str] = set()

    for feature in features:
        fid = feature.get("id", "<missing id>")
        where = f"[{fid}]"
        if not ID_SHAPE.match(fid):
            errors.append(f"{where} id must be kebab-case")
        if fid in ids:
            errors.append(f"{where} duplicate id")
        ids.add(fid)

        for key in ("summary", "docs", "gate", "reapply"):
            if not str(feature.get(key, "")).strip():
                errors.append(f"{where} missing `{key}`")

        docs = str(feature.get("docs", "")).split("#", 1)[0]
        if docs and not (ROOT / docs).is_file():
            errors.append(f"{where} docs file not found: {docs}")

        marker = f"SYNTH-FORK({fid})"
        for anchor in feature.get("anchors", []):
            text = read(anchor)
            if text is None:
                errors.append(f"{where} anchor file not found: {anchor}")
            elif marker not in text:
                errors.append(f"{where} {anchor} lost its `{marker}` marker")

        for gone in feature.get("absent", []):
            if (ROOT / gone).exists():
                errors.append(f"{where} {gone} must stay deleted (fork removed it)")

        tests = feature.get("tests", [])
        if not tests:
            msg = f"{where} has no guard test"
            (errors if require_tests else warnings).append(msg)
        for test in tests:
            path, _, name = test.partition("::")
            text = read(path)
            if text is None:
                errors.append(f"{where} test file not found: {path}")
            elif name and not re.search(rf"\b(?:fn|def)\s+{re.escape(name)}\s*[<(]", text):
                errors.append(f"{where} test `{name}` not found in {path}")

    for rel in git("ls-files", "*.rs", "script/*", ".github/*"):
        text = read(rel)
        if text is None:
            continue
        for found in set(MARKER.findall(text)):
            if found not in ids:
                errors.append(f"{rel}: SYNTH-FORK({found}) names no registered feature")

    if upstream:
        diverged = git("diff", "--name-only", "--no-renames", upstream)
        patterns = []
        for feature in features:
            claimed = dict.fromkeys([*feature.get("files", []), *feature.get("anchors", [])])
            for pattern in claimed:
                if not any(claims([pattern], rel) for rel in diverged):
                    errors.append(
                        f"[{feature.get('id')}] {pattern} no longer differs from {upstream}: "
                        "reapply the fork change, or drop the claim if it is obsolete"
                    )
            patterns += [*claimed, *feature.get("absent", [])]
        for rel in diverged:
            if claims(patterns, rel):
                continue
            for entry in registry.get("incidental", []):
                if claims(entry.get("files", []), rel):
                    incidental.setdefault(entry["reason"], []).append(rel)
                    break
            else:
                errors.append(f"{rel} differs from {upstream} but no feature claims it")

    return errors, warnings, incidental


def main() -> int:
    parser = argparse.ArgumentParser(description="Check fork/features.toml against the tree.")
    parser.add_argument("--upstream", help="last upstream commit merged into the fork")
    parser.add_argument(
        "--list-incidental", action="store_true", help="name the files only [[incidental]] claims"
    )
    parser.add_argument("--require-tests", action="store_true", help="fail on features without tests")
    args = parser.parse_args()

    registry = tomllib.loads(REGISTRY.read_text(encoding="utf-8"))
    errors, warnings, incidental = check(registry, args.upstream, args.require_tests)

    for reason, files in incidental.items():
        print(f"note: {len(files)} diverged file(s) belong to no feature: {reason}")
        if args.list_incidental:
            print("".join(f"  {rel}\n" for rel in files), end="")
    for w in warnings:
        print(f"warning: {w}")
    for e in errors:
        print(f"error: {e}")
    count = len(registry.get("feature", []))
    if errors:
        print(f"\n{len(errors)} error(s) across {count} fork features. See fork/features.toml.")
        return 1
    print(f"ok: {count} fork features checked, {len(warnings)} warning(s).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
