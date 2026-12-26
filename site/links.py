"""Fails if a page links to a file or a heading that isn't there."""
import sys
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit

root = Path(sys.argv[1]).resolve()


class Page(HTMLParser):
    def __init__(self, path):
        super().__init__()
        self.ids, self.links = set(), []
        self.feed(path.read_text())

    def handle_starttag(self, tag, attrs):
        for k, v in attrs:
            if k == "id":
                self.ids.add(v)
            elif k in ("href", "src") and v:
                self.links.append(v)


pages = {p: Page(p) for p in root.rglob("*.html") if p.parent.name != "figures"}
bad = []
for path, page in pages.items():
    for link in page.links:
        to = urlsplit(link)
        if to.scheme or to.netloc:
            continue
        file = (path.parent / unquote(to.path)).resolve() if to.path else path
        if not file.is_file() or root not in file.parents:
            bad.append(f"{path.relative_to(root)}: no file for {link}")
        elif to.fragment and file in pages and file.parent.name != "play" and unquote(to.fragment) not in pages[file].ids:
            bad.append(f"{path.relative_to(root)}: no heading for {link}")
print("\n".join(bad) or f"{len(pages)} pages, every link works")
sys.exit(bool(bad))
