#!/usr/bin/env python3
"""Collect and validate Grafium's minimal private Linux dependency closure."""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile


LDD_ENTRY = re.compile(r"^\s*(\S+)\s+=>\s+(\S+)\s+\(0x[0-9a-fA-F]+\)$")
DIRECT_LDD_ENTRY = re.compile(r"^\s*(/\S+)\s+\(0x[0-9a-fA-F]+\)$")
SONAME_ENTRY = re.compile(r"\(SONAME\).*\[([^\]]+)\]")
NEEDED_ENTRY = re.compile(r"\(NEEDED\).*\[([^\]]+)\]")
RPATH_ENTRY = re.compile(r"\((?:RPATH|RUNPATH)\).*\[([^\]]*)\]")

# A separate program shipped beside the libraries; see crates/speech-worker.
SPEECH_WORKER = "grafium-speech-worker"

# These are platform contracts supplied by the Linux distribution. A custom
# copy of one of them beside Grafium would replace the loader, C/C++ runtime,
# GTK/WebKit stack, or graphics stack and make the bundle larger and less
# portable.
FORBIDDEN_PRIVATE = (
    "ld-linux",
    "libc.",
    "libc-",
    "libdl.",
    "libpthread.",
    "librt.",
    "libm.",
    "libgcc_s.",
    "libstdc++.",
    "libwayland-",
    "libvulkan.",
    "libGL",
    "libEGL",
    "libgbm.",
    "libdrm",
    "libgtk-",
    "libgdk-",
    "libgdk_pixbuf-",
    "libglib-",
    "libgobject-",
    "libgio-",
    "libwebkit",
    "libjavascriptcoregtk",
    "libmesa",
)


class ValidationError(RuntimeError):
    pass


def run(*args: str, env: dict[str, str] | None = None) -> str:
    try:
        result = subprocess.run(
            args,
            check=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            env=env,
        )
    except FileNotFoundError as error:
        raise ValidationError(f"required tool is unavailable: {args[0]}") from error
    except subprocess.CalledProcessError as error:
        output = error.stdout.strip()
        raise ValidationError(f"{' '.join(args)} failed{': ' + output if output else ''}") from error
    return result.stdout


def loader_environment(
    library_dirs: list[Path],
    base: dict[str, str] | None = None,
    preserve_library_path: bool = True,
) -> dict[str, str]:
    env = dict(os.environ if base is None else base)
    paths = [str(path.resolve()) for path in library_dirs]
    if preserve_library_path and env.get("LD_LIBRARY_PATH"):
        paths.append(env["LD_LIBRARY_PATH"])
    if paths:
        env["LD_LIBRARY_PATH"] = ":".join(paths)
    else:
        env.pop("LD_LIBRARY_PATH", None)
    return env


def dynamic_tags(path: Path) -> str:
    return run("readelf", "-d", str(path))


def soname(path: Path) -> str:
    match = SONAME_ENTRY.search(dynamic_tags(path))
    return match.group(1) if match else path.name


def direct_dependencies(path: Path) -> set[str]:
    return set(NEEDED_ENTRY.findall(dynamic_tags(path)))


def forbidden(name: str) -> bool:
    return any(name.startswith(prefix) for prefix in FORBIDDEN_PRIVATE)


def ldd_map(
    elf: Path,
    library_dirs: list[Path],
    preserve_library_path: bool = True,
) -> dict[str, Path]:
    output = run(
        "ldd",
        str(elf),
        env=loader_environment(library_dirs, preserve_library_path=preserve_library_path),
    )
    unresolved = [
        line.strip()
        for line in output.splitlines()
        if "not found" in line
    ]
    if unresolved:
        raise ValidationError(
            f"{elf} has unresolved runtime dependencies:\n" + "\n".join(unresolved)
        )
    dependencies: dict[str, Path] = {}
    for line in output.splitlines():
        match = LDD_ENTRY.match(line)
        if match:
            dependencies[match.group(1)] = Path(match.group(2)).resolve()
            continue
        match = DIRECT_LDD_ENTRY.match(line)
        if match:
            resolved = Path(match.group(1)).resolve()
            dependencies[soname(resolved)] = resolved
    return dependencies


def has_origin_rpath(elf: Path) -> bool:
    tags = dynamic_tags(elf)
    return any("$ORIGIN" in match.group(1) for match in RPATH_ENTRY.finditer(tags))


