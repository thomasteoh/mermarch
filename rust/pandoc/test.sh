#!/bin/sh
# Checks that the filter keeps to what pandoc was told, and to the folder.
#   rust/pandoc/test.sh PROGRAM
set -eu
MERMARCH=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); export MERMARCH
filter=$(cd "$(dirname "$0")" && pwd)/mermarch.lua
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
cd "$work"; mkdir doc private
echo 'secret = app "Private words"' >private/s.mermarch
tick='```'

cat >doc/words.md <<M
$tick{.mermarch table=glossary caption="A <b>bold</b> caption"}
term revenue "Revenue" { means "Money \\\\input{/etc/hostname} <img src=x onerror=y>" }
$tick

$tick{.mermarch #fig caption="A <b>bold</b> caption"}
ref notes "Notes <img src=x onerror=y>"
a = app "A" { ref notes }
$tick
M
strict=markdown-raw_html-raw_tex-raw_attribute
fail() { echo "$1" >&2; exit 1; }
for from in markdown $strict; do
    pandoc doc/words.md -f "$from" -L "$filter" -t html >out.html
    if grep -q '<img src="*x' out.html; then fail "a drawing put HTML in the document, read as $from"; fi
    pandoc doc/words.md -f "$from" -L "$filter" -t latex >out.tex
    if grep -q '\\input{' out.tex; then fail "a drawing put TeX in the document, read as $from"; fi
done
# A caption is the document's own.
pandoc doc/words.md -f markdown -L "$filter" -t html | grep -q '<b>bold</b>' || fail "a caption lost its HTML"
if pandoc doc/words.md -f $strict -L "$filter" -t html | grep -q '<b>bold</b>'; then fail "a caption put HTML in the document"; fi

for dir in ../private "$work/private" sub/../../private; do
    printf '%s\n' "$tick{.mermarch dir=$dir}" 'include "s.mermarch"' "$tick" >doc/reach.md
    if (cd doc && pandoc reach.md -L "$filter" -t html) >out.html 2>err; then fail "a document read $dir"; fi
    grep -q 'has to be a folder below' err || fail "$(cat err)"
done
mkdir doc/sub; cp private/s.mermarch doc/sub/
printf '%s\n' "$tick{.mermarch dir=sub}" 'include "s.mermarch"' "$tick" >doc/reach.md
(cd doc && pandoc reach.md -L "$filter" -t html) >/dev/null
echo "the pandoc filter is right"
