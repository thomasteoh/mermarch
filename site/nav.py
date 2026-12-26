"""Writes the list of pages for one page, then its links to the ones beside it."""
import html, os, sys
from pathlib import Path

here, docs, made = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])


def title(name):
    for folder in (docs, made):
        if (folder / f"{name}.md").exists():
            return (folder / f"{name}.md").open().readline().removeprefix("# ").strip()


sections, order = [], []
for line in open("pages.txt"):
    line = line.strip()
    if line.startswith("= "):
        sections.append((line[2:], []))
    elif line and not line.startswith("#"):
        # A page nobody has written yet isn't linked. build.sh fails on one.
        if title(line):
            sections[-1][1].append(line)
            order.append(line)
for name, pages in sections:
    if not pages:
        continue
    print(f"<details{' open' if here in pages else ''}><summary>{html.escape(name)}</summary><ul>")
    for p in pages:
        now = ' aria-current="page"' if p == here else ""
        print(f'<li><a href="{p}.html"{now}>{html.escape(title(p))}</a></li>')
    print("</ul></details>")
print("<!--next-->")
i = order.index(here)
if i:
    print(f'<a href="{order[i - 1]}.html" rel="prev"><small>Before</small>{html.escape(title(order[i - 1]))}</a>')
if i + 1 < len(order):
    print(f'<a href="{order[i + 1]}.html" rel="next"><small>Next</small>{html.escape(title(order[i + 1]))}</a>')
