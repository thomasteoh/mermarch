#!/usr/bin/env bash
# Runs a command, and if it fails puts the end of what it said on the run's
# page. The full log needs a GitHub account to read.
#   ci/try.sh COMMAND...
set -uo pipefail
said=$(mktemp); trap 'rm -f "$said"' EXIT
"$@" 2>&1 | tee "$said"
code=${PIPESTATUS[0]}
[ "$code" = 0 ] || tail -25 "$said" | cut -c1-300 | awk 'BEGIN { printf "::error::" } { gsub(/%/, "%25"); printf "%s%%0A", $0 } END { print "" }'
exit "$code"
