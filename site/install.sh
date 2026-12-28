#!/bin/sh
# Installs Mermarch on Linux or macOS.
#   MERMARCH_VERSION  a version such as 0.1.0, the latest release if not set
#   MERMARCH_DIR      where it goes, ~/.local/bin if not set
set -eu

main() {
    from=${MERMARCH_FROM:-https://github.com/thomasteoh/mermarch/releases}
    to=${MERMARCH_DIR:-$HOME/.local/bin}
    case $(uname -s) in
    Linux) system=unknown-linux-musl ;;
    Darwin) system=apple-darwin ;;
    *) stop "there's no build for $(uname -s). On Windows, download the zip from $from" ;;
    esac
    case $(uname -m) in
    x86_64 | amd64) chip=x86_64 ;;
    aarch64 | arm64) chip=aarch64 ;;
    *) stop "there's no build for $(uname -m)" ;;
    esac
    if [ -n "${MERMARCH_VERSION:-}" ]; then
        base=$from/download/v${MERMARCH_VERSION#v}
    else
        base=$from/latest/download
    fi
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    curl -fsSL -o "$work/SHA256SUMS" "$base/SHA256SUMS" || stop "couldn't download from $base"
    # The list of checksums also says which version this is.
    line=$(grep "$chip-$system.tar.gz\$" "$work/SHA256SUMS") || stop "that release has no build for $chip-$system"
    file=${line##* }
    curl -fsSL -o "$work/$file" "$base/$file" || stop "couldn't download $file"
    if command -v sha256sum >/dev/null; then got=$(sha256sum "$work/$file"); else got=$(shasum -a 256 "$work/$file"); fi
    [ "${got%% *}" = "${line%% *}" ] || stop "$file doesn't match its checksum, so nothing was installed"
    tar xzf "$work/$file" -C "$work"
    mkdir -p "$to"
    # Into place in one step, so a running copy isn't written over.
    cp "$work/${file%.tar.gz}/mermarch" "$to/.mermarch.new"
    chmod 755 "$to/.mermarch.new"
    mv "$to/.mermarch.new" "$to/mermarch"
    echo "Installed $("$to/mermarch" version) in $to"
    case ":$PATH:" in *":$to:"*) ;; *) echo "Run it as $to/mermarch, or add $to to your PATH" ;; esac
}

stop() {
    echo "mermarch: $1" >&2
    exit 1
}

main
