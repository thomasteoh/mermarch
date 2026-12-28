#!/bin/sh
# Builds the website into site/out.
#   site/build.sh [NOTICES]
# NOTICES is the page `cargo about` makes. Without it, that page says so.
# It uses pandoc and the debug program, or the one MERMARCH names.
set -eu
notices=${1:-}
[ -z "$notices" ] || notices=$(cd "$(dirname "$notices")" && pwd)/$(basename "$notices")
cd "$(dirname "$0")"
root=$(cd .. && pwd)
out=$root/site/out
repo=https://github.com/thomasteoh/mermarch
site=https://thomasteoh.github.io/mermarch
version=$(sh "$root/ci/version.sh")
MERMARCH=${MERMARCH:-$root/rust/target/debug/mermarch}
EXAMPLES=$root/examples
export MERMARCH EXAMPLES

rm -rf "$out"
mkdir -p "$out/docs" "$out/figures" "$out/fonts" "$out/play" "$out/js" "$out/examples"
cp style.css demo.js search.js menu.js install.sh "$out/"
cp "$root"/brand/*.svg "$root"/brand/*.png "$out/"
cp "$root"/rust/crates/render/fonts/* "$out/fonts/"
cp "$root"/rust/crates/wasm/sample/* "$out/play/"
sed -i.bak 's#<h1>Mermarch</h1>#<h1><a href="../index.html">Mermarch</a> playground</h1>#' "$out/play/index.html"
rm "$out/play/index.html.bak"
cp "$root"/rust/crates/wasm/js/*.js "$root"/rust/crates/wasm/js/mermarch.wasm "$out/js/"
python3 "$root/rust/crates/wasm/portable.py" "$version" "$out/mermarch-portable.html"
"$MERMARCH" guide -o "$out/guide.md"
if [ -n "$notices" ]; then
    sed 's#<code>OFL-1.1.txt</code>#<a href="fonts/OFL-1.1.txt">OFL-1.1.txt</a>#' "$notices" >"$out/third-party.html"
else
    echo '<!doctype html><title>Third-party software</title><p>This build has no notices.' >"$out/third-party.html"
fi

# These pages come from the files they describe.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# This one is kept in docs too, for people who read them on GitHub.
python3 kinds.py "$root/rust/crates/core/kinds/core.mermarch" >"$work/kinds.md"
cmp "$work/kinds.md" "$root/docs/kinds.md" || { echo "docs/kinds.md is old. Run: python3 site/kinds.py rust/crates/core/kinds/core.mermarch > docs/kinds.md" >&2; exit 1; }
sed 's/^# Changelog$/# What changed/' "$root/CHANGELOG.md" >"$work/changes.md"

pages=$(sed '/^[=#]/d;/^$/d' pages.txt)
for page in $pages; do
    [ -f "$root/docs/$page.md" ] || [ -f "$work/$page.md" ] || { echo "site/pages.txt lists $page, which isn't in docs" >&2; exit 1; }
done
for f in "$root"/docs/*.md; do
    printf '%s\n' "$pages" | grep -qx "$(basename "$f" .md)" || { echo "site/pages.txt doesn't list $(basename "$f")" >&2; exit 1; }
done
export OUT="$out" MADE="$work" VERSION="$version" REPO="$repo" SITE="$site"
printf '%s\n' "$pages" | xargs -P 4 -n 1 ./page.sh
python3 search.py "$out"
python3 llms.py "$root/docs" "$work" >"$out/llms.txt"

# The front page.
"$MERMARCH" render demo/1-platform.mermarch -o "$out/figures/demo.svg"
# The demo draws the others in the browser, so check here that they work.
for f in demo/*.mermarch; do "$MERMARCH" render "$f" -o "$out/check.svg"; done
rm "$out/check.svg"
for v in layers map matrix; do
    printf 'include "company.mermarch"\nview %s\n' "$v" | "$MERMARCH" render - --dir "$EXAMPLES" --format svg >"$out/figures/home-$v.svg"
done
printf 'include "company.mermarch"\nfocus finance.revenue\nhops 1\n' | "$MERMARCH" render - --dir "$EXAMPLES" --format svg >"$out/figures/home-focus.svg"
"$MERMARCH" render "$EXAMPLES/company.mermarch" -o "$out/figures/home.html"
python3 front.py

# The sample report goes through the same filter that people use.
pandoc "$EXAMPLES/report.md" -s --embed-resources --resource-path "$EXAMPLES" --lua-filter "$root/rust/pandoc/mermarch.lua" -o "$out/examples/report.html"

# A missing page can be at any depth, so its links start from the site's root.
sed "s#@SITE@#$site#g" 404.html >"$out/404.html"
(
    echo "$site/"
    echo "$site/play/index.html"
    for page in $pages; do echo "$site/docs/$page.html"; done
) >"$out/sitemap.txt"

python3 links.py "$out"
