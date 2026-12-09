#!/usr/bin/env python3
"""Renders Asbrun's app icon (assets/logo.svg) to the raster files the
builds embed. Developer tool only (needs Pillow + NumPy); the outputs are
committed so normal builds need neither.

  assets/icon/asbrun.ico        Windows executables (build.rs)
  assets/icon/asbrun-256.png    window/taskbar icon (GUI), Linux package
  assets/icon/asbrun-1024.png   source of the macOS .icns (CI, iconutil)

The shapes mirror logo.svg; keep both in sync. Run: python scripts/make_icons.py
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "icon"
SS = 4096  # supersampled canvas (16x the 256-unit SVG viewBox)
K = SS / 256


INK = (0x14, 0x14, 0x13, 255)
PAPER = (0xF5, 0xF3, 0xEE, 255)


def render_master():
    # Ink rounded square.
    canvas = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(canvas)
    d.rounded_rectangle([8 * K, 8 * K, 248 * K, 248 * K], radius=60 * K, fill=INK)
    # Three nested half arches on the baseline y=184 (radius 84, 52, 20),
    # 18 units wide with round caps: the bridge, drawn as signal waves.
    cx, cy, w = 128 * K, 184 * K, 18 * K
    for r in (84, 52, 20):
        R = r * K + w / 2
        d.arc([cx - R, cy - R, cx + R, cy + R], 180, 360, fill=PAPER, width=int(w))
        for ang in (180, 360):  # round caps
            a = np.radians(ang)
            px, py = cx + r * K * np.cos(a), cy + r * K * np.sin(a)
            d.ellipse([px - w / 2, py - w / 2, px + w / 2, py + w / 2], fill=PAPER)
    return canvas


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    master = render_master()
    size = lambda n: master.resize((n, n), Image.LANCZOS)
    size(1024).save(OUT / "asbrun-1024.png", optimize=True)
    size(256).save(OUT / "asbrun-256.png", optimize=True)
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    size(256).save(OUT / "asbrun.ico", sizes=[(n, n) for n in sizes])
    for p in sorted(OUT.iterdir()):
        print(f"{p.relative_to(ROOT)}  {p.stat().st_size} bytes")


if __name__ == "__main__":
    main()
