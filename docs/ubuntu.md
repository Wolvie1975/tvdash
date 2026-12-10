# tvdash on Ubuntu / Debian (Build & `.deb` Install)

## Option A: Native build on Ubuntu / Debian

### One-time prerequisites
```bash
sudo apt update
sudo apt install -y git gcc pkg-config libfontconfig-dev dpkg-dev
```
(`packaging/deb.sh --host` installs `cargo-deb` automatically if needed.)

### Build, package, and install / upgrade
From the repository root:

```bash
git pull
./packaging/deb.sh --host
cp dist/tvdash_1.13.0-1_amd64.deb releases/
sudo apt install ./releases/tvdash_1.13.0-1_amd64.deb
```

---

## Option B: Container build from Fedora (for Ubuntu 24.04+ / Debian 12+)

Building on Fedora directly links against a newer glibc that won't run on Ubuntu 24.04+ or Debian 12+. Run `packaging/deb.sh` without `--host` to build inside a Debian 12 container (`podman` or `docker`):

```bash
./packaging/deb.sh
cp dist/tvdash_1.13.0-1_amd64.deb releases/
```

Then copy `releases/tvdash_1.13.0-1_amd64.deb` to the Ubuntu/Debian machine and install:

```bash
sudo apt install ./tvdash_1.13.0-1_amd64.deb
```
