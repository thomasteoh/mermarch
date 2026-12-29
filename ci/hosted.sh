#!/usr/bin/env bash
# Adds the browser package of every release to the website, as js/0.2.0/, so a
# page can load a version that never changes.
#   ci/hosted.sh FOLDER
# GH_TOKEN is optional, and lets it ask GitHub more often.
set -euo pipefail
out=$1/js
api=${MERMARCH_API:-https://api.github.com/repos/thomasteoh/mermarch/releases?per_page=100}
auth=(); [ -z "${GH_TOKEN:-}" ] || auth=(-H "Authorization: Bearer $GH_TOKEN")
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
curl -fsSL --retry 3 "${auth[@]}" "$api" >"$work/list.json"
python3 - "$work/list.json" >"$work/found" <<'P'
import json, re, sys
for r in json.load(open(sys.argv[1])):
    for a in r["assets"]:
        m = re.fullmatch(r"mermarch-wasm-(\d+\.\d+\.\d+)\.tgz", a["name"])
        if m and not r["draft"] and not r["prerelease"]:
            print(m[1], a["name"], a["browser_download_url"], next(s["browser_download_url"] for s in r["assets"] if s["name"] == "SHA256SUMS"))
P
while read -r version name url sums; do
    curl -fsSL --retry 3 -o "$work/$name" "$url"
    curl -fsSL --retry 3 -o "$work/sums" "$sums"
    (cd "$work" && grep -F "  $name" sums | sha256sum --check --strict --quiet) || { echo "$name isn't the file that was released" >&2; exit 1; }
    mkdir -p "$out/$version"
    tar xzf "$work/$name" -C "$out/$version" --strip-components 1
    echo "js/$version"
done <"$work/found"