def is_system_path(path: Path) -> bool:
    resolved = path.resolve()
    text = str(resolved)
    return (
        text == "/lib64"
        or text.startswith("/lib/")
        or text.startswith("/lib32/")
        or text.startswith("/lib64/")
        or text.startswith("/usr/lib/")
        or text.startswith("/usr/lib32/")
        or text.startswith("/usr/lib64/")
    )


def jxl_soname_family(name: str) -> bool:
    return name.startswith(("libjxl.so.", "libjxl_threads.so.", "libjxl_cms.so."))


def copy_soname(source: Path, destination: Path) -> str:
    name = soname(source)
    if forbidden(name):
        raise ValidationError(f"refusing to privatize platform dependency {name}")
    target = destination / name
    if target.exists():
        if target.read_bytes() != source.resolve().read_bytes():
            raise ValidationError(f"conflicting copies of private SONAME {name}")
        return name
    shutil.copy2(source.resolve(), target)
    return name


def collect_jxl_siblings(resolved: Path, destination: Path) -> list[str]:
    name = soname(resolved)
    if not name.startswith("libjxl.so."):
        return []
    suffix = name.removeprefix("libjxl.so.")
    copied: list[str] = []
    for family in ("libjxl_threads", "libjxl_cms"):
        sibling = resolved.parent / f"{family}.so.{suffix}"
        if sibling.exists():
            copied.append(copy_soname(sibling, destination))
    return copied


def collect(binary: Path, destination: Path, extra_paths: list[Path]) -> list[str]:
    binary = binary.resolve()
    destination = destination.resolve()
    if not binary.is_file():
        raise ValidationError(f"Grafium executable is missing: {binary}")
    if not has_origin_rpath(binary):
        raise ValidationError(f"{binary} has no $ORIGIN RPATH/RUNPATH")

    source_paths = [binary.parent, binary.parent / "bundled-libs", *extra_paths]
    destination.parent.mkdir(parents=True, exist_ok=True)
    staging = Path(tempfile.mkdtemp(prefix=f".{destination.name}.collect-", dir=destination.parent))
    copied: dict[str, Path] = {}
    visited: set[Path] = set()
    try:
        pending = [(binary, source_paths)]
        while pending:
            elf, search_paths = pending.pop()
            if elf.resolve() in visited:
                continue
            visited.add(elf.resolve())
            direct = direct_dependencies(elf)
            for needed, resolved in ldd_map(elf, search_paths).items():
                private = (
                    needed.startswith(("libggml", "libllama"))
                    or (jxl_soname_family(needed) and needed in direct)
                    or not is_system_path(resolved)
                )
                if not private or forbidden(needed):
                    continue
                name = copy_soname(resolved, staging)
                copied.setdefault(name, resolved)
                for sibling in collect_jxl_siblings(resolved, staging):
                    copied.setdefault(sibling, (staging / sibling).resolve())
                    pending.append((staging / sibling, [staging, *source_paths]))
                queued = staging / name
                pending.append((queued, [staging, *source_paths]))

        if not any(name.startswith(("libllama", "libggml")) for name in copied):
            raise ValidationError("no llama.cpp/GGML private libraries were found")

        # CMake's build-tree RUNPATH overrides the executable's inherited
        # RPATH. Normalize only staged copies after collecting the closure.
        for name in sorted(copied):
            run("patchelf", "--set-rpath", "$ORIGIN", str(staging / name))

        # The destination is replaced below, so carry the program over.
        for directory in (destination, *source_paths):
            if (directory / SPEECH_WORKER).is_file():
                shutil.copy2(directory / SPEECH_WORKER, staging / SPEECH_WORKER)
                break

        # Validate from a layout where the executable's $ORIGIN points at the
        # candidate bundle. Otherwise an existing package's DT_RPATH can
        # override LD_LIBRARY_PATH and make the check inspect its old files.
        staged_binary = staging / binary.name
        shutil.copy2(binary, staged_binary)
        validate_files(staged_binary, staging)
        staged_binary.unlink()
        if destination.exists():
            previous = destination.with_name(f".{destination.name}.previous")
            if previous.exists():
                shutil.rmtree(previous)
            os.replace(destination, previous)
            try:
                os.replace(staging, destination)
            except BaseException:
                os.replace(previous, destination)
                raise
            shutil.rmtree(previous)
        else:
            os.replace(staging, destination)
        staging = None
    finally:
        if staging is not None and staging.exists():
            shutil.rmtree(staging)

    for name in sorted(copied):
        print(name)
    return sorted(copied)


