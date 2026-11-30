#!/usr/bin/env bash
# Pack tvdash into a Debian/Ubuntu .deb package:
#
#   packaging/deb.sh             → dist/tvdash_<version>-1_amd64.deb
#   packaging/deb.sh --host      build with this machine's toolchain instead of a container
#
# By default the build runs in a Debian 12 container (podman, or docker), so the
# binary links against glibc 2.36 and runs on Ubuntu 24.04+, Linux Mint 22+,
# Pop!_OS 24.04+ and Debian 12+. A build on Fedora itself links a newer glibc
# and won't start on those. --host is for when you're already on Debian/Ubuntu.
#
# On the destination machine:
#   sudo apt install ./tvdash_<version>-1_amd64.deb
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(dirname "$here")"
image="docker.io/library/rust:1-bookworm"
out="$repo/dist"
mkdir -p "$out"

# The build itself, run in the container (or on a Debian/Ubuntu host with --host).
# Its own target dir keeps it apart from the Fedora build in target/release.
build() {
    export CARGO_TARGET_DIR="$repo/target/deb"
    if ! command -v cargo-deb >/dev/null 2>&1; then
        echo "Installing cargo-deb…"
        cargo install --locked cargo-deb
    fi
    cd "$repo"
    cargo deb -p tvdash -o "$out" -- -j 2
}

if [[ "${1:-}" == "--in-container" ]]; then
    apt-get update -qq
    apt-get install -y -qq --no-install-recommends pkg-config libfontconfig-dev dpkg-dev >/dev/null
    export PATH="$CARGO_HOME/bin:$PATH"
    build
    exit 0
fi

if [[ "${1:-}" == "--host" ]]; then
    if ! command -v dpkg-shlibdeps >/dev/null 2>&1; then
        echo "--host needs Debian/Ubuntu tools (dpkg-shlibdeps). Install: sudo apt install dpkg-dev" >&2
        exit 1
    fi
    build
else
    runtime="$(command -v podman || command -v docker || true)"
    if [[ -z "$runtime" ]]; then
        echo "Needs podman or docker (sudo dnf install podman), or run on Debian/Ubuntu with --host." >&2
        exit 1
    fi
    # Named volume caches the crate registry and cargo-deb between runs.
    # label=disable: let the container read the repo without relabelling it for SELinux.
    "$runtime" run --rm \
        --security-opt label=disable \
        -v "$repo:$repo" \
        -v tvdash-deb-cargo:/cache/cargo \
        -e CARGO_HOME=/cache/cargo \
        -e RUSTUP_HOME=/usr/local/rustup \
        -e PATH=/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin \
        -w "$repo" \
        "$image" \
        bash "$here/deb.sh" --in-container
fi

deb_file="$(ls -t "$out"/tvdash_*.deb 2>/dev/null | head -1 || true)"
if [[ -n "$deb_file" ]]; then
    echo "Wrote $deb_file"
    echo "Install on Ubuntu/Debian:  sudo apt install ./$(basename "$deb_file")"
fi
