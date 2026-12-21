#!/usr/bin/env python3
import importlib.util
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import unittest
from unittest import mock
import zipfile

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/audit-android-apk.py"
SPEC = importlib.util.spec_from_file_location("audit_android_apk", SCRIPT)
assert SPEC and SPEC.loader
AUDIT = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(AUDIT)

BADGING = """\
package: name='com.grafium.app' versionCode='202' versionName='0.0.202' platformBuildVersionName='16' platformBuildVersionCode='36' compileSdkVersion='36' compileSdkVersionCodename='16'
sdkVersion:'24'
targetSdkVersion:'36'
minSdkVersion:'24'
application-label:'Grafium'
native-code: 'arm64-v8a'
"""

XMLTREE = """\
N: android=http://schemas.android.com/apk/res/android (line=2)
  E: manifest (line=2)
      E: queries (line=8)
        E: package (line=9)
          A: http://schemas.android.com/apk/res/android:name(0x01010003)="com.silentpulse.messenger" (Raw: "com.silentpulse.messenger")
      E: application (line=12)
        A: http://schemas.android.com/apk/res/android:allowBackup(0x01010280)=false
        A: http://schemas.android.com/apk/res/android:dataExtractionRules(0x010104ff)=@0x7f120006
        A: http://schemas.android.com/apk/res/android:fullBackupContent(0x010104eb)=@0x7f120005
        A: http://schemas.android.com/apk/res/android:usesCleartextTraffic(0x010104ec)=false
        A: http://schemas.android.com/apk/res/android:debuggable(0x0101000f)=false
"""

COMPONENT_XMLTREE = """\
N: android=http://schemas.android.com/apk/res/android (line=2)
  E: manifest (line=2)
    E: application (line=10)
        E: activity (line=11)
          A: http://schemas.android.com/apk/res/android:name(0x01010003)="com.grafium.app.MainActivity" (Raw: "com.grafium.app.MainActivity")
          A: http://schemas.android.com/apk/res/android:exported(0x01010010)=true
        E: service (line=20)
          A: http://schemas.android.com/apk/res/android:name(0x01010003)="com.grafium.app.ReaderVolumeService" (Raw: "com.grafium.app.ReaderVolumeService")
          A: http://schemas.android.com/apk/res/android:permission(0x01010006)="android.permission.BIND_ACCESSIBILITY_SERVICE" (Raw: "android.permission.BIND_ACCESSIBILITY_SERVICE")
          A: http://schemas.android.com/apk/res/android:exported(0x01010010)=true
        E: receiver (line=30)
          A: http://schemas.android.com/apk/res/android:name(0x01010003)="com.grafium.app.AssistantReceiver" (Raw: "com.grafium.app.AssistantReceiver")
          A: http://schemas.android.com/apk/res/android:exported(0x01010010)=true
            E: intent-filter (line=34)
        E: provider (line=40)
          A: http://schemas.android.com/apk/res/android:name(0x01010003)="androidx.core.content.FileProvider" (Raw: "androidx.core.content.FileProvider")
          A: http://schemas.android.com/apk/res/android:exported(0x01010010)=false
"""


