#!/bin/sh
# Builds one page of the documentation, or says what's wrong with it.
#   site/page.sh NAME
# build.sh calls this for each page. On its own it's a quick check while writing.
set -eu
page=$1
cd "$(dirname "$0")"
root=$(cd .. && pwd)
out=${OUT:-$root/site/out}
if [ -z "${MERMARCH:-}" ]; then
    MERMARCH=$root/rust/target/debug/mermarch
fi
made=${MADE:-$root/site/none}
file=$root/docs/$page.md
[ -f "$file" ] || file=$made/$page.md
mkdir -p "$out/docs" "$out/figures"

# Every page gets a folder of its own, where its examples are saved and run.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R "$root"/examples/. "$work/"
mkdir "$work/.bin"
ln -s "$MERMARCH" "$work/.bin/mermarch"
export MERMARCH
title=$(sed -n '1s/^# //p' "$file")
about=$(sed -n '3s/[`*]//gp;3s/^/&/p' "$file" | head -1 | sed 's/\[\([^]]*\)\]([^)]*)/\1/g' | cut -c1-300)
python3 nav.py "$page" "$root/docs" "$made" >"$work/.nav.html"
PAGE=$page WORK=$work FIGURES=$out/figures pandoc "$file" -f markdown-implicit_figures -t html5 --template template.html \
    --lua-filter filter.lua --syntax-definition mermarch.xml --toc --toc-depth 3 \
    -M "pagetitle=$title" -M "description=$about" \
    -V "nav=$(sed '/<!--next-->/,$d' "$work/.nav.html")" -V "next=$(sed '1,/<!--next-->/d' "$work/.nav.html")" \
    -V "version=${VERSION:-draft}" -V "repo=${REPO:-https://github.com/thomasteoh/mermarch}" -V "site=${SITE:-}" -o "$out/docs/$page.html"
