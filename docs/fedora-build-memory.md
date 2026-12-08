# Fedora Build & Test Memory Setup (Avoiding OOM Crashes)

Compiling and linking `tvdash` (4+ Slint UIs via `slint-build`, `tokio`, `reqwest`, `lettre`/`aws-lc-rs`, `glow`, `winit`) can spike `rustc` to ~6.4 GB RSS and cause GNU `ld` to use several GB more. On a 15–16 GiB Fedora machine whose only default swap is in-RAM zram (`/dev/zram0`), running `cargo test` or `cargo run` inside an IDE can trigger the Linux OOM killer.

## 1. Use `mold` + lighter dev debuginfo (`~/.cargo/config.toml`)

Install `mold` (`gcc` supports `-fuse-ld=mold` directly on Fedora, no `clang` needed):

```bash
sudo dnf install mold
```

Create `~/.cargo/config.toml` to use `mold` and `line-tables-only` debuginfo in dev/test builds (keeps file + line numbers in panic backtraces while cutting linker RAM):

```bash
mkdir -p ~/.cargo && cat << 'EOF' > ~/.cargo/config.toml
[target.x86_64-unknown-linux-gnu]
rustflags = ["-C", "link-arg=-fuse-ld=mold"]

[profile.dev]
debug = "line-tables-only"
EOF
```

## 2. Add a 16 GB Btrfs disk swapfile

Fedora's default `/` filesystem is **Btrfs** (`compress=zstd:1`), so a plain `fallocate` swapfile will be rejected by `swapon`. Use `btrfs filesystem mkswapfile`, which handles `NOCOW` and uncompressed allocation:

```bash
sudo btrfs filesystem mkswapfile --size 16g /swapfile
sudo swapon /swapfile
swapon --show
```

Persist it across reboots with `pri=10` so fast zram (`pri=100`) stays primary and spills to `/swapfile` only during heavy build spikes:

```bash
echo '/swapfile none swap defaults,pri=10 0 0' | sudo tee -a /etc/fstab
```

## 3. Keep Cargo parallelism & UI features lean

- Run tests per crate with `-j 2` (or `-j 1` if memory is tight):
  ```bash
  cargo test -j 2 -p tvdash-core
  cargo test -j 2 -p tvdash -- --test-threads=1
  ```
- When iterating on a single UI, build only that feature:
  ```bash
  cargo run -j 2 -p tvdash --no-default-features --features ui-float -- --windowed --layout tv
  ```
