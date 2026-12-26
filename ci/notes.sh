#!/bin/sh
# Prints one version's section of the changelog, without its heading.
#   ci/notes.sh 0.1.0
cd "$(dirname "$0")/.." || exit 1
awk -v v="$1" '/^## /{on = ($2 == v || $2 == v ",")} on && !/^## /' CHANGELOG.md | sed '/./,$!d'
