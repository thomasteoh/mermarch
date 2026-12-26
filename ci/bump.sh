#!/bin/sh
# Gets the files ready for a release. It changes nothing in git.
#   ci/bump.sh 0.2.0
set -eu
new=${1:?name a version, such as 0.2.0}
echo "$new" | grep -Eqx '[0-9]+\.[0-9]+\.[0-9]+' || { echo "$new isn't a version like 0.2.0" >&2; exit 2; }
cd "$(dirname "$0")/.."
grep -q '^## Unreleased$' CHANGELOG.md || { echo "CHANGELOG.md has no Unreleased section" >&2; exit 1; }
[ -n "$(sh ci/notes.sh Unreleased)" ] || { echo "write what changed under Unreleased in CHANGELOG.md first" >&2; exit 1; }
old=$(sh ci/version.sh)
sed -i.bak "s/^version = \"$old\"/version = \"$new\"/" rust/Cargo.toml
sed -i.bak "s/\"version\": \"$old\"/\"version\": \"$new\"/" rust/crates/wasm/js/package.json
sed -i.bak "s/^## Unreleased\$/## Unreleased\\
\\
## $new, $(date +%F)/" CHANGELOG.md
rm -f rust/Cargo.toml.bak rust/crates/wasm/js/package.json.bak CHANGELOG.md.bak
(cd rust && cargo update --workspace --offline --quiet)
sh ci/version.sh >/dev/null
echo "Now $new, was $old. Review the diff, merge it, then tag that commit v$new-rc.1 or v$new."
