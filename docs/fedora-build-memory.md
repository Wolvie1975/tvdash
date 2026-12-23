# Fedora Build & Test Memory Setup (Avoiding OOM Crashes)

Personal notes for building `tvdash` on my Fedora machine. For the Pop!_OS machine see [popos-build-memory.md](popos-build-memory.md).

Compiling and linking `tvdash` (5 Slint UIs by default via `slint-build`, plus `tokio`, `reqwest`, `lettre`/`aws-lc-rs`, `glow`, `winit`) was measured spiking `rustc` to ~6.4 GB RSS, with GNU `ld` using several GB more. On a 15–16 GiB Fedora machine whose only default swap is in-RAM zram (`/dev/zram0`), running `cargo test` or `cargo run` inside an IDE can get the build, or the whole IDE, killed.

## 0. Check what did the killing

Fedora has two killers, and they behave differently:

```bash
journalctl -b -u systemd-oomd | grep -i kill   # systemd-oomd: kills the whole app scope (e.g. the IDE)
sudo dmesg | grep -iE 'out of memory|oom-kill'  # kernel OOM killer: kills the single largest process
```

`systemd-oomd` acts on memory/swap *pressure*, so it can fire before RAM is actually full. Adding disk swap (section 2) and capping parallelism (section 3) helps with both.

## 1. Use `mold` + lighter dev debuginfo (`~/.cargo/config.toml`)

Install `mold` (`gcc` supports `-fuse-ld=mold` directly on Fedora, no `clang` needed):

```bash
sudo dnf install mold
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

## 2. Add a 16 GB Btrfs disk swapfile

Fedora's default `/` filesystem is **Btrfs** (`compress=zstd:1`), so a plain `fallocate` swapfile will be rejected by `swapon`. Use `btrfs filesystem mkswapfile`, which handles `NOCOW` and uncompressed allocation:

```bash
sudo btrfs filesystem mkswapfile --size 16g /swapfile
sudo swapon /swapfile
swapon --show   # expect /dev/zram0 (prio 100) and /swapfile (prio 10)
```

Persist it across reboots with `pri=10` so fast zram (`pri=100`) stays primary and spills to `/swapfile` only during heavy build spikes:

```bash
echo '/swapfile none swap defaults,pri=10 0 0' | sudo tee -a /etc/fstab
```

> Caveat: an active swapfile inside the root subvolume makes Btrfs snapshots of `/` fail. If I ever start using snapper/Timeshift, move it to its own subvolume (`sudo btrfs subvolume create /var/swap`, swapfile at `/var/swap/swapfile`).

## 3. Keep Cargo parallelism & UI features lean

- Compile one crate at a time. As of v1.23.0 (8 UIs, 82 MB of generated Rust) each `rustc` on the app crate needs up to about 13 GB of RAM + swap (12 GB without debug info, so turning that off barely helps), and `cargo test` compiles that code several times (app, app tests, examples). On 2026-12-23 three at once had reached ~26 GB when the kernel ran out and VS Code went down on an 11 GB machine with 24 GB of swap. `.cargo/config.toml` in the repo root sets this:
  ```toml
  [build]
  jobs = 1
  ```
  Don't pass `-j 2` or higher for the app crate; it overrides the limit. It's fine for the small crates.
- `--test-threads=1` on the app crate is also for memory, not because tests share state:
  ```bash
  cargo test -j 2 -p tvdash-core
  cargo test -p tvdash -- --test-threads=1
  ```
- Most of my iteration is UI work, so build only the UI being worked on. Swap `ui-float` for any of `ui-classic`, `ui-ps5`, `ui-orbit`, `ui-float`, `ui-deck`, `ui-blades`:
  ```bash
  cargo run -p tvdash --no-default-features --features ui-float -- --windowed --layout tv
  ```

## 4. Rein in rust-analyzer

In the IDE, rust-analyzer runs its own `cargo check` with all default features, in parallel with any build I start, and holds a lot of memory itself. In VS Code `settings.json` (workspace or user):

```jsonc
{
  "rust-analyzer.cargo.noDefaultFeatures": true,
  "rust-analyzer.cargo.features": ["ui-float"],
  "rust-analyzer.check.extraArgs": ["-j", "1"],
  "rust-analyzer.numThreads": 2
}
```

Set the feature list to the UI currently being worked on (same names as section 3).
