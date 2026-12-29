#!/usr/bin/env python3
"""Checks the icons in this folder and writes them into the program.

    python3 icons/build.py           write rust/crates/render/src/glyphs.rs
    python3 icons/build.py --check   fail if that file is out of date
"""
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "rust/crates/render/src/glyphs.rs"
HEAD = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">'
# The program puts the colour and the line on the whole icon.
MAY = {"path": {"d"}, "rect": {"x", "y", "width", "height", "rx"}, "circle": {"cx", "cy", "r"}, "ellipse": {"cx", "cy", "rx", "ry"}}
MOST = 700


def read(file):
    text = file.read_text().strip()
    bad = []
    if not re.fullmatch(r"[a-z][a-z0-9_]*", file.stem):
        bad.append("the name can only have small letters, digits and underscores")
    if not (text.startswith(HEAD) and text.endswith("</svg>")):
        return "", ["it doesn't start with the same <svg> as the others"]
    body = text[len(HEAD) : -len("</svg>")]
    if len(body) > MOST:
        bad.append(f"it's {len(body)} letters, and {MOST} is the most")
    for e in list(ET.fromstring(text).iter())[1:]:
        tag = e.tag.split("}")[1]
        if tag not in MAY or set(e.attrib) - MAY[tag]:
            bad.append(f"<{tag}> has something an icon can't use")
            continue
        n = {k: float(v) for k, v in e.attrib.items() if k != "d"}
        if tag == "rect":
            box = (n["x"], n["y"], n["x"] + n["width"], n["y"] + n["height"])
        elif tag != "path":
            rx, ry = n.get("rx", n.get("r")), n.get("ry", n.get("r"))
            box = (n["cx"] - rx, n["cy"] - ry, n["cx"] + rx, n["cy"] + ry)
        else:
            box = (12,)
        if min(box) < 1.5 or max(box) > 22.5:
            bad.append(f"<{tag}> goes closer than 1.5 to the edge")
    return body, bad


def main():
    icons, wrong = {}, False
    for file in sorted(HERE.glob("*.svg")):
        icons[file.stem], bad = read(file)
        for b in bad:
            wrong = True
            print(f"icons/{file.name}: {b}", file=sys.stderr)
    shown = set(re.findall(r'"([a-z0-9_]+)"', (HERE.parent / "docs/icon-list.md").read_text()))
    if lost := sorted(set(icons) - shown):
        wrong = True
        print(f"docs/icon-list.md: doesn't show {', '.join(lost)}", file=sys.stderr)
    if wrong:
        return 1
    rows = "".join(f'    ("{k}", r##"{v}"##),\n' for k, v in icons.items())
    text = f"""// Written by icons/build.py. Change the SVG files there and run it again.

/// Neutral icons, drawn for this project on a 24px grid. Sorted by name.
#[rustfmt::skip]
pub const GLYPHS: &[(&str, &str)] = &[
{rows}];

pub fn glyph(name: &str) -> &'static str {{
    GLYPHS.binary_search_by(|g| g.0.cmp(name)).map_or("", |i| GLYPHS[i].1)
}}
"""
    if "--check" in sys.argv:
        if OUT.read_text() != text:
            print("the icons in the program are out of date, so run icons/build.py", file=sys.stderr)
            return 1
    else:
        OUT.write_text(text)
    print(f"{len(icons)} icons")
    return 0


if __name__ == "__main__":
    sys.exit(main())
