#!/usr/bin/env bash
# Pack the release build into a CachyOS / Arch Linux .pkg.tar.zst package:
#
#   packaging/arch.sh          → dist/tvdash-<version>-1-<arch>.pkg.tar.zst
#
# Requires: base-devel (makepkg)
# On the destination CachyOS / Arch machine:
#   sudo pacman -U ./tvdash-<version>-1-x86_64.pkg.tar.zst
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(dirname "$here")"
bin="$repo/target/release/tvdash"
if [[ ! -x "$bin" ]]; then
    echo "No release build at $bin. Build it first:  cargo build --release -j 2" >&2
    exit 1
fi

if ! command -v makepkg >/dev/null 2>&1; then
    echo "makepkg not found. Install it with:  sudo pacman -S base-devel" >&2
    exit 1
fi

version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$repo/Cargo.toml" | head -1)"
if [[ -z "$version" ]]; then
    echo "Could not read workspace version from $repo/Cargo.toml" >&2
    exit 1
fi

out="$repo/dist"
mkdir -p "$out"

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT

sed "s/^pkgver=.*/pkgver=$version/" "$here/arch/PKGBUILD" > "$stage/PKGBUILD"

(
    cd "$stage"
    TVDASH_REPO="$repo" PKGDEST="$out" PKGEXT=".pkg.tar.zst" makepkg -f -d
)

pkg_file="$(ls -t "$out"/tvdash-"$version"-*.pkg.tar.zst 2>/dev/null | head -1 || true)"
if [[ -n "$pkg_file" ]]; then
    echo "Wrote $pkg_file"
    echo "Install on CachyOS / Arch:  sudo pacman -U $pkg_file"
fi
