#!/usr/bin/env python3
"""Packs the live editor and Mermarch itself into one HTML file, which opens
from a disk or a USB stick with no server and no network.

    crates/wasm/portable.py VERSION OUT
"""
import base64, gzip, re, sys
from pathlib import Path

version, out = sys.argv[1:]
here = Path(__file__).parent
read = lambda name: (here / name).read_text()


def swap(text, old, new):
    assert text.count(old) == 1, f"the editor has changed: {old}"
    return text.replace(old, new)


tool = re.sub(r"^export ", "", read("js/mermarch.js"), flags=re.M)
editor = swap(read("sample/editor.js"), 'import { load } from "../js/mermarch.js";\n', "")
editor = swap(editor, "await load()", "await load(await inside())")
unpack = """
async function inside() {
  const packed = Uint8Array.from(atob(document.getElementById("packed").textContent), (c) => c.charCodeAt(0));
  return new Response(new Blob([packed]).stream().pipeThrough(new DecompressionStream("gzip"))).arrayBuffer();
}
"""
script = f"{tool}\n{unpack}\n{editor}"
assert "</script" not in script
page = read("sample/index.html")
page = swap(page, "script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'; style-src 'self' 'unsafe-inline'", "script-src 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'unsafe-inline'")
page = swap(page, "<title>Mermarch live editor</title>", f"<title>Mermarch {version}</title>")
page = swap(page, '<link rel="stylesheet" href="editor.css">', f"<style>\n{read('sample/editor.css')}</style>")
page = swap(page, '<script type="module" src="editor.js"></script>\n', "")
page = swap(page, "<h1>Mermarch</h1>", f"<h1>Mermarch {version}</h1>")
wasm = base64.b64encode(gzip.compress((here / "js/mermarch.wasm").read_bytes(), 9, mtime=0)).decode()
page = swap(page, "</body>", f'<script type="text/plain" id="packed">{wasm}</script>\n<script type="module">\n{script}</script>\n</body>')
Path(out).write_text(page)
