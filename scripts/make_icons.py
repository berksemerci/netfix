#!/usr/bin/env python3
"""Renders NetFix's app icon (assets/logo.svg) to the raster files the
builds embed. Developer tool only (needs Pillow + NumPy); the outputs are
committed so normal builds need neither.

  assets/icon/netfix.ico        Windows executables (build.rs)
  assets/icon/netfix-256.png    window/taskbar icon (GUI), Linux package
  assets/icon/netfix-1024.png   source of the macOS .icns (CI, iconutil)

The shapes mirror logo.svg; keep both in sync. Run: python scripts/make_icons.py
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "icon"
SS = 4096  # supersampled canvas (16x the 256-unit SVG viewBox)
K = SS / 256


def hex_rgb(h):
    return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], dtype=np.float64)


def render_master():
    # Background gradient over the rounded square (objectBoundingBox 8..248).
    y, x = np.mgrid[0:SS, 0:SS].astype(np.float64) / K
    u, v = (x - 8) / 240, (y - 8) / 240
    # Gradient vector (0.15,0) -> (0.85,1) in bounding-box units.
    gx, gy = 0.70, 1.0
    t = np.clip(((u - 0.15) * gx + v * gy) / (gx * gx + gy * gy), 0, 1)
    stops = [(0.0, hex_rgb("#6A9BFF")), (0.55, hex_rgb("#4C78F0")), (1.0, hex_rgb("#3B5BDB"))]
    rgb = np.zeros((SS, SS, 3))
    for (t0, c0), (t1, c1) in zip(stops, stops[1:]):
        m = (t >= t0) & (t <= t1)
        f = ((t - t0) / (t1 - t0))[m][:, None]
        rgb[m] = c0 * (1 - f) + c1 * f
    # Shine: white 22% -> 0% over the top half.
    shine = np.clip(0.22 * (1 - v / 0.5), 0, 0.22)[..., None]
    rgb = rgb * (1 - shine) + 255 * shine
    img = Image.fromarray(np.dstack([rgb, np.full((SS, SS), 255.0)]).astype(np.uint8), "RGBA")

    mask = Image.new("L", (SS, SS), 0)
    ImageDraw.Draw(mask).rounded_rectangle([8 * K, 8 * K, 248 * K, 248 * K], radius=56 * K, fill=255)
    canvas = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    canvas.paste(img, (0, 0), mask)

    over = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(over)
    # Hairline border (white 22%).
    d.rounded_rectangle([8 * K, 8 * K, 248 * K, 248 * K], radius=56 * K,
                        outline=(255, 255, 255, 56), width=int(2 * K))
    canvas = Image.alpha_composite(canvas, over)

    d = ImageDraw.Draw(canvas)
    white = (255, 255, 255, 255)
    cx, cy, w = 128 * K, 165 * K, 20 * K
    for r in (100, 60):
        R = r * K + w / 2
        d.arc([cx - R, cy - R, cx + R, cy + R], 225, 315, fill=white, width=int(w))
        for ang in (225, 315):  # round caps
            a = np.radians(ang)
            px, py = cx + r * K * np.cos(a), cy + r * K * np.sin(a)
            d.ellipse([px - w / 2, py - w / 2, px + w / 2, py + w / 2], fill=white)
    bolt = [(141, 129), (103, 171), (124, 171), (115, 199), (153, 153), (132, 153)]
    pts = [(px * K, py * K) for px, py in bolt]
    d.polygon(pts, fill=white)
    sw = 6 * K
    d.line(pts + [pts[0]], fill=white, width=int(sw), joint="curve")
    for px, py in pts:  # round joins
        d.ellipse([px - sw / 2, py - sw / 2, px + sw / 2, py + sw / 2], fill=white)
    return canvas


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    master = render_master()
    size = lambda n: master.resize((n, n), Image.LANCZOS)
    size(1024).save(OUT / "netfix-1024.png", optimize=True)
    size(256).save(OUT / "netfix-256.png", optimize=True)
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    size(256).save(OUT / "netfix.ico", sizes=[(n, n) for n in sizes])
    for p in sorted(OUT.iterdir()):
        print(f"{p.relative_to(ROOT)}  {p.stat().st_size} bytes")


if __name__ == "__main__":
    main()
