#!/usr/bin/env python3
import json
import subprocess
import tempfile
import unittest
from pathlib import Path


REPO = Path(__file__).resolve().parents[1]
SCRIPT = REPO / "scripts" / "cargo-target-dir.sh"


def resolve(path: Path) -> str:
    return subprocess.check_output([str(SCRIPT), str(path)], text=True).strip()


class CargoTargetDirTests(unittest.TestCase):
    def test_stable_for_same_checkout(self):
        self.assertEqual(resolve(REPO), resolve(REPO))

    def test_distinct_for_distinct_checkouts(self):
        with tempfile.TemporaryDirectory() as first, tempfile.TemporaryDirectory() as second:
            self.assertNotEqual(resolve(Path(first)), resolve(Path(second)))

    def test_target_is_outside_checkout(self):
        target = Path(resolve(REPO))
        self.assertFalse(target.is_relative_to(REPO))
        self.assertTrue(target.parts[-1] == "target")

    def test_rpm_smoke_infers_target_from_package_path(self):
        source = (REPO / "scripts" / "smoke-linux-rpm.sh").read_text()
        self.assertIn('target_dir="${package%/release/bundle/rpm/*}"', source)
        self.assertIn('test -d "$target_dir/release/bundled-libs"', source)

    def test_bundle_override_honors_explicit_ci_target(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            target = root / "target"
            output = root / "override.json"
            subprocess.check_call([
                str(REPO / "scripts" / "tauri-bundle-config.py"),
                str(output), "--target-dir", "../target",
            ], cwd=REPO / "ui")
            resources = json.loads(output.read_text())["bundle"]["resources"]
            resource = next(iter(resources))
            self.assertTrue(Path(resource.removesuffix("/*")).is_absolute())
            expected_target = (REPO / "target").resolve()
            self.assertEqual(resource, f"{expected_target}/release/bundled-libs/*")


if __name__ == "__main__":
    unittest.main()
