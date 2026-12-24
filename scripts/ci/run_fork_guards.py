#!/usr/bin/env python3
"""Run the guard tests registered in fork/features.toml. Part of script/fork-check.

Python and PowerShell guards run first. The Rust guards then run under cargo-nextest, in the builds
listed in fork/guard_filter.txt and always filtered to the registered names: the full `warp` suite
can close open Synth Term windows (warp-k7h9k).

Cargo runs with --offline --locked, so dependencies must already be downloaded (`cargo fetch`).

Usage:
  python -I scripts/ci/run_fork_guards.py
"""

from __future__ import annotations

import json
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REGISTRY = ROOT / "fork" / "features.toml"
BUILDS = ROOT / "fork" / "guard_filter.txt"
OFFLINE = ["--offline", "--locked"]


def registered_tests(registry: dict) -> list[str]:
    tests = [test for feature in registry.get("feature", []) for test in feature.get("tests", [])]
    return list(dict.fromkeys(tests))


def read_builds(text: str) -> list[tuple[list[str], tuple[str, ...]]]:
    builds = []
    for line in text.splitlines():
        if line.strip() and not line.startswith("#"):
            args, _, folders = line.partition("|")
            builds.append((args.split(), tuple(folders.split())))
    return builds


def plan(tests: list[str], builds: list) -> tuple[list[tuple[list[str], list[str]]], list[str]]:
    """Return the test names for each build, and the Rust tests that fit no build."""
    names: list[list[str]] = [[] for _ in builds]
    unplaced = []
    for test in tests:
        path, _, name = test.partition("::")
        if not path.endswith(".rs"):
            continue
        for index, (_, folders) in enumerate(builds):
            if name and folders and path.startswith(folders):
                names[index].append(name)
                break
        else:
            unplaced.append(test)
    return [(args, found) for (args, _), found in zip(builds, names) if found], unplaced


def run(command: list[str]) -> bool:
    print(f"+ {subprocess.list2cmdline(command)}", flush=True)
    return subprocess.run(command, cwd=ROOT).returncode == 0


def run_script_guard(path: str) -> bool:
    if path.endswith(".py"):
        return run([sys.executable, "-m", "unittest", path])
    if path.endswith(".ps1"):
        if sys.platform != "win32":
            print(f"skipped: {path} runs only on Windows")
            return True
        return run(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", path])
    print(f"error: don't know how to run guard test {path}")
    return False


def compiled_names(args: list[str], expression: str) -> set[str] | None:
    """Names of the tests this build compiles and the filter selects; None if the build fails."""
    listing = subprocess.run(
        ["cargo", "nextest", "list", *OFFLINE, *args, "-E", expression, "--message-format", "json"],
        cwd=ROOT,
        stdout=subprocess.PIPE,
        encoding="utf-8",
    )
    if listing.returncode != 0:
        return None
    return {
        name.rsplit("::", 1)[-1]
        for suite in json.loads(listing.stdout)["rust-suites"].values()
        for name, case in suite["testcases"].items()
        if case["filter-match"]["status"] == "matches"
    }


def run_rust_guards(args: list[str], names: list[str]) -> bool:
    print(f"building {len(names)} Rust guard test(s): {' '.join(args)}", flush=True)
    expression = f"test(/(^|::)({'|'.join(names)})$/)"
    compiled = compiled_names(args, expression)
    if compiled is None:
        print(f"error: could not build the guard tests: {' '.join(args)}")
        return False
    missing = [name for name in names if name not in compiled]
    # Some guards are Windows-only, so another platform can't tell those from a lost test.
    on_windows = sys.platform == "win32"
    for name in missing:
        print(f"{'error' if on_windows else 'skipped'}: guard test {name} is not in this build")
    if not compiled:
        return not on_windows
    passed = run(["cargo", "nextest", "run", *OFFLINE, "--no-fail-fast", *args, "-E", expression])
    return passed and not (missing and on_windows)


def main() -> int:
    tests = registered_tests(tomllib.loads(REGISTRY.read_text(encoding="utf-8")))
    rust, unplaced = plan(tests, read_builds(BUILDS.read_text(encoding="utf-8")))

    scripts = dict.fromkeys(path for path in (t.partition("::")[0] for t in tests) if not path.endswith(".rs"))
    results = [run_script_guard(path) for path in scripts]
    for test in unplaced:
        print(f"error: {test} fits no build in fork/guard_filter.txt")
    if unplaced or not all(results):
        print("error: skipped the Rust guard tests, because a quicker check failed")
        return 1

    if shutil.which("cargo-nextest") is None:
        print("error: cargo-nextest is not installed (script/install_cargo_test_deps)")
        return 1
    results = [run_rust_guards(args, names) for args, names in rust]
    if not all(results):
        return 1
    print(f"ok: guard tests passed in {len(rust)} Rust build(s) and {len(scripts)} script(s).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
