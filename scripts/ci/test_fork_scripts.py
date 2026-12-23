"""Guard tests for fork behavior that lives in shell scripts and workflows (see fork/features.toml).

Run: python -m unittest scripts/ci/test_fork_scripts.py
"""

import re
import shutil
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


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


if __name__ == "__main__":
    unittest.main()
