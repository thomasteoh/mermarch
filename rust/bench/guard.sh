#!/bin/sh
# Fails if a step got over 10% slower than the last saved times.
# Times only compare on one machine, so they stay out of git.
#   bench/guard.sh --save   keep this build's times
#   bench/guard.sh          compare with them
set -e
cd "$(dirname "$0")/.."
bin=target/release/mermarch
mkdir -p target/speed
for f in small large; do
    old=target/speed/$f.json
    if [ "$1" = --save ]; then
        $bin bench bench/$f.mermarch --json > "$old"
    elif [ -f "$old" ]; then
        $bin bench bench/$f.mermarch --against "$old"
    else
        echo "no saved times, run bench/guard.sh --save on the build to compare with" >&2
        exit 2
    fi
done