def validate_files(
    binary: Path, private_dir: Path, appimage_root: Path | None = None
) -> None:
    binary = binary.resolve()
    private_dir = private_dir.resolve()
    appimage_lib = (appimage_root.resolve() / "usr/lib") if appimage_root else None
    if not private_dir.is_dir():
        raise ValidationError(f"private library directory is missing: {private_dir}")
    if not has_origin_rpath(binary):
        raise ValidationError(f"{binary} has no $ORIGIN RPATH/RUNPATH")

    private_files = sorted(
        path for path in private_dir.iterdir() if path.is_file() and ".so" in path.name
    )
    if not private_files:
        raise ValidationError(f"private library directory is empty: {private_dir}")

    for path in private_files:
        expected = soname(path)
        if path.name != expected:
            raise ValidationError(f"{path.name} is not its exact SONAME; expected {expected}")
        if forbidden(expected):
            raise ValidationError(f"forbidden platform library in private bundle: {expected}")

    private_names = {path.name for path in private_files}
    app_dependencies = direct_dependencies(binary)
    for path in private_files:
        app_dependencies.update(direct_dependencies(path))
    dependencies = ldd_map(binary, [], preserve_library_path=False)
    for name, resolved in sorted(dependencies.items()):
        should_be_private = (
            name in private_names
            or name.startswith(("libggml", "libllama"))
            # A distro's WebKit may use a different JXL ABI of its own.
            or (jxl_soname_family(name) and name in app_dependencies)
            or (
                not is_system_path(resolved)
                and not (appimage_lib and resolved.is_relative_to(appimage_lib))
            )
        )
        if not should_be_private:
            continue
        if name not in private_names:
            raise ValidationError(
                f"private dependency {name} is not in {private_dir}; resolved to {resolved}"
            )
        try:
            resolved.relative_to(private_dir)
        except ValueError as error:
            # linuxdeploy relocates private SONAMEs beside AppImage's platform
            # stack. They must still be in the private inventory and AppDir.
            if not (appimage_lib and resolved.is_relative_to(appimage_lib)):
                raise ValidationError(
                    f"private dependency {name} resolved outside the bundle: {resolved}"
                ) from error

    jxl_siblings: set[str] = set()
    for name in dependencies:
        if name.startswith("libjxl.so."):
            suffix = name.removeprefix("libjxl.so.")
            jxl_siblings.update(
                f"lib{family}.so.{suffix}"
                for family in ("jxl_threads", "jxl_cms")
            )
    stale = private_names.difference(dependencies).difference(jxl_siblings)
    if stale:
        raise ValidationError("stale or unrelated private libraries: " + ", ".join(sorted(stale)))


def validate(binary: Path, private_dir: Path, appimage_root: Path | None = None) -> None:
    validate_files(binary, private_dir, appimage_root)
    print(f"validated {binary} against {private_dir}")


def main() -> None:
    parser = argparse.ArgumentParser()
    commands = parser.add_subparsers(dest="command", required=True)
    collect_parser = commands.add_parser("collect")
    collect_parser.add_argument("binary", type=Path)
    collect_parser.add_argument("private_dir", type=Path)
    collect_parser.add_argument(
        "--library-path",
        type=Path,
        action="append",
        default=[],
        help="additional trusted directory used to resolve the freshly built ELF",
    )
    validate_parser = commands.add_parser("validate")
    validate_parser.add_argument("binary", type=Path)
    validate_parser.add_argument("private_dir", type=Path)
    validate_parser.add_argument(
        "--appimage-root",
        type=Path,
        help="extracted AppDir; permits linuxdeploy's platform and private relocations in usr/lib",
    )
    args = parser.parse_args()

    try:
        if args.command == "collect":
            collect(args.binary, args.private_dir, args.library_path)
        else:
            validate(args.binary, args.private_dir, args.appimage_root)
    except ValidationError as error:
        raise SystemExit(f"error: {error}") from error


if __name__ == "__main__":
    main()
