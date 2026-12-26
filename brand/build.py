#!/usr/bin/env python3
"""Draws every logo file from one description, so they can't drift apart.

The mark is an m made of two arches, standing on three nodes. It needs
fontTools and rsvg-convert. The files it writes are kept in git, so nothing
else has to run this.
"""
import subprocess
from pathlib import Path

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

here = Path(__file__).resolve().parent
DEEP, SKY, SUN, WHITE = "#0B2E59", "#9FD0FF", "#FFD166", "#FFFFFF"

ARCHES = "M6 24V13.500a5 5 0 0 1 10 0V24M16 13.500a5 5 0 0 1 10 0V24"


def mark(line, node, last):
    dots = "".join(f'<circle cx="{x}" cy="24.500" r="3" fill="{c}"/>' for x, c in ((6, node), (16, node), (26, last)))
    return f'<path d="{ARCHES}" fill="none" stroke="{line}" stroke-width="2.600"/>{dots}'


def word(size, x, y):
    """The name as outlines, so it looks the same without the font."""
    font = TTFont(here / "../rust/crates/render/fonts/source-sans-3-greek-600.ttf")
    glyphs, names, scale = font.getGlyphSet(), font.getBestCmap(), size / font["head"].unitsPerEm
    out = []
    for c in "mermarch":
        pen = SVGPathPen(glyphs, ntos=lambda v: f"{v:.2f}".rstrip("0").rstrip("."))
        glyphs[names[ord(c)]].draw(TransformPen(pen, (scale, 0, 0, -scale, x, y)))
        out.append(pen.getCommands())
        x += glyphs[names[ord(c)]].width * scale
    return "".join(out), x


def svg(name, w, h, body):
    text = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:g} {h:g}" role="img"><title>Mermarch</title>{body}</svg>\n'
    (here / name).write_text(text)


def png(source, name, width):
    subprocess.run(["rsvg-convert", "-w", str(width), here / source, "-o", here / name], check=True)


tile = f'<rect width="32" height="32" rx="7" fill="{DEEP}"/>'
svg("icon.svg", 32, 32, tile + mark(SKY, WHITE, SUN))
# Phones cut their own corners.
svg("icon-square.svg", 32, 32, tile.replace(' rx="7"', "") + f'<g transform="translate(3.200 3.200) scale(.8)">{mark(SKY, WHITE, SUN)}</g>')
svg("mark.svg", 32, 32, mark(DEEP, DEEP, "#D98E00"))
svg("mark-white.svg", 32, 32, mark(WHITE, WHITE, WHITE))
svg("mark-black.svg", 32, 32, mark("#000", "#000", "#000"))
letters, end = word(25, 37, 24.5)
for name, line, node, last, ink in (("logo.svg", DEEP, DEEP, "#D98E00", DEEP), ("logo-dark.svg", SKY, WHITE, SUN, WHITE)):
    svg(name, round(end + 3), 32, mark(line, node, last) + f'<path d="{letters}" fill="{ink}"/>')
png("icon-square.svg", "icon-180.png", 180)
png("icon.svg", "icon-512.png", 512)
png("logo.svg", "logo.png", 1200)
(here / "icon-square.svg").unlink()
