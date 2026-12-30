#!/usr/bin/python3
"""Export the bundled launcher artwork in standard hicolor sizes."""
import sys
from pathlib import Path

import gi

gi.require_version("GdkPixbuf", "2.0")
from gi.repository import GdkPixbuf

root = Path(sys.argv[1])
source = Path(sys.argv[2])
for size in (32, 48, 64, 128, 256):
    apps = root / f"{size}x{size}" / "apps"
    apps.mkdir(parents=True, exist_ok=True)
    pixbuf = GdkPixbuf.Pixbuf.new_from_file_at_scale(str(source), size, size, True)
    pixbuf.savev(str(apps / source.with_suffix(".png").name), "png", [], [])
