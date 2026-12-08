# Pop!_OS Build & Test Memory Setup (Avoiding OOM Crashes)

Personal notes for building `tvdash` on my Pop!_OS 26.04 (Ubuntu-based) machine. For the Fedora machine see [fedora-build-memory.md](fedora-build-memory.md).

Compiling and linking `tvdash` (5 Slint UIs by default via `slint-build`, plus `tokio`, `reqwest`, `lettre`/`aws-lc-rs`, `glow`, `winit`) was measured spiking `rustc` to ~6.4 GB RSS, with GNU `ld` using several GB more. With 15 GiB of RAM and in-RAM zram (`/dev/zram0`) as the primary swap, running `cargo test` or `cargo run` inside an IDE can get the build, or the IDE, killed.

## Prerequisites

Slint needs fontconfig headers and `pkg-config` to build (the Ubuntu equivalent of the README's `dnf install fontconfig-devel`):

```bash
sudo apt install pkg-config libfontconfig-dev
```

## 0. Check what did the killing

`systemd-oomd` and `earlyoom` are both inactive on this machine, so the only killer is the kernel OOM killer. It kills the process with the highest OOM score, which is usually `rustc`/`ld` but can be the IDE:

```bash
journalctl -k -b | grep -iE 'out of memory|oom-kill'    # this boot
journalctl -k -b -1 | grep -iE 'out of memory|oom-kill' # previous boot, if the machine froze/rebooted
```

## 1. Use `mold` + lighter dev debuginfo (`~/.cargo/config.toml`)

Install `mold` (`gcc` supports `-fuse-ld=mold` directly, no `clang` needed):

```bash
sudo apt install mold
```

Add the following to `~/.cargo/config.toml` (merge by hand if the file already exists; don't overwrite it). It applies to **all** Rust projects on this machine:

```toml
[target.x86_64-unknown-linux-gnu]
rustflags = ["-C", "link-arg=-fuse-ld=mold"]

[profile.dev]
debug = "line-tables-only"   # keeps file + line numbers in panic backtraces, cuts linker RAM
```

Notes:
- If `RUSTFLAGS` is set in the environment it **replaces** these rustflags, and mold silently isn't used.
- Changing rustflags or the debug level triggers one full rebuild.

Verify mold linked the binary:

```bash
readelf -p .comment target/debug/tvdash | grep -i mold
```

## 2. Disk swapfile behind zram

`/` is **ext4**, so a plain swapfile works. Pop!_OS already ships one: `/swapfile` (6.2 GB, `pri=10`) behind zram (`pri=1000`), so zram stays primary and the disk swapfile only takes spill-over during build spikes. Check:

```bash
swapon --show   # expect /dev/zram0 (prio 1000) and /swapfile (prio 10)
```

To grow it to 16 GB (the existing `/etc/fstab` entry, `/swapfile none swap sw,pri=10 0 0`, stays as is):

```bash
sudo swapoff /swapfile
sudo fallocate -l 16G /swapfile
sudo chmod 600 /swapfile
sudo mkswap /swapfile
sudo swapon /swapfile
swapon --show
```

## 3. Keep Cargo parallelism & UI features lean

- Run tests per crate with `-j 2` (or `-j 1` if memory is tight). `--test-threads=1` on the app crate is also for memory, not because tests share state:
  ```bash
  cargo test -j 2 -p tvdash-core
  cargo test -j 2 -p tvdash -- --test-threads=1
  ```
- Most of my iteration is UI work, so build only the UI being worked on. Swap `ui-float` for any of `ui-classic`, `ui-ps5`, `ui-orbit`, `ui-float`, `ui-deck`, `ui-blades`:
  ```bash
  cargo run -j 2 -p tvdash --no-default-features --features ui-float -- --windowed --layout tv
  ```

## 4. Rein in rust-analyzer

In the IDE, rust-analyzer runs its own `cargo check` with all default features, in parallel with any build I start, and holds a lot of memory itself. In VS Code `settings.json` (workspace or user):

```jsonc
{
  "rust-analyzer.cargo.noDefaultFeatures": true,
  "rust-analyzer.cargo.features": ["ui-float"],
  "rust-analyzer.check.extraArgs": ["-j", "2"],
  "rust-analyzer.numThreads": 2
}
```

Set the feature list to the UI currently being worked on (same names as section 3).
