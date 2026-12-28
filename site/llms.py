"""Writes llms.txt, which tells an AI agent what there is to read, and what to read first."""
import os, re, sys
from pathlib import Path

folders = [Path(p) for p in sys.argv[1:]]
raw = os.environ["REPO"].replace("github.com", "raw.githubusercontent.com") + "/main/docs"
print(f"""# Mermarch

> Architecture diagrams as code. One text model of a system, drawn nine ways and checked against rules.

Read the guide first. It's the whole language on one page, about 3,500 tokens, and is enough to write most designs. `mermarch guide` prints the same page offline.

- [The language on one page]({os.environ["SITE"]}/guide.md)
""")
for line in open("pages.txt"):
    line = line.strip()
    if line.startswith("= "):
        print(f"\n## {line[2:]}\n")
    elif line and not line.startswith("#"):
        text = next(f / f"{line}.md" for f in folders if (f / f"{line}.md").exists()).read_text().splitlines()
        about = re.sub(r"\[([^]]*)\]\([^)]*\)", r"\1", text[2])
        where = f"{raw}/{line}.md" if line != "changes" else f"{raw.removesuffix('/docs')}/CHANGELOG.md"
        print(f"- [{text[0].removeprefix('# ')}]({where}): {about}")
