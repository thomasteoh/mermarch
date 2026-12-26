"""Fills in the front page: its demo, its code sample and what the checker says."""
import json, os, re, subprocess
from pathlib import Path

out, program = os.environ["OUT"], os.environ["MERMARCH"]


def coloured(path):
    page = subprocess.run(["pandoc", "-f", "markdown", "-t", "html", "--syntax-definition", "mermarch.xml"],
                          input=f"```mermarch\n{open(path).read()}```\n", capture_output=True, text=True, check=True)
    return page.stdout.strip()


said = subprocess.run([program, "check", "check.mermarch"], capture_output=True, text=True)
assert said.returncode == 1 and "holds personal data in gold" in said.stderr, said
escape = lambda s: s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
labels = {"1-platform": "A platform", "2-rules": "A broken rule", "3-loops": "Loops"}
examples = {labels[p.stem]: p.read_text() for p in sorted(Path("demo").glob("*.mermarch"))}
fill = {
    "TABS": "".join(f'<button type="button" aria-pressed="{str(not i).lower()}">{n}</button>' for i, n in enumerate(examples)),
    "FIRST": escape(next(iter(examples.values()))),
    # "</script>" in an example would end the element early.
    "EXAMPLES": json.dumps(examples).replace("<", "\\u003c"),
    "CHECK": f'<div>{coloured("check.mermarch")}<pre class="says">$ mermarch check orders.mermarch\n{escape(said.stderr.strip()).replace("check.mermarch", "orders.mermarch")}</pre></div>',
    "VERSION": os.environ["VERSION"],
    "REPO": os.environ["REPO"],
    "SITE": os.environ["SITE"],
}
page = re.sub(r"@([A-Z_]+)@", lambda m: fill[m[1]], open("index.html").read())
open(f"{out}/index.html", "w").write(page)
