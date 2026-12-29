#!/usr/bin/env bash
# Lists a checksum for every example in every view, so two systems can be
# compared. The drawings should be the same bytes everywhere.
#   ci/drawings.sh PROGRAM > list
set -euo pipefail
bin=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/../examples"
sum() { if command -v sha256sum >/dev/null; then sha256sum; else shasum -a 256; fi | cut -d' ' -f1; }
for f in *.mermarch; do
    for view in "" flow layers map board concepts entities matrix transit meaning; do
        extra=
        [ -z "$view" ] || extra="view $view"
        if [ "$view" = board ] && ! grep -q '^columns ' "$f"; then
            extra=$'columns "Now", "Next"\n'$extra
        fi
        for format in svg mermaid; do
            got=$(printf '%s\n%s\n' "$(cat "$f")" "$extra" | "$bin" render - --format $format 2>/dev/null | sum)
            echo "$f ${view:-written} $format $got"
        done
    done
done
