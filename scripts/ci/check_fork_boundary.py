#!/usr/bin/env python3
"""Fail when an upstream merge brings back a commercial or Warp Inc. surface.

Scans string literals in non-test Rust sources for sign-up, upgrade, credits and Warp-feedback
wording. Many such strings still exist in surfaces the fork keeps compiling but never renders, so
hits are compared with a reviewed baseline, fork/boundary-baseline.txt (`path<TAB>literal`, no
line numbers, so unrelated edits don't churn it). Only *new* hits fail.

When a new hit appears: neuter the surface (see docs/architecture/cloud-surface-audit.md), or, if
it is provably unreachable in OSS, add it to the baseline with --update after review.

Usage:
  python -I scripts/ci/check_fork_boundary.py [--update]
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BASELINE = ROOT / "fork" / "boundary-baseline.txt"
PATTERN = re.compile(
    r'"[^"\n]*(?:Sign up|Upgrade|Compare plans|Add credits|Buy credits|create an account'
    r'|warpdotdev\.typeform\.com|go\.warp\.dev/join-preview)[^"\n]*"'
)
TEST_PATH = re.compile(r"(_tests?\.rs$|/tests/|mod_test\.rs$)")


def current_hits() -> set[str]:
    files = subprocess.run(
        ["git", "ls-files", "app/src/*.rs", "crates/*.rs"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout.splitlines()
    hits: set[str] = set()
    for rel in files:
        if TEST_PATH.search(rel):
            continue
        path = ROOT / rel
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8", errors="replace")
        for literal in PATTERN.findall(text):
            hits.add(f"{rel}\t{literal}")
    return hits


def read_baseline() -> set[str]:
    if not BASELINE.is_file():
        return set()
    return {
        line
        for line in BASELINE.read_text(encoding="utf-8").splitlines()
        if line and not line.startswith("#")
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Check commercial/Warp Inc. strings against the baseline.")
    parser.add_argument("--update", action="store_true", help="rewrite the baseline from the tree (review the diff!)")
    args = parser.parse_args()

    hits = current_hits()
    if args.update:
        header = (
            "# Reviewed commercial/Warp Inc. string literals that stay in the tree but are not\n"
            "# reachable in the OSS build. Regenerate with:\n"
            "#   python -I scripts/ci/check_fork_boundary.py --update\n"
            "# and review every added line before committing.\n"
        )
        BASELINE.write_text(header + "".join(f"{h}\n" for h in sorted(hits)), encoding="utf-8", newline="\n")
        print(f"baseline updated: {len(hits)} entries")
        return 0

    baseline = read_baseline()
    new = sorted(hits - baseline)
    gone = sorted(baseline - hits)
    for entry in gone:
        print(f"note: baseline entry no longer present (prune with --update): {entry}")
    for entry in new:
        path, literal = entry.split("\t", 1)
        print(f"error: {path}: new commercial/Warp Inc. string {literal}")
    if new:
        print(f"\n{len(new)} new boundary hit(s). Neuter them or review and run --update.")
        return 1
    print(f"ok: {len(hits)} known hits, none new.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
