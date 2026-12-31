#!/usr/bin/env python3
"""Exercise private-library relocation with real ELF loader resolution."""

import importlib.util
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest import mock


spec = importlib.util.spec_from_file_location(
    "private_libs", Path(__file__).with_name("linux-private-libs.py")
)
private_libs = importlib.util.module_from_spec(spec)
spec.loader.exec_module(private_libs)


@unittest.skipUnless(
    all(shutil.which(tool) for tool in ("cc", "readelf", "ldd", "patchelf")),
    "requires Linux ELF build and packaging tools",
)
class RelocationTest(unittest.TestCase):
    def test_only_app_owned_jxl_dependencies_are_private(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            build = root / "build"
            platform = root / "usr/lib"
            build.mkdir()
            platform.mkdir(parents=True)
            source = root / "fixture.c"

            def compile_source(text, *arguments):
                source.write_text(text)
                subprocess.run(["cc", str(source), *map(str, arguments)], check=True)

            compile_source(
                "int jxl(void) { return 42; }\n",
                "-shared", "-fPIC", "-Wl,-soname,libjxl.so.999",
                "-o", platform / "libjxl.so.999",
            )
            compile_source(
                "int jxl(void); int webkit(void) { return jxl(); }\n",
                "-shared", "-fPIC", "-Wl,-soname,libwebkit-fixture.so.0",
                f"-L{platform}", "-l:libjxl.so.999", f"-Wl,-rpath,{platform}",
                "-o", platform / "libwebkit-fixture.so.0",
            )
            compile_source(
                "int answer(void) { return 42; }\n",
                "-shared", "-fPIC", "-Wl,-soname,libllama.so.0",
                "-o", build / "libllama.so.0",
            )
            original_system_path = private_libs.is_system_path
            with mock.patch.object(
                private_libs, "is_system_path",
                side_effect=lambda path: path.resolve().parent == platform or original_system_path(path),
            ):
                for direct in (False, True):
                    with self.subTest(direct_jxl=direct):
                        bundle = root / f"installed-{direct}"
                        bundle.mkdir()
                        (bundle / private_libs.SPEECH_WORKER).write_text("worker")
                        expression = "answer() + webkit()" + (" + jxl()" if direct else "")
                        expected = 126 if direct else 84
                        compile_source(
                            "int answer(void); int webkit(void); int jxl(void); "
                            f"int main(void) {{ return {expression} != {expected}; }}\n",
                            f"-L{build}", "-l:libllama.so.0",
                            f"-L{platform}", "-l:libwebkit-fixture.so.0",
                            *(["-l:libjxl.so.999"] if direct else []),
                            f"-Wl,-rpath-link,{platform}",
                            f"-Wl,{'--enable-new-dtags' if direct else '--disable-new-dtags'},-rpath,$ORIGIN:{platform}",
                            "-o", build / "grafium",
                        )
                        copied = private_libs.collect(build / "grafium", bundle, [build])
                        self.assertEqual(
                            set(copied),
                            {"libllama.so.0", "libjxl.so.999"} if direct else {"libllama.so.0"},
                        )
                        self.assertTrue((bundle / private_libs.SPEECH_WORKER).is_file())
                        shutil.copy2(build / "grafium", bundle / "grafium")
                        private_libs.validate_files(bundle / "grafium", bundle)
                        subprocess.run(
                            [str(bundle / "grafium")],
                            env=private_libs.loader_environment([], preserve_library_path=False),
                            check=True,
                        )
            # AppImage supplies platform libraries outside Grafium's private
            # directory. Only an explicitly trusted directory may do that.
            bundle = root / "installed-False"
            with self.assertRaisesRegex(private_libs.ValidationError, "private dependency"):
                private_libs.validate_files(bundle / "grafium", bundle)
            private_libs.validate_files(bundle / "grafium", bundle, root)

    def test_build_tree_runpaths_do_not_escape_the_installed_bundle(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            build = root / "build"
            build.mkdir()
            bundle = root / "installed"
            bundle.mkdir()
            source = root / "fixture.c"

            def compile_source(text, *arguments):
                source.write_text(text)
                subprocess.run(["cc", str(source), *map(str, arguments)], check=True)

            compile_source(
                "int base(void) { return 42; }\n",
                "-shared", "-fPIC", "-Wl,-soname,libggml-base.so.0",
                "-o", build / "libggml-base.so.0",
            )
            compile_source(
                "int base(void); int answer(void) { return base(); }\n",
                "-shared", "-fPIC", "-Wl,-soname,libllama.so.0",
                f"-L{build}", "-l:libggml-base.so.0", f"-Wl,-rpath,{build}",
                "-o", build / "libllama.so.0",
            )
            compile_source(
                "int answer(void); int main(void) { return answer() != 42; }\n",
                f"-L{build}", "-l:libllama.so.0", f"-Wl,-rpath-link,{build}",
                "-Wl,--disable-new-dtags,-rpath,$ORIGIN",
                "-o", build / "grafium",
            )
            copied = private_libs.collect(build / "grafium", bundle, [build])
            self.assertEqual(set(copied), {"libllama.so.0", "libggml-base.so.0"})
            shutil.copy2(build / "grafium", bundle / "grafium")
            appimage = root / "appimage"
            relocated = appimage / "usr/lib"
            relocated.mkdir(parents=True)
            shutil.copy2(build / "libggml-base.so.0", relocated / "libggml-base.so.0")
            subprocess.run(
                ["patchelf", "--set-rpath", str(relocated), str(bundle / "libllama.so.0")],
                check=True,
            )
            with self.assertRaisesRegex(private_libs.ValidationError, "resolved outside the bundle"):
                private_libs.validate_files(bundle / "grafium", bundle)
            private_libs.validate_files(bundle / "grafium", bundle, appimage)
            # AppImage relocation must not admit an external build-cache copy.
            subprocess.run(
                ["patchelf", "--set-rpath", str(build), str(bundle / "libllama.so.0")],
                check=True,
            )
            with self.assertRaisesRegex(private_libs.ValidationError, "resolved outside the bundle"):
                private_libs.validate_files(bundle / "grafium", bundle, appimage)
            subprocess.run(
                ["patchelf", "--set-rpath", "$ORIGIN", str(bundle / "libllama.so.0")],
                check=True,
            )
            # Keep the original artifacts present first: absolute RUNPATHs
            # must not escape to them even when the build cache still exists.
            private_libs.validate_files(bundle / "grafium", bundle)
            shutil.rmtree(build)
            private_libs.validate_files(bundle / "grafium", bundle)
            subprocess.run(
                [str(bundle / "grafium")],
                env=private_libs.loader_environment([], preserve_library_path=False),
                check=True,
            )


if __name__ == "__main__":
    unittest.main()
