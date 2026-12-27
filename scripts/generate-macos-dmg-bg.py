#!/usr/bin/env python3
"""Generate a Chrome-inspired macOS DMG installer background using Khairn's Cairn palette.

Usage: ./scripts/generate-macos-dmg-bg.py <output.png>
Outputs a 1320x840 (@2x Retina for a 660x420 Finder window) RGBA PNG using stdlib only.
"""

from __future__ import annotations

import math
import struct
import sys
import zlib
from pathlib import Path

WIDTH = 1320
HEIGHT = 840

# Warm alabaster canvas matching Khairn's light theme (#FAF9F7)
BG = (250, 249, 247)

# Cairn logo palette: lavender -> seafoam -> periwinkle
LAVENDER = (196, 181, 253)   # #C4B5FD
SEAFOAM = (120, 199, 168)    # #78C7A8
PERIWINKLE = (124, 140, 232) # #7C8CE8
ARROW_INK = (78, 110, 99)    # #4E6E63 calm cairn accent


def lerp(a: float, b: float, t: float) -> float:
    return a + (b - a) * t


def lerp_rgb(c1: tuple[int, int, int], c2: tuple[int, int, int], t: float) -> tuple[float, float, float]:
    t = max(0.0, min(1.0, t))
    return (lerp(c1[0], c2[0], t), lerp(c1[1], c2[1], t), lerp(c1[2], c2[2], t))


def smoothstep(edge0: float, edge1: float, x: float) -> float:
    if edge1 == edge0:
        return 0.0
    t = max(0.0, min(1.0, (x - edge0) / (edge1 - edge0)))
    return t * t * (3.0 - 2.0 * t)


def gradient_color(v: float) -> tuple[float, float, float]:
    if v < 0.5:
        return lerp_rgb(LAVENDER, SEAFOAM, v * 2.0)
    return lerp_rgb(SEAFOAM, PERIWINKLE, (v - 0.5) * 2.0)


def dist_to_segment(px: float, py: float, ax: float, ay: float, bx: float, by: float) -> float:
    dx = bx - ax
    dy = by - ay
    len_sq = dx * dx + dy * dy
    if len_sq == 0.0:
        return math.hypot(px - ax, py - ay)
    t = max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / len_sq))
    proj_x = ax + t * dx
    proj_y = ay + t * dy
    return math.hypot(px - proj_x, py - proj_y)


def png_chunk(chunk_type: bytes, data: bytes) -> bytes:
    crc = zlib.crc32(chunk_type + data) & 0xFFFFFFFF
    return struct.pack(">I", len(data)) + chunk_type + data + struct.pack(">I", crc)


def render_png(out_path: Path) -> None:
    raw = bytearray()
    # Soft rightward chevron centered vertically around icon midpoint (y=400 in @2x).
    cx = WIDTH * 0.515
    cy = 400.0
    arm = 30.0
    stroke = 4.2

    for y in range(HEIGHT):
        v = y / float(HEIGHT - 1)
        # Chrome-like smooth sweeping curve down the center.
        curve_x = WIDTH * 0.43 + math.sin(v * math.pi) * (WIDTH * 0.125)
        inner_half = 42.0 + 36.0 * (1.0 - math.sin(v * math.pi))
        ribbon_color = gradient_color(v)
        # Left side soft veil fades gracefully into the warm alabaster background.
        raw.append(0)  # PNG filter type 0 (None)

        for x in range(WIDTH):
            r, g, b = float(BG[0]), float(BG[1]), float(BG[2])

            # Distance from the curved center ribbon edge
            dx = x - curve_x
            if dx < 0.0:
                # Soft feathered inner glow sweeping left-to-right into the crest
                glow_band = inner_half * 1.45
                t = 1.0 - min(1.0, abs(dx) / glow_band)
                alpha = (t ** 2.2) * 0.34
            else:
                # Crisp curved crest dropping off cleanly on the right
                edge = 1.0 - smoothstep(0.0, 4.0, dx)
                trail = 1.0 - smoothstep(0.0, 96.0, dx)
                alpha = max(edge * 0.28, (trail ** 2.0) * 0.08)

            # Soft radial calm halo behind the left Khairn icon (x=350, y=400)
            icon_d = math.hypot((x - 350.0) / 1.0, (y - 400.0) / 1.0)
            halo = max(0.0, 1.0 - icon_d / 230.0) ** 2.4 * 0.07

            if alpha > 0.0:
                r = lerp(r, ribbon_color[0], alpha)
                g = lerp(g, ribbon_color[1], alpha)
                b = lerp(b, ribbon_color[2], alpha)

            if halo > 0.0:
                r = lerp(r, LAVENDER[0], halo)
                g = lerp(g, LAVENDER[1], halo)
                b = lerp(b, LAVENDER[2], halo)

            # Minimal rightward chevron arrow pointing from Khairn.app -> Applications
            if abs(x - cx) < 60.0 and abs(y - cy) < 50.0:
                d_top = dist_to_segment(x, y, cx - arm * 0.55, cy - arm * 0.72, cx + arm * 0.32, cy)
                d_bot = dist_to_segment(x, y, cx - arm * 0.55, cy + arm * 0.72, cx + arm * 0.32, cy)
                d_stem = dist_to_segment(x, y, cx - arm * 1.15, cy, cx + arm * 0.26, cy)
                d = min(d_top, d_bot, d_stem)
                arrow_alpha = (1.0 - smoothstep(stroke * 0.5, stroke * 1.0, d)) * 0.52
                if arrow_alpha > 0.0:
                    r = lerp(r, ARROW_INK[0], arrow_alpha)
                    g = lerp(g, ARROW_INK[1], arrow_alpha)
                    b = lerp(b, ARROW_INK[2], arrow_alpha)

            raw.extend((int(round(r)), int(round(g)), int(round(b)), 255))

    ihdr = struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 6, 0, 0, 0)
    idat = zlib.compress(bytes(raw), level=6)
    png = (
        b"\x89PNG\r\n\x1a\n"
        + png_chunk(b"IHDR", ihdr)
        + png_chunk(b"IDAT", idat)
        + png_chunk(b"IEND", b"")
    )
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_bytes(png)


def main() -> int:
    if len(sys.argv) != 2:
        print("Usage: generate-macos-dmg-bg.py <output.png>", file=sys.stderr)
        return 1
    render_png(Path(sys.argv[1]))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
