#!/bin/sh
# Installs a build tool at a pinned version, after checking its checksum.
#   ci/tools.sh FOLDER TOOL...
# To update one, change its version and checksum here.
set -eu
to=$1; shift
mkdir -p "$to"
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT

get() { # url, checksum, path inside the archive
    curl -sSfL --retry 3 -o "$work/a.tar.gz" "$1"
    echo "$2  $work/a.tar.gz" | sha256sum -c - >/dev/null
    tar xzf "$work/a.tar.gz" -C "$work"
    install -m 755 "$work/$3" "$to/"
}

for tool; do
    case $tool in
    cargo-deny)
        n=cargo-deny-0.22.3-x86_64-unknown-linux-musl
        get "https://github.com/EmbarkStudios/cargo-deny/releases/download/0.22.3/$n.tar.gz" \
            f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c "$n/cargo-deny" ;;
    cargo-about)
        n=cargo-about-0.9.3-x86_64-unknown-linux-musl
        get "https://github.com/EmbarkStudios/cargo-about/releases/download/0.9.3/$n.tar.gz" \
            3ad1e94ea1e63d69d1961f4fb15ccbbe9575d906111f96d2cb4dce6df48f71b4 "$n/cargo-about" ;;
    actionlint)
        get "https://github.com/rhysd/actionlint/releases/download/v1.7.12/actionlint_1.7.12_linux_amd64.tar.gz" \
            8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8 actionlint ;;
    pandoc)
        get "https://github.com/jgm/pandoc/releases/download/3.15/pandoc-3.15-linux-amd64.tar.gz" \
            b1b952cf00581713d9141f571b1855bc40fc766061ea97e51bba6f48efa0ddac pandoc-3.15/bin/pandoc ;;
    *) echo "no tool called $tool" >&2; exit 2 ;;
    esac
    echo "installed $tool"
done
