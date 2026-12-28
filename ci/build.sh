#!/usr/bin/env bash
# Builds and packs the program for every system, on one Linux machine. zig
# stands in for each system's linker, so this needs no Mac and no Windows.
#   ci/build.sh NOTICES OUT [TARGET...]
# It needs zig and cargo-zigbuild, which `ci/tools.sh FOLDER zig cargo-zigbuild` installs.
set -euo pipefail
notices=$(realpath "$1"); mkdir -p "$2"; out=$(realpath "$2"); shift 2
targets=("$@")
[ $# -gt 0 ] || targets=(
    # The Linux ones carry their own C library, so they run on any distribution.
    x86_64-unknown-linux-musl aarch64-unknown-linux-musl
    aarch64-apple-darwin x86_64-apple-darwin
    x86_64-pc-windows-gnu
)
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(sh "$root/ci/version.sh")
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT

# The oldest macOS it runs on. Without this it's the newest one zig knows.
export MACOSX_DEPLOYMENT_TARGET=11.0

cd "$root/rust"
rustup toolchain install --no-self-update
rustup target add "${targets[@]}"
cargo zigbuild --release --locked -p mermarch "${targets[@]/#/--target=}"

for target in "${targets[@]}"; do
    name=mermarch-$version-$target; dir=$work/$name
    exe=mermarch; [[ $target != *windows* ]] || exe=mermarch.exe
    mkdir "$dir"
    if grep -aqF "$HOME/" "${CARGO_TARGET_DIR:-target}/$target/release/$exe"; then
        echo "the program for $target names a folder in $HOME, so trim-paths isn't working" >&2; exit 1
    fi
    cp "${CARGO_TARGET_DIR:-target}/$target/release/$exe" pandoc/mermarch.lua crates/render/fonts/OFL-1.1.txt \
        "$root/CHANGELOG.md" "$root/LICENSE" "$dir/"
    cp "$notices" "$dir/THIRD-PARTY.html"
    if [[ $target == *windows* ]]; then
        (cd "$work" && zip -qr "$out/$name.zip" "$name")
    else
        tar czf "$out/$name.tar.gz" -C "$work" "$name"
    fi
    echo "$name"
done
