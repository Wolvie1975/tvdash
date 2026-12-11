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
cargo build --release -j 2
./packaging/rpm.sh
cp dist/tvdash-1.15.1-1.x86_64.rpm releases/
sudo dnf upgrade ./releases/tvdash-1.15.1-1.x86_64.rpm
```

For a fresh install:

```bash
sudo dnf install ./releases/tvdash-1.15.1-1.x86_64.rpm
```
