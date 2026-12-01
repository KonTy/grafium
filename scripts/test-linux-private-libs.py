#!/usr/bin/env python3
"""Exercise private-library relocation with real ELF loader resolution."""

import importlib.util
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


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
