"""Tests for the fork registry check, and guards for fork behavior outside Rust (fork/features.toml).

Run: python -m unittest scripts/ci/test_fork_scripts.py
"""

import re
import shutil
import subprocess
import sys
import tomllib
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))

import check_fork_features  # noqa: E402
import run_fork_guards  # noqa: E402


def read(rel: str) -> str:
    return (ROOT / rel).read_text(encoding="utf-8")


class ForkScriptTests(unittest.TestCase):
    def test_deb_repo_templates_are_skipped_for_oss(self):
        script = read("script/linux/bundle_deb")
        gated = re.findall(
            r'^if \[ "\$RELEASE_CHANNEL" != "oss" \]; then\n(.*?)^fi$', script, re.S | re.M
        )
        self.assertEqual(script.count(".repo.template"), 2)
        self.assertEqual("".join(gated).count(".repo.template"), 2)

    def test_rpm_spec_drops_repo_setup_for_oss(self):
        awk = shutil.which("awk")
        if awk is None:
            self.skipTest("awk is not on PATH")
        script = read("script/linux/bundle_rpm")
        oss_branch = script.split('if [ "$RELEASE_CHANNEL" = "oss" ]; then', 1)[1]
        program = re.search(r"awk '\n(.*?)\n  ' ", oss_branch, re.S).group(1)
        for artifact in ("app", "cli"):
            with self.subTest(artifact=artifact):
                template = read(f"resources/linux/rpm/{artifact}/warp.spec.template")
                self.assertIn("releases.warp.dev", template)
                spec = subprocess.run(
                    [awk, program], input=template, capture_output=True, encoding="utf-8", check=True
                ).stdout
                self.assertNotRegex(spec, r"releases\.warp\.dev|RPM-GPG-KEY")
                self.assertIn("exit 0", spec)

    def test_ci_does_not_start_on_its_own(self):
        workflow = read(".github/workflows/ci.yml")
        triggers = re.search(r"^on:\n(.*?)^\S", workflow, re.S | re.M).group(1)
        names = re.findall(r"^  (\w+):", triggers, re.M)
        self.assertEqual(names, ["workflow_dispatch", "workflow_call"])

    def test_oss_binaries_start_with_warp_cloud_disabled(self):
        for rel in ("app/src/bin/oss.rs", "crates/warp_tui/src/bin/oss.rs"):
            with self.subTest(binary=rel):
                source = read(rel)
                self.assertIn("server_config: WarpServerConfig::disabled(),", source)
                self.assertIn("oz_config: OzConfig::disabled(),", source)

    def test_bundles_carry_the_fork_identity(self):
        bundles = tomllib.loads(read("app/Cargo.toml"))["package"]["metadata"]["bundle"]["bin"]
        self.assertIn("warp-oss", bundles)
        for name, bundle in bundles.items():
            with self.subTest(bundle=name):
                self.assertTrue(bundle["identifier"].startswith("io.github.synthet."))
                self.assertTrue(bundle["name"].startswith("Synth "))

    def test_app_symbols_match_the_synth_term_symbol(self):
        # Only the fill may differ. An upstream merge that restores Warp's two-panel mark fails here.
        def shape(rel):
            return re.sub(r' fill(-opacity)?="[^"]*"', "", read(rel))

        master = shape("assets/branding/synth-term/synth-term-symbol.svg")
        for name in (
            "warp",
            "warp-2",
            "warp-3",
            "warp-drive",
            "warp-logo-light",
            "warp-logo-dark",
            "warp-logo-neutral",
        ):
            with self.subTest(symbol=name):
                self.assertEqual(shape(f"app/assets/bundled/svg/{name}.svg"), master)


class RegistryCheckTests(unittest.TestCase):
    registry = {
        "feature": [
            {
                "id": "kept",
                "summary": "s",
                "docs": "README.md",
                "gate": "g",
                "reapply": "r",
                "files": ["app/src/a.rs", "app/src/b.rs"],
            }
        ],
        "incidental": [{"files": ["docs/*"], "reason": "Documentation"}],
    }

    def check(self, *diverged):
        def git(*args):
            return list(diverged) if args[0] == "diff" else []

        with mock.patch.object(check_fork_features, "git", git):
            return check_fork_features.check(self.registry, "REF", False)

    def test_all_claims_diverge(self):
        errors, _, incidental = self.check("app/src/a.rs", "app/src/b.rs", "docs/x.md")
        self.assertEqual(errors, [])
        self.assertEqual(incidental, {"Documentation": ["docs/x.md"]})

    def test_unclaimed_file_is_reported(self):
        errors, _, _ = self.check("app/src/a.rs", "app/src/b.rs", "app/src/new.rs")
        self.assertEqual(errors, ["app/src/new.rs differs from REF but no feature claims it"])

    def test_claimed_file_back_to_upstream_is_reported(self):
        errors, _, _ = self.check("app/src/a.rs")
        self.assertEqual(len(errors), 1)
        self.assertIn("[kept] app/src/b.rs no longer differs from REF", errors[0])


class GuardPlanTests(unittest.TestCase):
    builds = run_fork_guards.read_builds("# comment\n-p a --lib | crates/a/ crates/b/\n-p warp | app/\n")

    def test_tests_run_in_the_build_that_owns_their_folder(self):
        tests = ["app/src/x_tests.rs::one", "crates/b/src/y.rs::two", "scripts/ci/z.py::three"]
        rust, unplaced = run_fork_guards.plan(tests, self.builds)
        self.assertEqual(rust, [(["-p", "a", "--lib"], ["two"]), (["-p", "warp"], ["one"])])
        self.assertEqual(unplaced, [])

    def test_rust_test_outside_every_build_is_reported(self):
        tests = ["crates/c/src/x.rs::one", "app/src/no_name.rs"]
        self.assertEqual(run_fork_guards.plan(tests, self.builds), ([], tests))


if __name__ == "__main__":
    unittest.main()
