#!/usr/bin/env bash
# Packs a built program with its filter, notices and licences.
#   ci/package.sh TARGET NOTICES OUT
set -euo pipefail
target=$1; notices=$2; out=$3
root=$(cd "$(dirname "$0")/.." && pwd)
name=mermarch-$(sh "$root/ci/version.sh")-$target
work=$(mktemp -d); dir=$work/$name
mkdir -p "$dir" "$out"; out=$(cd "$out" && pwd)
exe=mermarch; [[ $target == *windows* ]] && exe=mermarch.exe
cp "$root/rust/target/$target/release/$exe" "$dir/"
cp "$root/rust/pandoc/mermarch.lua" "$root/CHANGELOG.md" "$root/LICENSE" "$root/rust/crates/render/fonts/OFL-1.1.txt" "$dir/"
cp "$notices" "$dir/THIRD-PARTY.html"
if [[ $target == *windows* ]]; then
    (cd "$work" && 7z a -bso0 "$out/$name.zip" "$name")
else
    tar czf "$out/$name.tar.gz" -C "$work" "$name"
fi
rm -rf "$work"
ls "$out"
