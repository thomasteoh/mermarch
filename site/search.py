"""Writes what the search box looks through: every heading, and the words under it."""
import json, re, sys
from html.parser import HTMLParser
from pathlib import Path

out = Path(sys.argv[1])


class Page(HTMLParser):
    def __init__(self, file):
        super().__init__()
        self.file, self.found, self.skip, self.inside, self.heading = file, [], 0, False, False

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if tag == "main":
            self.inside = True
        if not self.inside:
            return
        if tag in ("h1", "h2", "h3"):
            # The first entry of a page is the page.
            self.found.append([self.file + ("" if tag == "h1" else "#" + a.get("id", "")), "", ""])
            self.heading = True
        if tag in ("nav", "script"):
            self.skip += 1

    def handle_endtag(self, tag):
        if tag == "main":
            self.inside = False
        if tag in ("h1", "h2", "h3"):
            self.heading = False
        if tag in ("nav", "script") and self.skip:
            self.skip -= 1

    def handle_data(self, data):
        if self.inside and self.found and not self.skip:
            self.found[-1][1 if self.heading else 2] += data if self.heading else data + " "


all = []
for f in sorted((out / "docs").glob("*.html")):
    p = Page(f.name)
    p.feed(f.read_text())
    title = p.found[0][1].strip()
    for at, heading, words in p.found:
        all.append([at, title, heading.strip(), re.sub(r"\s+", " ", words).strip()[:1500]])
(out / "search.json").write_text(json.dumps(all, ensure_ascii=False, separators=(",", ":")))
