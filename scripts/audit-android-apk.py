#!/usr/bin/env python3
"""Produce deterministic package evidence for a Grafium Android APK.

The audit is host-only. It never signs, installs, or launches the APK.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import zipfile
from datetime import datetime, timezone

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_POLICY = ROOT / "ui/src-tauri/android/package-policy.json"
PACKAGE_PATTERN = re.compile(
    r"^package: name='(?P<name>[^']+)' versionCode='(?P<code>[^']+)' "
    r"versionName='(?P<version>[^']+)'"
    r".*compileSdkVersion='(?P<compile_sdk>[^']+)'",
    re.MULTILINE,
)
CERTIFICATE_PATTERN = re.compile(
    r"(?:Signer #\d+ certificate SHA-256 digest|certificate SHA-256 digest):\s*([0-9a-fA-F:]+)"
)
GOOGLE_COMPONENT_PATTERN = re.compile(
    r'"(com\.google\.android\.gms\.[A-Za-z0-9_.]+)"'
)
GOOGLE_PLAY_DEX_MARKERS = (
    b"com/google/android/gms",
    b"com.google.android.gms",
)
COMPONENT_KINDS = ("activity", "activity-alias", "service", "receiver", "provider")


class AuditError(RuntimeError):
    pass


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("apk", type=Path, help="APK to inspect")
    parser.add_argument("--output", type=Path, help="JSON output path (stdout when omitted)")
    parser.add_argument("--aapt2", type=Path, help="path to aapt2")
    parser.add_argument("--apksigner", type=Path, help="path to apksigner")
    parser.add_argument("--zipalign", type=Path, help="path to zipalign")
    parser.add_argument("--policy", type=Path, default=DEFAULT_POLICY,
                        help=f"policy JSON to include (default: {DEFAULT_POLICY})")
    parser.add_argument("--expect-package", help="fail when the package ID differs")
    parser.add_argument("--expect-abi", action="append", default=[],
                        help="required exact ABI; repeat for multiple ABIs")
    parser.add_argument("--require-signed", action="store_true",
                        help="fail unless apksigner verifies the APK")
    return parser.parse_args()


def tool_version(path: Path) -> tuple[int, ...]:
    values = re.findall(r"\d+", path.parent.name)
    return tuple(int(value) for value in values) if values else (0,)


def resolve_tool(name: str, explicit: Path | None) -> Path:
    if explicit is not None:
        resolved = explicit.expanduser().resolve()
        if resolved.is_file():
            return resolved
        raise AuditError(f"{name} does not exist: {resolved}")

    candidates: list[Path] = []
    for variable in ("ANDROID_HOME", "ANDROID_SDK_ROOT"):
        value = os.environ.get(variable)
        if value:
            candidates.append(Path(value))
    candidates.append(Path.home() / "Android/Sdk")
    for sdk in candidates:
        tools = [
            path
            for path in (sdk / "build-tools").glob(f"*/{name}")
            if path.is_file()
        ]
        if tools:
            return max(tools, key=tool_version).resolve()
    found = shutil.which(name)
    if found:
        return Path(found).resolve()
    raise AuditError(
        f"{name} was not found; set ANDROID_HOME or pass --{name}"
    )


def run(command: list[str], *, check: bool = True) -> subprocess.CompletedProcess[str]:
    result = subprocess.run(command, capture_output=True, text=True)
    if check and result.returncode != 0:
        detail = result.stderr.strip() or result.stdout.strip()
        raise AuditError(f"{command[0]} failed: {detail}")
    return result


def hash_file(path: Path, algorithm: str) -> str:
    digest = hashlib.new(algorithm)
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def parse_badging(text: str) -> dict:
    match = PACKAGE_PATTERN.search(text)
    if match is None:
        raise AuditError("aapt2 badging did not report package identity")

    min_match = re.search(r"^minSdkVersion:'([^']+)'", text, re.MULTILINE)
    target_match = re.search(r"^targetSdkVersion:'([^']+)'", text, re.MULTILINE)
    if min_match is None or target_match is None:
        raise AuditError("aapt2 badging did not report min/target SDK versions")

    version_code = match.group("code")
    if not version_code.isdigit():
        raise AuditError(f"invalid Android versionCode: {version_code}")

    native_match = re.search(r"^native-code:(.*)$", text, re.MULTILINE)
    native_abis = (
        re.findall(r"'([^']+)'", native_match.group(1))
        if native_match is not None
        else []
    )
    label_match = re.search(r"^application-label:'(.*)'$", text, re.MULTILINE)
    return {
        "applicationId": match.group("name"),
        "versionCode": int(version_code),
        "versionName": match.group("version"),
        "compileSdk": int(match.group("compile_sdk")),
        "minSdk": int(min_match.group(1)),
        "targetSdk": int(target_match.group(1)),
        "applicationLabel": label_match.group(1) if label_match else None,
        "badgingAbis": native_abis,
    }


def parse_permissions(text: str) -> dict:
    permissions: list[str] = []
    declared: list[str] = []
    for line in text.splitlines():
        requested = re.fullmatch(r"uses-permission: name='([^']+)'", line.strip())
        if requested:
            permissions.append(requested.group(1))
            continue
        if line.startswith("permission: "):
            value = line.removeprefix("permission: ").strip()
            if value.startswith("name='") and value.endswith("'"):
                value = value[len("name='"):-1]
            declared.append(value)
    return {
        "uses": permissions,
        "declares": declared,
    }


def parse_manifest(text: str) -> dict:
    def attribute(name: str) -> str | None:
        match = re.search(
            rf"/android:{re.escape(name)}\([^)]+\)=(true|false)(?:\s|$)",
            text,
        )
        return match.group(1) if match else None

    debuggable = attribute("debuggable")
    cleartext = attribute("usesCleartextTraffic")
    allow_backup = attribute("allowBackup")
    extraction_match = re.search(
        r"/android:dataExtractionRules\([^)]+\)=(@[^\s]+)",
        text,
    )
    data_extraction_rules = (
        extraction_match.group(1) if extraction_match is not None else None
    )
    full_backup_match = re.search(
        r"/android:fullBackupContent\([^)]+\)=(@[^\s]+)",
        text,
    )
    full_backup_content = (
        full_backup_match.group(1) if full_backup_match is not None else None
    )
    package_queries = re.findall(
        r'E: package \(line=.*?\)\s+.*?/android:name[^=]*="([^"]+)"',
        text,
        re.DOTALL,
    )
    return {
        "debuggable": debuggable == "true",
        "debuggableExplicit": debuggable,
        "usesCleartextTraffic": cleartext == "true" if cleartext is not None else None,
        "allowBackup": allow_backup == "true" if allow_backup is not None else None,
        "dataExtractionRules": data_extraction_rules,
        "fullBackupContent": full_backup_content,
        "queriedPackages": package_queries,
        "googlePlayServicesComponents": sorted(
            set(GOOGLE_COMPONENT_PATTERN.findall(text))
        ),
        "components": parse_components(text),
    }


def parse_components(text: str) -> list[dict]:
    components = []
    current = None
    current_indent = 0
    component_pattern = re.compile(
        r"^(?P<indent>\s*)E: (?P<kind>"
        + "|".join(COMPONENT_KINDS)
        + r") \(line=.*?\)\s*$"
    )
    for line in text.splitlines():
        component_match = component_pattern.match(line)
        if component_match:
            if current is not None:
                components.append(current)
            current = {
                "kind": component_match.group("kind"),
                "name": None,
                "exported": None,
                "permission": None,
            }
            current_indent = len(component_match.group("indent"))
            continue
        if current is None:
            continue
        indent = len(line) - len(line.lstrip())
        stripped = line.strip()
        if stripped and not stripped.startswith(("A:", "E:")) and indent <= current_indent:
            components.append(current)
            current = None
            continue
        if not stripped.startswith("A:") or indent != current_indent + 2:
            continue
        name = re.search(
            r'/android:name\([^)]+\)="([^"]*)"',
            stripped,
        )
        exported = re.search(
            r'/android:exported\([^)]+\)=(true|false)',
            stripped,
        )
        permission = re.search(
            r'/android:permission\([^)]+\)="([^"]*)"',
            stripped,
        )
        if name and current["name"] is None:
            current["name"] = name.group(1)
        elif exported:
            current["exported"] = exported.group(1) == "true"
        elif permission:
            current["permission"] = permission.group(1)
    if current is not None:
        components.append(current)
    return sorted(
        components,
        key=lambda component: (
            component["kind"],
            component["name"] or "",
        ),
    )


def parse_signing(result: subprocess.CompletedProcess[str]) -> dict:
    output = (result.stdout + "\n" + result.stderr).strip()
    certificates = sorted(
        set(digest.lower() for digest in CERTIFICATE_PATTERN.findall(output))
    )
    verified = result.returncode == 0
    if verified:
        status = "verified"
        error = None
    elif "Missing META-INF/MANIFEST.MF" in output:
        status = "unsigned"
        error = "Missing META-INF/MANIFEST.MF"
    else:
        status = "invalid"
        error = output or f"apksigner exited {result.returncode}"
    return {
        "status": status,
        "verified": verified,
        "certificateSha256": certificates,
        "error": error,
    }


def zipalign_page_size_kb(alignment_bytes: int) -> int:
    supported = {4 * 1024: 4, 16 * 1024: 16, 64 * 1024: 64}
    if alignment_bytes not in supported:
        raise AuditError(
            "minimumZipAlignmentBytes must be 4096, 16384, or 65536"
        )
    return supported[alignment_bytes]


def parse_zip_alignment(
    result: subprocess.CompletedProcess[str],
    required_bytes: int
) -> dict:
    output = (result.stdout + "\n" + result.stderr).strip()
    return {
        "requiredPageSizeBytes": required_bytes,
        "passed": result.returncode == 0,
        "error": None if result.returncode == 0 else (
            output or f"zipalign exited {result.returncode}"
        ),
    }


def dex_has_google_play_services(data: bytes) -> bool:
    return any(marker in data for marker in GOOGLE_PLAY_DEX_MARKERS)


def parse_elf_load_alignments(data: bytes) -> dict:
    if len(data) < 16 or data[:4] != b"\x7fELF":
        raise AuditError("native library is not a valid ELF file")
    elf_class = data[4]
    encoding = data[5]
    if elf_class not in (1, 2) or encoding not in (1, 2):
        raise AuditError("native library has an unsupported ELF class or encoding")
    endian = "<" if encoding == 1 else ">"
    if elf_class == 1:
        header_size = 52
        phoff_offset, phoff_format = 28, "I"
        phentsize_offset, phnum_offset = 42, 44
        program_header_size = 32
        align_offset = 28
        align_format = "I"
        class_bits = 32
    else:
        header_size = 64
        phoff_offset, phoff_format = 32, "Q"
        phentsize_offset, phnum_offset = 54, 56
        program_header_size = 56
        align_offset = 48
        align_format = "Q"
        class_bits = 64
    if len(data) < header_size:
        raise AuditError("native library has a truncated ELF header")
    phoff = struct.unpack_from(endian + phoff_format, data, phoff_offset)[0]
    phentsize = struct.unpack_from(endian + "H", data, phentsize_offset)[0]
    phnum = struct.unpack_from(endian + "H", data, phnum_offset)[0]
    if phnum == 0xffff:
        raise AuditError("extended ELF program-header counts are unsupported")
    if phentsize < program_header_size:
        raise AuditError(
            f"ELF program-header size {phentsize} is smaller than expected "
            f"{program_header_size}"
        )
    if phnum == 0:
        raise AuditError("ELF has no program headers")
    alignments = []
    for index in range(phnum):
        offset = phoff + index * phentsize
        if offset + program_header_size > len(data):
            raise AuditError("ELF program-header table is truncated")
        header_type = struct.unpack_from(endian + "I", data, offset)[0]
        if header_type == 1:  # PT_LOAD
            alignments.append(
                struct.unpack_from(endian + align_format, data, offset + align_offset)[0]
            )
    if not alignments:
        raise AuditError("ELF has no PT_LOAD segments")
    return {
        "classBits": class_bits,
        "byteOrder": "little" if encoding == 1 else "big",
        "loadAlignments": alignments,
        "minimumLoadAlignment": min(alignments),
    }


def elf_alignment_problems(segments: list[dict], minimum: int) -> list[str]:
    if minimum <= 0:
        raise AuditError("minimum ELF PT_LOAD alignment must be positive")
    return [
        f"{elf['path']} PT_LOAD alignment "
        f"0x{elf['minimumLoadAlignment']:x} is below required 0x{minimum:x}"
        for elf in segments
        if elf["minimumLoadAlignment"] < minimum
    ]


def exported_component_key(component: dict) -> tuple[str, str, str | None]:
    name = component.get("name")
    kind = component.get("kind")
    if not isinstance(kind, str) or not isinstance(name, str):
        raise AuditError("component inventory contains a missing kind or name")
    permission = component.get("permission")
    if permission is not None and not isinstance(permission, str):
        raise AuditError("component permission must be a string or null")
    return kind, name, permission


def component_exposure_problems(
    actual_components: list[dict],
    allowlist: list[dict],
) -> list[str]:
    if not isinstance(allowlist, list):
        raise AuditError("components.exportedAllowlist must be an array")
    expected = {exported_component_key(component) for component in allowlist}
    actual = {
        exported_component_key(component)
        for component in actual_components
        if component.get("exported") is True
    }
    problems = []
    for kind, name, permission in sorted(actual - expected):
        protection = permission if permission is not None else "no manifest permission"
        problems.append(
            f"unexpected exported component {kind} {name} ({protection})"
        )
    for kind, name, permission in sorted(expected - actual):
        protection = permission if permission is not None else "no manifest permission"
        problems.append(
            f"missing expected exported component {kind} {name} ({protection})"
        )
    return problems


def permission_policy_problems(actual: list[str], allowlist: list) -> list[str]:
    if not isinstance(allowlist, list) or not all(
        isinstance(permission, str) for permission in allowlist
    ):
        raise AuditError("permissions.usesAllowlist must be an array of strings")
    actual_set = set(actual)
    expected_set = set(allowlist)
    problems = [
        f"unexpected uses-permission {permission}"
        for permission in sorted(actual_set - expected_set)
    ]
    problems.extend(
        f"missing expected uses-permission {permission}"
        for permission in sorted(expected_set - actual_set)
    )
    return problems


def inspect_zip(path: Path) -> dict:
    with zipfile.ZipFile(path) as archive:
        bad_member = archive.testzip()
        members = archive.namelist()
        google_play_dex = [
            name for name in members
            if re.fullmatch(r"classes\d*\.dex", name)
            and dex_has_google_play_services(archive.read(name))
        ]
    native = sorted(
        name for name in members
        if name.startswith("lib/") and name.endswith(".so")
    )
    abis = sorted({name.split("/", 2)[1] for name in native})
    with zipfile.ZipFile(path) as archive:
        elf_load_segments = [
            {
                "path": name,
                **parse_elf_load_alignments(archive.read(name)),
            }
            for name in native
        ]
    return {
        "zipIntegrity": "valid" if bad_member is None else f"corrupt: {bad_member}",
        "nativeLibraries": native,
        "zipAbis": abis,
        "googlePlayServicesDex": google_play_dex,
        "elfLoadSegments": elf_load_segments,
    }


def inspect_license_bundle(
    apk: Path,
    policy: dict,
    source_root: Path,
) -> tuple[dict, list[str]]:
    license_policy = policy.get("license", {})
    manifest_path = license_policy.get("manifestAsset")
    required_assets = license_policy.get("requiredAssets", [])
    if manifest_path is None and not required_assets:
        return {"manifestPath": None, "manifest": None, "assets": []}, []
    if not isinstance(manifest_path, str) or not isinstance(required_assets, list):
        raise AuditError("license policy must define manifestAsset and requiredAssets")

    with zipfile.ZipFile(apk) as archive:
        names = set(archive.namelist())
        if manifest_path not in names:
            return {
                "manifestPath": manifest_path,
                "manifest": None,
                "assets": [],
            }, [f"missing required license manifest {manifest_path}"]
        try:
            manifest = json.loads(
                archive.read(manifest_path).decode("utf-8")
            )
        except (UnicodeDecodeError, json.JSONDecodeError) as error:
            raise AuditError(
                f"license manifest {manifest_path} is not valid UTF-8 JSON: {error}"
            ) from error
        if not isinstance(manifest, dict):
            raise AuditError(f"license manifest {manifest_path} must be an object")
        application = manifest.get("application")
        if not isinstance(application, dict):
            raise AuditError(
                f"license manifest {manifest_path} application must be an object"
            )
        manifest_files = manifest.get("files")
        if not isinstance(manifest_files, list):
            raise AuditError(
                f"license manifest {manifest_path} files must be an array"
            )
        declared_files = {
            entry.get("path"): entry
            for entry in manifest_files
            if isinstance(entry, dict) and isinstance(entry.get("path"), str)
        }
        evidence = []
        for required in required_assets:
            if not isinstance(required, dict):
                raise AuditError("license requiredAssets entries must be objects")
            asset_path = required.get("path")
            source_path = required.get("source")
            expected_license = required.get("license")
            if not isinstance(asset_path, str) or not isinstance(source_path, str):
                raise AuditError("license asset path and source must be strings")
            if asset_path not in names:
                evidence.append({
                    "path": asset_path,
                    "present": False,
                    "source": source_path,
                })
                continue
            content = archive.read(asset_path)
            digest = hash_file_content(content, "sha256")
            source_file = source_root / source_path
            if not source_file.is_file():
                raise AuditError(
                    f"license source file does not exist: {source_file}"
                )
            source_content = source_file.read_bytes()
            declared = declared_files.get(asset_path)
            evidence.append({
                "path": asset_path,
                "present": True,
                "bytes": len(content),
                "sha256": digest,
                "source": source_path,
                "sourceMatches": content == source_content,
                "declaredBytes": declared.get("bytes") if declared else None,
                "declaredSha256": declared.get("sha256") if declared else None,
                "declaredLicense": declared.get("license") if declared else None,
                "expectedLicense": expected_license,
            })

    problems = []
    expected_spdx = license_policy.get("spdx")
    if manifest.get("schemaVersion") != 1:
        problems.append("license manifest schemaVersion is not 1")
    if application.get("license") != expected_spdx:
        problems.append(
            f"license manifest declares {application.get('license')!r}, "
            f"expected {expected_spdx!r}"
        )
    if application.get("source") != "https://github.com/KonTy/grafium":
        problems.append("license manifest source repository is incorrect")
    for asset in evidence:
        if not asset["present"]:
            problems.append(f"missing required license asset {asset['path']}")
            continue
        if not asset["sourceMatches"]:
            problems.append(
                f"license asset {asset['path']} differs from {asset['source']}"
            )
        if asset["declaredBytes"] != asset["bytes"]:
            problems.append(
                f"license manifest byte count differs for {asset['path']}"
            )
        if asset["declaredSha256"] != asset["sha256"]:
            problems.append(
                f"license manifest SHA-256 differs for {asset['path']}"
            )
        if asset["declaredLicense"] != asset["expectedLicense"]:
            problems.append(
                f"license manifest license differs for {asset['path']}"
            )
    return {
        "manifestPath": manifest_path,
        "manifest": manifest,
        "assets": evidence,
    }, problems


def hash_file_content(content: bytes, algorithm: str) -> str:
    digest = hashlib.new(algorithm)
    digest.update(content)
    return digest.hexdigest()


def source_identity(root: Path) -> dict:
    commit = run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=False,
    ).stdout.strip()
    branch = run(
        ["git", "-C", str(root), "branch", "--show-current"],
        check=False,
    ).stdout.strip()
    status = run(
        ["git", "-C", str(root), "status", "--porcelain"],
        check=False,
    ).stdout.strip()
    return {
        "commit": commit or None,
        "branch": branch or None,
        "worktreeDirty": bool(status),
    }


def git_commit_epoch(root: Path) -> int | None:
    result = run(
        ["git", "-C", str(root), "show", "-s", "--format=%ct", "HEAD"],
        check=False,
    )
    value = result.stdout.strip()
    if result.returncode != 0 or not value.isdigit():
        return None
    return int(value)


def git_short_sha(root: Path) -> str | None:
    result = run(
        ["git", "-C", str(root), "rev-parse", "--short=7", "HEAD"],
        check=False,
    )
    value = result.stdout.strip()
    return value if result.returncode == 0 and value else None


def git_tracked_dirty(root: Path) -> bool | None:
    result = run(
        [
            "git", "-C", str(root), "status", "--porcelain",
            "--untracked-files=no",
        ],
        check=False,
    )
    if result.returncode != 0:
        return None
    return bool(result.stdout.strip())


def source_epoch_time(epoch: int) -> str:
    return datetime.fromtimestamp(epoch, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def inspect_build_receipt(apk: Path, asset_path: str) -> dict:
    with zipfile.ZipFile(apk) as archive:
        names = set(archive.namelist())
        if asset_path not in names:
            return {
                "path": asset_path,
                "present": False,
                "receipt": None,
            }
        try:
            receipt = json.loads(archive.read(asset_path).decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as error:
            raise AuditError(
                f"build receipt {asset_path} is not valid UTF-8 JSON: {error}"
            ) from error
        if not isinstance(receipt, dict):
            raise AuditError(f"build receipt {asset_path} must be an object")
    return {
        "path": asset_path,
        "present": True,
        "receipt": receipt,
    }


def command_evidence(command: list[str]) -> dict:
    executable = shutil.which(command[0])
    if executable is None:
        return {
            "command": command,
            "path": None,
            "exitCode": None,
            "output": None,
        }
    resolved_command = [executable, *command[1:]]
    result = run(resolved_command, check=False)
    output = (result.stdout + "\n" + result.stderr).strip()
    return {
        "command": command,
        "path": str(Path(executable).resolve()),
        "exitCode": result.returncode,
        "output": output or None,
    }


def source_tree_evidence(root: Path) -> dict:
    listing = run(
        [
            "git", "-C", str(root), "ls-files",
            "--cached", "--others", "--exclude-standard", "-z",
        ],
        check=False,
    )
    if listing.returncode != 0:
        return {
            "sha256": None,
            "fileCount": 0,
            "error": listing.stderr.strip() or "git ls-files failed",
        }
    paths = sorted(
        {path for path in listing.stdout.split("\0") if path},
        key=lambda path: path.encode("utf-8", errors="surrogateescape"),
    )
    digest = hashlib.sha256()
    files = 0
    for relative in paths:
        path = root / relative
        if path.is_symlink():
            content = os.fsencode(os.readlink(path))
            file_type = b"L"
        elif path.is_file():
            content = path.read_bytes()
            file_type = b"F"
        else:
            continue
        encoded_path = os.fsencode(relative)
        digest.update(file_type)
        digest.update(len(encoded_path).to_bytes(8, "little"))
        digest.update(encoded_path)
        digest.update(len(content).to_bytes(8, "little"))
        digest.update(content)
        files += 1
    return {
        "sha256": digest.hexdigest(),
        "fileCount": files,
        "untrackedIncluded": True,
        "error": None,
    }


def file_digest_evidence(root: Path, relative: str) -> dict:
    path = root / relative
    if not path.is_file():
        return {
            "path": relative,
            "present": False,
            "bytes": None,
            "sha256": None,
        }
    return {
        "path": relative,
        "present": True,
        "bytes": path.stat().st_size,
        "sha256": hash_file(path, "sha256"),
    }


def parse_properties(path: Path) -> dict:
    properties = {}
    if not path.is_file():
        return properties
    for line in path.read_text(encoding="utf-8").splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith(("#", "!")) or "=" not in stripped:
            continue
        key, value = stripped.split("=", 1)
        properties[key.strip()] = value.strip()
    return properties


def parse_cargo_package_versions(path: Path, names: set[str]) -> dict[str, list[str]]:
    if not path.is_file():
        return {name: [] for name in names}
    versions = {name: set() for name in names}
    content = path.read_text(encoding="utf-8")
    for block in re.split(r"(?m)^\[\[package\]\]\s*$", content)[1:]:
        name_match = re.search(r'(?m)^name = "([^"]+)"\s*$', block)
        version_match = re.search(r'(?m)^version = "([^"]+)"\s*$', block)
        if name_match is None or version_match is None:
            continue
        name, version = name_match.group(1), version_match.group(1)
        if name in versions:
            versions[name].add(version)
    return {name: sorted(found) for name, found in versions.items()}


def parse_gradle_build_versions(path: Path) -> dict[str, str | None]:
    if not path.is_file():
        return {
            "androidGradlePlugin": None,
            "kotlinGradlePlugin": None,
        }
    content = path.read_text(encoding="utf-8")
    agp = re.search(
        r'com\.android\.tools\.build:gradle:([^"]+)',
        content,
    )
    kotlin = re.search(
        r'org\.jetbrains\.kotlin:kotlin-gradle-plugin:([^"]+)',
        content,
    )
    return {
        "androidGradlePlugin": agp.group(1) if agp else None,
        "kotlinGradlePlugin": kotlin.group(1) if kotlin else None,
    }


def parse_gradle_wrapper_version(path: Path) -> str | None:
    distribution = parse_properties(path).get("distributionUrl", "")
    match = re.search(r"gradle-([0-9.]+)-(?:bin|all)\.zip", distribution)
    return match.group(1) if match else None


def package_lock_version(path: Path, package: str) -> str | None:
    if not path.is_file():
        return None
    try:
        lock = json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as error:
        raise AuditError(f"npm lockfile is not valid JSON: {path}: {error}") from error
    entry = lock.get("packages", {}).get(f"node_modules/{package}", {})
    version = entry.get("version")
    return version if isinstance(version, str) else None


def parse_tauri_cli_version(output: str | None) -> str | None:
    if output is None:
        return None
    match = re.search(r"tauri-cli\s+(\S+)", output)
    return match.group(1) if match else None


def ndk_evidence() -> dict:
    configured = os.environ.get("NDK_HOME")
    if configured:
        candidate = Path(configured)
        revision = parse_properties(candidate / "source.properties").get(
            "Pkg.Revision"
        )
        return {
            "revision": revision,
            "path": str(candidate.resolve()) if candidate.exists() else None,
            "configured": True,
        }
    candidates = []
    for variable in ("ANDROID_HOME", "ANDROID_SDK_ROOT"):
        sdk = os.environ.get(variable)
        if sdk:
            candidates.extend(sorted((Path(sdk) / "ndk").glob("*")))
    candidates.extend(
        sorted((Path.home() / "Android/Sdk/ndk").glob("*"))
    )
    for candidate in reversed(candidates):
        properties = parse_properties(candidate / "source.properties")
        revision = properties.get("Pkg.Revision")
        if revision:
            return {
                "revision": revision,
                "path": str(candidate.resolve()),
                "configured": False,
            }
    return {
        "revision": None,
        "path": None,
        "configured": False,
    }


def sherpa_aar_evidence(root: Path) -> dict:
    legacy = "ui/src-tauri/gen/android/app/libs/sherpa-onnx-1.13.8.aar"
    if (root / legacy).is_file():
        return file_digest_evidence(root, legacy)
    gradle_home = Path(os.environ.get("GRADLE_USER_HOME", str(Path.home() / ".gradle")))
    dependency = (
        gradle_home / "caches/modules-2/files-2.1"
        / "com.github.k2-fsa.sherpa-onnx/sherpa-onnx/v1.13.8"
    )
    candidates = sorted(dependency.glob("*/sherpa-onnx-v1.13.8.aar"))
    if not candidates:
        return file_digest_evidence(root, legacy)
    digests = {hash_file(path, "sha256") for path in candidates}
    if len(digests) != 1:
        raise AuditError("conflicting sherpa-onnx v1.13.8 AARs in the Gradle cache")
    return file_digest_evidence(root, str(candidates[0].resolve()))


def build_provenance(
    root: Path,
    aapt2: Path,
    apksigner: Path,
    zipalign: Path | None,
) -> dict:
    generated = root / "ui/src-tauri/gen/android"
    gradle_root = generated / "gradle/wrapper/gradle-wrapper.properties"
    cargo_versions = parse_cargo_package_versions(
        root / "Cargo.lock",
        {"tauri", "tauri-build", "jni"},
    )
    return {
        "sourceTree": source_tree_evidence(root),
        "sourceDateEpoch": os.environ.get("SOURCE_DATE_EPOCH"),
        "commitEpoch": git_commit_epoch(root),
        "commitSha": git_short_sha(root),
        "gitDirty": git_tracked_dirty(root),
        "lockfiles": [
            file_digest_evidence(root, "Cargo.lock"),
            file_digest_evidence(root, "ui/package-lock.json"),
        ],
        "commands": {
            "rustc": command_evidence(["rustc", "-Vv"]),
            "cargo": command_evidence(["cargo", "--version"]),
            "node": command_evidence(["node", "--version"]),
            "npm": command_evidence(["npm", "--version"]),
            "java": command_evidence(["java", "-version"]),
            "python": command_evidence([sys.executable, "--version"]),
        },
        "rustCrates": cargo_versions,
        "tauriCli": {
            "locked": package_lock_version(
                root / "ui/package-lock.json",
                "@tauri-apps/cli",
            ),
            "command": command_evidence(
                [str(root / "ui/node_modules/.bin/tauri"), "--version"]
            ),
        },
        "gradle": {
            "wrapper": parse_gradle_wrapper_version(gradle_root),
            **parse_gradle_build_versions(generated / "build.gradle.kts"),
        },
        "ndk": ndk_evidence(),
        "androidBuildTools": {
            "revision": aapt2.parent.name,
            "aapt2": str(aapt2),
            "apksigner": str(apksigner),
            "zipalign": str(zipalign) if zipalign else None,
        },
        "sherpaOnnxAar": sherpa_aar_evidence(root),
        "sdkDependencies": file_digest_evidence(
            root,
            (
                "ui/src-tauri/gen/android/app/build/outputs/"
                "sdk-dependencies/universalRelease/sdkDependencies.txt"
            ),
        ),
    }


def provenance_policy_problems(
    provenance: dict,
    package: dict,
    policy: dict,
) -> list[str]:
    expected = policy.get("provenance", {})
    problems = []
    if expected.get("sourceDateEpochRequired") is True:
        source_epoch = provenance.get("sourceDateEpoch")
        commit_epoch = provenance.get("commitEpoch")
        if (
            not isinstance(source_epoch, str)
            or not source_epoch.isdigit()
        ):
            problems.append("SOURCE_DATE_EPOCH is not an available non-negative integer")
        elif commit_epoch is None or int(source_epoch) != commit_epoch:
            problems.append(
                f"SOURCE_DATE_EPOCH {source_epoch!r} does not match "
                f"commit epoch {commit_epoch!r}"
            )
    receipt_asset = expected.get("buildReceiptAsset")
    receipt_evidence = provenance.get("buildReceipt")
    if receipt_asset:
        if not receipt_evidence or not receipt_evidence.get("present"):
            problems.append(f"missing Android build receipt {receipt_asset}")
        else:
            receipt = receipt_evidence.get("receipt") or {}
            if receipt.get("schemaVersion") != 1:
                problems.append("Android build receipt schemaVersion is not 1")
            if receipt.get("sourceDateEpoch") != commit_epoch:
                problems.append(
                    f"build receipt sourceDateEpoch "
                    f"{receipt.get('sourceDateEpoch')!r} does not match "
                    f"commit epoch {commit_epoch!r}"
                )
            if receipt.get("buildTime") != (
                source_epoch_time(commit_epoch) if commit_epoch is not None else None
            ):
                problems.append(
                    f"build receipt time {receipt.get('buildTime')!r} "
                    f"does not match commit epoch {commit_epoch!r}"
                )
            if receipt.get("gitSha") != provenance.get("commitSha"):
                problems.append(
                    f"build receipt Git SHA {receipt.get('gitSha')!r} "
                    f"does not match source SHA {provenance.get('commitSha')!r}"
                )
            if receipt.get("gitDirty") != provenance.get("gitDirty"):
                problems.append(
                    f"build receipt dirty flag {receipt.get('gitDirty')!r} "
                    f"does not match source dirty flag "
                    f"{provenance.get('gitDirty')!r}"
                )
    required_ndk = expected.get("ndkRevision")
    actual_ndk = provenance["ndk"].get("revision")
    if required_ndk and (
        actual_ndk != required_ndk or not provenance["ndk"].get("configured")
    ):
        problems.append(
            f"NDK revision {actual_ndk!r} is not an explicitly configured "
            f"{required_ndk!r} toolchain"
        )
    for field in ("minSdk", "targetSdk", "compileSdk"):
        required = expected.get(field)
        if required is not None and package.get(field) != required:
            problems.append(
                f"{field} {package.get(field)!r} does not match required {required!r}"
            )
    required_aar = expected.get("sherpaAarSha256")
    aar = provenance["sherpaOnnxAar"]
    if required_aar and (
        not aar["present"] or aar["sha256"] != required_aar
    ):
        problems.append(
            f"sherpa AAR SHA-256 {aar['sha256']!r} does not match "
            f"required {required_aar!r}"
        )
    for required_lock in expected.get("requiredLockfiles", []):
        match = next(
            (
                lock for lock in provenance["lockfiles"]
                if lock["path"] == required_lock
            ),
            None,
        )
        if match is None or not match["present"]:
            problems.append(f"required lockfile {required_lock} is unavailable")
    if expected.get("tauriCliMustMatchLock") is True:
        tauri_cli = provenance["tauriCli"]
        locked = tauri_cli.get("locked")
        actual = parse_tauri_cli_version(
            tauri_cli.get("command", {}).get("output")
        )
        if locked is None or actual != locked:
            problems.append(
                f"Tauri CLI {actual!r} does not match lockfile {locked!r}"
            )
    if provenance["sourceTree"].get("sha256") is None:
        problems.append("source tree digest is unavailable")
    return problems


def load_policy(path: Path) -> dict:
    try:
        policy = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError as error:
        raise AuditError(f"policy file does not exist: {path}") from error
    except json.JSONDecodeError as error:
        raise AuditError(f"policy is not valid JSON: {path}: {error}") from error
    if policy.get("schemaVersion") != 1:
        raise AuditError(f"unsupported policy schema in {path}")
    return policy


def audit(args: argparse.Namespace) -> tuple[dict, list[str]]:
    apk = args.apk.expanduser().resolve()
    if not apk.is_file():
        raise AuditError(f"APK does not exist: {apk}")

    aapt2 = resolve_tool("aapt2", args.aapt2)
    apksigner = resolve_tool("apksigner", args.apksigner)
    policy = load_policy(args.policy.expanduser().resolve())

    badging = parse_badging(run([str(aapt2), "dump", "badging", str(apk)]).stdout)
    permissions = parse_permissions(
        run([str(aapt2), "dump", "permissions", str(apk)]).stdout
    )
    manifest = parse_manifest(
        run([
            str(aapt2), "dump", "xmltree",
            "--file", "AndroidManifest.xml", str(apk),
        ]).stdout
    )
    signing = parse_signing(
        run([str(apksigner), "verify", "--verbose", "--print-certs", str(apk)], check=False)
    )
    minimum_zip_alignment = policy.get("packaging", {}).get(
        "minimumZipAlignmentBytes"
    )
    zip_alignment = None
    zipalign_path = None
    if minimum_zip_alignment is not None:
        if (
            not isinstance(minimum_zip_alignment, int)
            or isinstance(minimum_zip_alignment, bool)
        ):
            raise AuditError("minimumZipAlignmentBytes must be an integer")
        page_size_kb = zipalign_page_size_kb(minimum_zip_alignment)
        zipalign_path = resolve_tool("zipalign", args.zipalign)
        zip_alignment = parse_zip_alignment(
            run(
                [
                    str(zipalign_path), "-c", "-P", str(page_size_kb), "4", str(apk)
                ],
                check=False,
            ),
            minimum_zip_alignment,
        )
    provenance = build_provenance(
        ROOT,
        aapt2,
        apksigner,
        zipalign_path,
    )
    receipt_asset = policy.get("provenance", {}).get("buildReceiptAsset")
    if receipt_asset:
        if not isinstance(receipt_asset, str):
            raise AuditError("provenance.buildReceiptAsset must be a string")
        provenance["buildReceipt"] = inspect_build_receipt(apk, receipt_asset)
    zip_evidence = inspect_zip(apk)
    if zip_evidence["zipIntegrity"] != "valid":
        raise AuditError(zip_evidence["zipIntegrity"])
    license_evidence, license_problems = inspect_license_bundle(
        apk,
        policy,
        ROOT,
    )

    badging_abis = set(badging.pop("badgingAbis"))
    zip_abis = set(zip_evidence.pop("zipAbis"))
    if badging_abis != zip_abis:
        raise AuditError(
            f"APK ABI evidence disagrees: badging={sorted(badging_abis)}, "
            f"ZIP={sorted(zip_abis)}"
        )

    problems: list[str] = list(license_problems)
    problems.extend(provenance_policy_problems(provenance, badging, policy))
    if args.expect_package and badging["applicationId"] != args.expect_package:
        problems.append(
            f"expected package {args.expect_package}, got {badging['applicationId']}"
        )
    expected_abis = set(args.expect_abi)
    if expected_abis and badging_abis != expected_abis:
        problems.append(
            f"expected ABI set {sorted(expected_abis)}, got {sorted(badging_abis)}"
        )
    if args.require_signed and not signing["verified"]:
        problems.append(f"APK is not verified by apksigner: {signing['status']}")
    if zip_alignment is not None and not zip_alignment["passed"]:
        problems.append(
            "APK failed zipalign verification at "
            f"{zip_alignment['requiredPageSizeBytes']} bytes"
        )
    privacy = policy.get("privacy", {})
    permission_policy = policy.get("permissions")
    if permission_policy is not None:
        problems.extend(
            permission_policy_problems(
                permissions["uses"],
                permission_policy.get("usesAllowlist"),
            )
        )
    component_policy = policy.get("components")
    if component_policy is not None:
        problems.extend(
            component_exposure_problems(
                manifest["components"],
                component_policy.get("exportedAllowlist"),
            )
        )
    minimum_elf_alignment = policy.get("packaging", {}).get(
        "minimumElfLoadAlignmentBytes"
    )
    if minimum_elf_alignment is not None:
        if (
            not isinstance(minimum_elf_alignment, int)
            or isinstance(minimum_elf_alignment, bool)
        ):
            raise AuditError(
                "minimumElfLoadAlignmentBytes must be an integer"
            )
        problems.extend(
            elf_alignment_problems(
                zip_evidence["elfLoadSegments"],
                minimum_elf_alignment,
            )
        )
    if privacy.get("androidBackup") is False and manifest["allowBackup"] is not False:
        problems.append(
            "policy requires android:allowBackup=false, but the manifest does not set it"
        )
    if (
        privacy.get("androidDataExtractionRules") is True
        and manifest["dataExtractionRules"] is None
    ):
        problems.append(
            "policy requires android:dataExtractionRules, but the manifest does not set it"
        )
    if (
        privacy.get("androidFullBackupContent") is True
        and manifest["fullBackupContent"] is None
    ):
        problems.append(
            "policy requires android:fullBackupContent, but the manifest does not set it"
        )
    if privacy.get("googlePlayServices") is False:
        google_components = manifest["googlePlayServicesComponents"]
        if google_components:
            problems.append(
                "policy forbids Google Play Services components, found "
                + ", ".join(google_components)
            )
        google_dex = zip_evidence["googlePlayServicesDex"]
        if google_dex:
            problems.append(
                "policy forbids Google Play Services DEX classes, found in "
                + ", ".join(google_dex)
            )

    report = {
        "schemaVersion": 1,
        "source": source_identity(ROOT),
        "artifact": {
            "path": str(apk),
            "fileName": apk.name,
            "sizeBytes": apk.stat().st_size,
            "sha256": hash_file(apk, "sha256"),
            "sha512": hash_file(apk, "sha512"),
            "zipAlignment": zip_alignment,
            **zip_evidence,
        },
        "package": badging,
        "abis": sorted(badging_abis),
        "manifest": manifest,
        "permissions": permissions,
        "buildProvenance": provenance,
        "signing": signing,
        "licenses": license_evidence,
        "policy": policy,
        "expectations": {
            "passed": not problems,
            "problems": problems,
        },
    }
    return report, problems


def main() -> int:
    args = parse_args()
    try:
        report, problems = audit(args)
        rendered = json.dumps(report, indent=2, sort_keys=True) + "\n"
        if args.output:
            output = args.output.expanduser().resolve()
            output.parent.mkdir(parents=True, exist_ok=True)
            output.write_text(rendered, encoding="utf-8")
        else:
            sys.stdout.write(rendered)
        if problems:
            for problem in problems:
                print(f"error: {problem}", file=sys.stderr)
            return 1
        return 0
    except (AuditError, OSError, zipfile.BadZipFile) as error:
        print(f"error: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