class AndroidApkAuditTest(unittest.TestCase):
    def test_sherpa_evidence_reads_gradle_dependency_and_reports_its_digest(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            gradle = root / "gradle"
            aar = (
                gradle / "caches/modules-2/files-2.1"
                / "com.github.k2-fsa.sherpa-onnx/sherpa-onnx/v1.13.8"
                / "artifact-hash/sherpa-onnx-v1.13.8.aar"
            )
            aar.parent.mkdir(parents=True)
            aar.write_bytes(b"resolved dependency")
            with mock.patch.dict(os.environ, {"GRADLE_USER_HOME": str(gradle)}):
                evidence = AUDIT.sherpa_aar_evidence(root)
            self.assertTrue(evidence["present"])
            self.assertEqual(str(aar), evidence["path"])
            self.assertEqual(
                hashlib.sha256(b"resolved dependency").hexdigest(),
                evidence["sha256"],
            )

    def test_sherpa_evidence_rejects_conflicting_cached_artifacts(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            gradle = root / "gradle"
            dependency = (
                gradle / "caches/modules-2/files-2.1"
                / "com.github.k2-fsa.sherpa-onnx/sherpa-onnx/v1.13.8"
            )
            for name in ("first", "second"):
                aar = dependency / name / "sherpa-onnx-v1.13.8.aar"
                aar.parent.mkdir(parents=True)
                aar.write_bytes(name.encode())
            with mock.patch.dict(os.environ, {"GRADLE_USER_HOME": str(gradle)}):
                with self.assertRaisesRegex(AUDIT.AuditError, "conflicting"):
                    AUDIT.sherpa_aar_evidence(root)

    def test_parses_package_sdk_label_and_abi(self):
        parsed = AUDIT.parse_badging(BADGING)
        self.assertEqual("com.grafium.app", parsed["applicationId"])
        self.assertEqual(202, parsed["versionCode"])
        self.assertEqual("0.0.202", parsed["versionName"])
        self.assertEqual((24, 36, 36),
                         (parsed["minSdk"], parsed["targetSdk"], parsed["compileSdk"]))
        self.assertEqual(["arm64-v8a"], parsed["badgingAbis"])

    def test_parses_requested_and_declared_permissions(self):
        parsed = AUDIT.parse_permissions(
            "package: com.grafium.app\n"
            "uses-permission: name='android.permission.INTERNET'\n"
            "permission: com.grafium.app.PRIVATE\n"
            "permission: name='com.grafium.app.LEGACY'\n"
        )
        self.assertEqual(["android.permission.INTERNET"], parsed["uses"])
        self.assertEqual(
            ["com.grafium.app.PRIVATE", "com.grafium.app.LEGACY"],
            parsed["declares"],
        )

    def test_parses_explicit_manifest_security_flags_and_queries(self):
        parsed = AUDIT.parse_manifest(XMLTREE)
        self.assertFalse(parsed["debuggable"])
        self.assertFalse(parsed["usesCleartextTraffic"])
        self.assertFalse(parsed["allowBackup"])
        self.assertEqual("@0x7f120006", parsed["dataExtractionRules"])
        self.assertEqual("@0x7f120005", parsed["fullBackupContent"])
        self.assertEqual(["com.silentpulse.messenger"], parsed["queriedPackages"])
        self.assertEqual([], parsed["googlePlayServicesComponents"])

    def test_reports_google_play_services_manifest_components(self):
        parsed = AUDIT.parse_manifest(
            XMLTREE + """
          E: activity (line=20)
            A: http://schemas.android.com/apk/res/android:name(0x01010003)="com.google.android.gms.common.api.GoogleApiActivity"
"""
        )
        self.assertEqual(
            ["com.google.android.gms.common.api.GoogleApiActivity"],
            parsed["googlePlayServicesComponents"],
        )

    def test_parses_exported_component_names_and_protection(self):
        components = AUDIT.parse_components(COMPONENT_XMLTREE)
        self.assertEqual(
            {
                (
                    "activity",
                    "com.grafium.app.MainActivity",
                    True,
                    None,
                ),
                (
                    "service",
                    "com.grafium.app.ReaderVolumeService",
                    True,
                    "android.permission.BIND_ACCESSIBILITY_SERVICE",
                ),
                (
                    "receiver",
                    "com.grafium.app.AssistantReceiver",
                    True,
                    None,
                ),
                (
                    "provider",
                    "androidx.core.content.FileProvider",
                    False,
                    None,
                ),
            },
            {
                (
                    component["kind"],
                    component["name"],
                    component["exported"],
                    component["permission"],
                )
                for component in components
            },
        )

    def test_component_policy_reports_missing_and_unexpected_exports(self):
        actual = [
            {
                "kind": "activity",
                "name": "com.grafium.app.MainActivity",
                "exported": True,
                "permission": None,
            },
            {
                "kind": "receiver",
                "name": "com.attacker.Exposed",
                "exported": True,
                "permission": None,
            },
        ]
        expected = [
            {
                "kind": "activity",
                "name": "com.grafium.app.MainActivity",
                "permission": None,
            },
            {
                "kind": "receiver",
                "name": "com.grafium.app.AssistantReceiver",
                "permission": None,
            },
        ]
        problems = AUDIT.component_exposure_problems(actual, expected)
        self.assertEqual(2, len(problems))
        self.assertTrue(any("unexpected exported" in problem for problem in problems))
        self.assertTrue(any("missing expected" in problem for problem in problems))

    def test_permission_policy_reports_missing_and_unexpected_permissions(self):
        problems = AUDIT.permission_policy_problems(
            [
                "android.permission.INTERNET",
                "android.permission.UNKNOWN",
            ],
            [
                "android.permission.INTERNET",
                "android.permission.POST_NOTIFICATIONS",
            ],
        )
        self.assertEqual(2, len(problems))
        self.assertTrue(any("UNKNOWN" in problem for problem in problems))
        self.assertTrue(any("POST_NOTIFICATIONS" in problem for problem in problems))

    def test_unsigned_verifier_result_has_no_certificate(self):
        parsed = AUDIT.parse_signing(subprocess.CompletedProcess(
            ["apksigner"],
            1,
            "",
            "DOES NOT VERIFY\nERROR: Missing META-INF/MANIFEST.MF\n",
        ))
        self.assertEqual("unsigned", parsed["status"])
        self.assertFalse(parsed["verified"])
        self.assertEqual([], parsed["certificateSha256"])

    def test_verified_signer_and_certificate_are_retained(self):
        digest = "ab:" + ":".join(["cd"] * 31)
        parsed = AUDIT.parse_signing(subprocess.CompletedProcess(
            ["apksigner"],
            0,
            f"Verifies\nSigner #1 certificate SHA-256 digest: {digest}\n",
            "",
        ))
        self.assertEqual("verified", parsed["status"])
        self.assertTrue(parsed["verified"])
        self.assertEqual([digest], parsed["certificateSha256"])

    def test_zip_alignment_uses_a_supported_android_page_size(self):
        self.assertEqual(4, AUDIT.zipalign_page_size_kb(4096))
        self.assertEqual(16, AUDIT.zipalign_page_size_kb(16384))
        self.assertEqual(64, AUDIT.zipalign_page_size_kb(65536))
        with self.assertRaises(AUDIT.AuditError):
            AUDIT.zipalign_page_size_kb(8192)

    def test_zip_alignment_failure_is_reported_without_losing_output(self):
        parsed = AUDIT.parse_zip_alignment(
            subprocess.CompletedProcess(
                ["zipalign"],
                1,
                "",
                "lib/arm64-v8a/app.so: BAD - 4096\n",
            ),
            16384,
        )
        self.assertEqual(16384, parsed["requiredPageSizeBytes"])
        self.assertFalse(parsed["passed"])
        self.assertIn("BAD", parsed["error"])

    def test_zip_alignment_success_has_no_error(self):
        parsed = AUDIT.parse_zip_alignment(
            subprocess.CompletedProcess(
                ["zipalign"],
                0,
                "Verification successful\n",
                "",
            ),
            16384,
        )
        self.assertTrue(parsed["passed"])
        self.assertIsNone(parsed["error"])

    def test_detects_google_play_services_markers_in_dex_bytes(self):
        self.assertTrue(
            AUDIT.dex_has_google_play_services(
                b"\x00com/google/android/gms/location/FusedLocationProvider\x00"
            )
        )
        self.assertTrue(
            AUDIT.dex_has_google_play_services(
                b"\x00com.google.android.gms.common.GoogleApiAvailability\x00"
            )
        )
        self.assertFalse(
            AUDIT.dex_has_google_play_services(b"\x00com.grafium.app\x00")
        )

    def test_parses_elf64_load_segment_alignments(self):
        data = bytearray(64 + 56)
        data[:7] = b"\x7fELF\x02\x01\x01"
        struct.pack_into("<Q", data, 32, 64)
        struct.pack_into("<H", data, 54, 56)
        struct.pack_into("<H", data, 56, 1)
        struct.pack_into("<I", data, 64, 1)
        struct.pack_into("<Q", data, 64 + 48, 0x4000)

        parsed = AUDIT.parse_elf_load_alignments(bytes(data))
        self.assertEqual(64, parsed["classBits"])
        self.assertEqual("little", parsed["byteOrder"])
        self.assertEqual([0x4000], parsed["loadAlignments"])
        self.assertEqual(0x4000, parsed["minimumLoadAlignment"])

    def test_parses_elf32_big_endian_load_segment_alignment(self):
        data = bytearray(52 + 32)
        data[:7] = b"\x7fELF\x01\x02\x01"
        struct.pack_into(">I", data, 28, 52)
        struct.pack_into(">H", data, 42, 32)
        struct.pack_into(">H", data, 44, 1)
        struct.pack_into(">I", data, 52, 1)
        struct.pack_into(">I", data, 52 + 28, 0x1000)

        parsed = AUDIT.parse_elf_load_alignments(bytes(data))
        self.assertEqual(32, parsed["classBits"])
        self.assertEqual("big", parsed["byteOrder"])
        self.assertEqual([0x1000], parsed["loadAlignments"])

    def test_elf_alignment_policy_reports_each_non_16k_library(self):
        problems = AUDIT.elf_alignment_problems(
            [
                {
                    "path": "lib/arm64-v8a/libgrafium_lib.so",
                    "minimumLoadAlignment": 0x1000,
                },
                {
                    "path": "lib/arm64-v8a/libdependency.so",
                    "minimumLoadAlignment": 0x4000,
                },
            ],
            0x4000,
        )
        self.assertEqual(1, len(problems))
        self.assertIn("libgrafium_lib.so", problems[0])

    def test_license_bundle_matches_source_and_manifest_hashes(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source = root / "LICENSE"
            notice = root / "notice.txt"
            source.write_bytes(b"Grafium AGPL test license\n")
            notice.write_bytes(b"Native runtime notices\n")
            files = [
                {
                    "path": "assets/licenses/Grafium-AGPL-3.0.txt",
                    "source": "LICENSE",
                    "license": "AGPL-3.0-only",
                    "bytes": source.stat().st_size,
                    "sha256": hashlib.sha256(source.read_bytes()).hexdigest(),
                },
                {
                    "path": "assets/licenses/reader-runtime-notices.txt",
                    "source": "notice.txt",
                    "license": "multiple; see per-component notices",
                    "bytes": notice.stat().st_size,
                    "sha256": hashlib.sha256(notice.read_bytes()).hexdigest(),
                },
            ]
            manifest = {
                "schemaVersion": 1,
                "application": {
                    "name": "Grafium",
                    "source": "https://github.com/KonTy/grafium",
                    "license": "AGPL-3.0-only",
                },
                "files": files,
            }
            apk = root / "fixture.apk"
            with zipfile.ZipFile(apk, "w") as archive:
                archive.writestr(files[0]["path"], source.read_bytes())
                archive.writestr(files[1]["path"], notice.read_bytes())
                archive.writestr(
                    "assets/licenses/manifest.json",
                    json.dumps(manifest),
                )
            policy = {
                "license": {
                    "spdx": "AGPL-3.0-only",
                    "manifestAsset": "assets/licenses/manifest.json",
                    "requiredAssets": [
                        {
                            "path": files[0]["path"],
                            "source": files[0]["source"],
                            "license": files[0]["license"],
                        },
                        {
                            "path": files[1]["path"],
                            "source": files[1]["source"],
                            "license": files[1]["license"],
                        },
                    ],
                }
            }

            evidence, problems = AUDIT.inspect_license_bundle(
                apk,
                policy,
                root,
            )
            self.assertEqual([], problems)
            self.assertTrue(all(asset["sourceMatches"] for asset in evidence["assets"]))

    def test_license_bundle_rejects_source_content_drift(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source = root / "LICENSE"
            source.write_bytes(b"canonical\n")
            packaged = b"modified\n"
            manifest = {
                "schemaVersion": 1,
                "application": {
                    "source": "https://github.com/KonTy/grafium",
                    "license": "AGPL-3.0-only",
                },
                "files": [{
                    "path": "assets/licenses/Grafium-AGPL-3.0.txt",
                    "license": "AGPL-3.0-only",
                    "source": "LICENSE",
                    "bytes": len(packaged),
                    "sha256": hashlib.sha256(packaged).hexdigest(),
                }],
            }
            apk = root / "fixture.apk"
            with zipfile.ZipFile(apk, "w") as archive:
                archive.writestr(
                    "assets/licenses/Grafium-AGPL-3.0.txt",
                    packaged,
                )
                archive.writestr(
                    "assets/licenses/manifest.json",
                    json.dumps(manifest),
                )
            policy = {
                "license": {
                    "spdx": "AGPL-3.0-only",
                    "manifestAsset": "assets/licenses/manifest.json",
                    "requiredAssets": [{
                        "path": "assets/licenses/Grafium-AGPL-3.0.txt",
                        "source": "LICENSE",
                        "license": "AGPL-3.0-only",
                    }],
                }
            }

            _, problems = AUDIT.inspect_license_bundle(apk, policy, root)
            self.assertTrue(any("differs from LICENSE" in problem for problem in problems))

    def test_parses_build_tool_versions_from_repository_files(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "Cargo.lock").write_text(
                'version = 4\n\n'
                '[[package]]\nname = "tauri"\nversion = "2.11.5"\n\n'
                '[[package]]\nname = "tauri-build"\nversion = "2.6.3"\n\n'
                '[[package]]\nname = "jni"\nversion = "0.21.1"\n'
            )
            package_lock = root / "package-lock.json"
            package_lock.write_text(json.dumps({
                "packages": {
                    "node_modules/@tauri-apps/cli": {"version": "2.11.0"}
                }
            }))
            gradle = root / "build.gradle.kts"
            gradle.write_text(
                'classpath("com.android.tools.build:gradle:8.11.0")\n'
                'classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:1.9.25")\n'
            )
            wrapper = root / "gradle-wrapper.properties"
            wrapper.write_text(
                "distributionUrl=https\\://services.gradle.org/distributions/"
                "gradle-8.14.3-bin.zip\n"
            )

            self.assertEqual(
                {
                    "jni": ["0.21.1"],
                    "tauri": ["2.11.5"],
                    "tauri-build": ["2.6.3"],
                },
                AUDIT.parse_cargo_package_versions(
                    root / "Cargo.lock",
                    {"tauri", "tauri-build", "jni"},
                ),
            )
            self.assertEqual(
                "2.11.0",
                AUDIT.package_lock_version(package_lock, "@tauri-apps/cli"),
            )
            self.assertEqual(
                {
                    "androidGradlePlugin": "8.11.0",
                    "kotlinGradlePlugin": "1.9.25",
                },
                AUDIT.parse_gradle_build_versions(gradle),
            )
            self.assertEqual(
                "8.14.3",
                AUDIT.parse_gradle_wrapper_version(wrapper),
            )
            self.assertEqual(
                "2.11.1",
                AUDIT.parse_tauri_cli_version("tauri-cli 2.11.1\n"),
            )

    def test_source_tree_digest_includes_untracked_files(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            subprocess.run(["git", "init", "-q"], cwd=root, check=True)
            tracked = root / "tracked.txt"
            untracked = root / "untracked.txt"
            tracked.write_text("tracked\n")
            subprocess.run(["git", "add", "tracked.txt"], cwd=root, check=True)
            untracked.write_text("untracked\n")

            first = AUDIT.source_tree_evidence(root)
            self.assertEqual(2, first["fileCount"])
            untracked.write_text("changed\n")
            second = AUDIT.source_tree_evidence(root)
            self.assertNotEqual(first["sha256"], second["sha256"])
            self.assertEqual(2, second["fileCount"])

    def test_provenance_policy_rejects_unpinned_ndk_sdk_or_aar(self):
        provenance = {
            "ndk": {
                "revision": "28.2.13676358",
                "configured": False,
            },
            "sherpaOnnxAar": {
                "present": True,
                "sha256": "bad",
            },
            "lockfiles": [
                {"path": "Cargo.lock", "present": True},
                {"path": "ui/package-lock.json", "present": False},
            ],
            "sourceTree": {"sha256": "tree"},
            "tauriCli": {
                "locked": "2.11.1",
                "command": {
                    "output": "tauri-cli 2.11.0\n",
                },
            },
        }
        package = {"minSdk": 23, "targetSdk": 35, "compileSdk": 35}
        policy = {
            "provenance": {
                "ndkRevision": "27.0.12077973",
                "minSdk": 24,
                "targetSdk": 36,
                "compileSdk": 36,
                "tauriCliMustMatchLock": True,
                "sherpaAarSha256": "good",
                "requiredLockfiles": [
                    "Cargo.lock",
                    "ui/package-lock.json",
                ],
            }
        }
        problems = AUDIT.provenance_policy_problems(
            provenance,
            package,
            policy,
        )
        self.assertTrue(any("NDK revision" in problem for problem in problems))
        self.assertTrue(any("minSdk" in problem for problem in problems))
        self.assertTrue(any("targetSdk" in problem for problem in problems))
        self.assertTrue(any("compileSdk" in problem for problem in problems))
        self.assertTrue(any("sherpa AAR" in problem for problem in problems))
        self.assertTrue(any("package-lock.json" in problem for problem in problems))
        self.assertTrue(any("Tauri CLI" in problem for problem in problems))

    def test_ndk_provenance_prefers_explicit_ndk_home(self):
        with tempfile.TemporaryDirectory() as temp:
            ndk = Path(temp)
            (ndk / "source.properties").write_text(
                "Pkg.Revision = 27.0.12077973\n"
            )
            previous = os.environ.get("NDK_HOME")
            os.environ["NDK_HOME"] = str(ndk)
            try:
                evidence = AUDIT.ndk_evidence()
            finally:
                if previous is None:
                    del os.environ["NDK_HOME"]
                else:
                    os.environ["NDK_HOME"] = previous
            self.assertEqual("27.0.12077973", evidence["revision"])
            self.assertTrue(evidence["configured"])

    def test_provenance_policy_requires_source_epoch_to_match_commit(self):
        provenance = {
            "ndk": {
                "revision": "27.0.12077973",
                "configured": True,
            },
            "sherpaOnnxAar": {
                "present": True,
                "sha256": "633c24321e06b1fe79feafa03ea16cbc0f8a286641e2da3559bac91bdb13bd96",
            },
            "lockfiles": [
                {"path": "Cargo.lock", "present": True},
                {"path": "ui/package-lock.json", "present": True},
            ],
            "sourceTree": {"sha256": "tree"},
            "sourceDateEpoch": "1790000000",
            "commitEpoch": 1790000000,
            "tauriCli": {
                "locked": "2.11.1",
                "command": {"output": "tauri-cli 2.11.1"},
            },
            "gitDirty": True,
            "buildReceipt": {
                "present": True,
                "receipt": {
                    "schemaVersion": 1,
                    "gitSha": "179abcd",
                    "gitDirty": True,
                    "sourceDateEpoch": 1790000000,
                    "buildTime": AUDIT.source_epoch_time(1790000000),
                },
            },
            "commitSha": "179abcd",
        }
        package = {"minSdk": 24, "targetSdk": 36, "compileSdk": 36}
        policy = {
            "provenance": {
                "ndkRevision": "27.0.12077973",
                "minSdk": 24,
                "targetSdk": 36,
                "compileSdk": 36,
                "sourceDateEpochRequired": True,
                "buildReceiptAsset": "assets/build-receipt.json",
                "tauriCliMustMatchLock": True,
                "sherpaAarSha256": "633c24321e06b1fe79feafa03ea16cbc0f8a286641e2da3559bac91bdb13bd96",
                "requiredLockfiles": [
                    "Cargo.lock",
                    "ui/package-lock.json",
                ],
            }
        }
        self.assertEqual(
            [],
            AUDIT.provenance_policy_problems(provenance, package, policy),
        )
        mismatched = {
            **provenance,
            "sourceDateEpoch": "1790000001",
        }
        problems = AUDIT.provenance_policy_problems(
            mismatched,
            package,
            policy,
        )
        self.assertTrue(
            any("does not match commit epoch" in problem for problem in problems)
        )

    def test_build_receipt_requires_matching_epoch_sha_and_dirty_flag(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            apk = root / "fixture.apk"
            receipt = {
                "schemaVersion": 1,
                "gitSha": "179abcd",
                "gitDirty": True,
                "sourceDateEpoch": 1790000000,
                "buildTime": AUDIT.source_epoch_time(1790000000),
            }
            with zipfile.ZipFile(apk, "w") as archive:
                archive.writestr(
                    "assets/build-receipt.json",
                    json.dumps(receipt),
                )
            evidence = AUDIT.inspect_build_receipt(
                apk,
                "assets/build-receipt.json",
            )
            self.assertTrue(evidence["present"])
            self.assertEqual(receipt, evidence["receipt"])


if __name__ == "__main__":
    unittest.main()
