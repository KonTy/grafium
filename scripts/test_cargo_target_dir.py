#!/usr/bin/env python3
import json
import os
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

    def test_overrides_are_absolute(self):
        def run(**env):
            return subprocess.check_output([str(SCRIPT)], text=True, cwd=REPO / "ui",
                                           env={**os.environ, **env}).strip()
        self.assertEqual(run(CARGO_TARGET_DIR="../target"), str(REPO / "target"))
        self.assertTrue(run(CARGO_TARGET_DIR="", GRAFIUM_BUILD_ROOT="builds")
                        .startswith(str(REPO / "ui" / "builds")))

    def test_android_ci_and_fdroid_build_where_they_collect(self):
        workflow = (REPO / ".github" / "workflows" / "release.yml").read_text()
        android = workflow.split("  build-android:")[1].split("\n  release:")[0]
        self.assertIn("CARGO_TARGET_DIR: ${{ github.workspace }}/target", android)
        self.assertIn("path: target/android-release/", android)
        recipe = (REPO / "fdroid" / "com.grafium.app.yml").read_text()
        self.assertIn('export CARGO_TARGET_DIR="$PWD/target"', recipe)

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
