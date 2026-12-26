# tvdash on Fedora (Build & `.rpm` Upgrade)

## One-time prerequisites
```bash
sudo dnf install -y git gcc fontconfig-devel
cargo install cargo-generate-rpm
```

*(For first-time mpv/FFmpeg codecs and Brave setup, see [docs/fedora-install.txt](fedora-install.txt).)*

## Build, package, and upgrade

From the repository root:

```bash
git pull
cargo build --release --locked -j 1 -p tvdash
./packaging/rpm.sh
sudo dnf upgrade ./releases/tvdash-1.26.0-1.x86_64.rpm
```

For a fresh install:

```bash
sudo dnf install ./releases/tvdash-1.26.0-1.x86_64.rpm
```
