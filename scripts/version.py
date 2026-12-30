#!/usr/bin/env python3
"""Single source of the release version for all local Debian packages."""
import re
import tomllib
from pathlib import Path

with (Path(__file__).resolve().parents[1] / "Cargo.toml").open("rb") as manifest:
    version = tomllib.load(manifest)["workspace"]["package"]["version"]
if not re.fullmatch(r"\d+\.\d+\.\d+", version):
    raise SystemExit("Local release packages require a numeric MAJOR.MINOR.PATCH version")
print(version)
