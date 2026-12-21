#!/usr/bin/env python3
"""Write a Tauri override that bundles native libraries from CARGO_TARGET_DIR."""

import argparse
import json
import os
import subprocess
from pathlib import Path


repo = Path(__file__).resolve().parents[1]

default_target = os.environ.get("CARGO_TARGET_DIR")
if not default_target:
    default_target = subprocess.check_output(
        [str(repo / "scripts" / "cargo-target-dir.sh"), str(repo)], text=True
    ).strip()

parser = argparse.ArgumentParser()
parser.add_argument("output", type=Path)
parser.add_argument("--target-dir", type=Path, default=Path(default_target).resolve())
args = parser.parse_args()
target_dir = args.target_dir.resolve()

source = (target_dir / "release" / "bundled-libs" / "*").as_posix()
args.output.parent.mkdir(parents=True, exist_ok=True)
args.output.write_text(json.dumps({"bundle": {"resources": {source: ""}}}) + "\n")
