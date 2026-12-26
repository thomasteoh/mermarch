"""Writes the page of built-in kinds from the file that defines them."""
import re, sys

text = open(sys.argv[1]).read()
found = re.findall(r"^kind ([\w.]+)(?: : ([\w.]+))?(?: \{\n(.*?)^\})?", text, re.M | re.S)
assert len(found) == len(re.findall(r"^kind ", text, re.M)) > 50


def settings(body):
    lines = (line.split("#")[0].strip() for line in body.splitlines())
    return ", ".join("`" + re.sub(r"\s*\{.*", "", line) + "`" for line in lines if line)


print("# Kinds\n")
print("These come with Mermarch. A kind takes the settings of the one it's based on, and [your own kinds](own-kinds.md) can be based on any of them.\n")
print("No kind has a default value, because a drawing shouldn't claim what nobody wrote.\n")
everything = next(b for k, _, b in found if k == "any")
print(f"Every kind has {settings(everything)}.\n")
for heading, vendor in (("Core", False), ("Azure", True)):
    print(f"## {heading}\n\n| Kind | Based on | Settings of its own |\n|---|---|---|")
    for kind, base, body in found:
        if kind != "any" and kind.startswith("azure.") == vendor:
            print(f"| `{kind}` | {f'`{base}`' if base else ''} | {settings(body).replace('|', chr(92) + '|')} |")
    print()
