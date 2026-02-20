# hdtools

`hdtools` is a high-impact Linux disk toolkit focused on what matters in real life:
fast diagnostics, clear health signals, media rescue, repair workflows, and controlled formatting.

It combines:
- A production-grade CLI for scripted and direct operations.
- A full-screen TUI for guided workflows.
- A desktop gallery app for reviewing recovered media.

If you need one tool to inspect, stress, validate, recover, and prep disks end-to-end, this is it.

## Why hdtools is different

- Device-first workflow: discover drives quickly, resolve aliases, and act fast.
- Deep checks, not shallow checks: SMART, surface scan, sequential throughput, random IOPS, and latency.
- Recovery built in: scan mounted partitions, validate magic bytes, copy to structured output folders.
- Real operator ergonomics: progress, live logs, severity-aware output, and consistent flows in CLI and TUI.
- Safe-by-default improvements: strong input validation and guardrails against invalid scan/bench parameters.

## Features

- Device discovery with model, serial, firmware, transport, block sizes, partitions, and mount info.
- SMART data parsing and health score calculation.
- Surface scan with bad block and slow block detection.
- Sequential and random read benchmark (throughput, IOPS, latency percentiles).
- Real-time temperature monitor with inline trend output.
- Consolidated JSON report generation.
- Media scan/copy workflow with magic-byte validation and per-category organization.
- Partition diagnosis and repair flow in TUI.
- Disk formatting workflow in TUI (with filesystem selection and multi-step confirmation).
- Post-recovery desktop browser (`hdtools-gallery`) with thumbnails and category tabs.

## Safety notes

- This tool operates on block devices. Use the correct device path.
- Some actions are read-only (`info`, `smart`, `scan`, `bench`, `temp`, `report`).
- Some actions are destructive (formatting) or modify filesystem state (repair/mount/unmount).
- Run destructive flows only if you are sure about target device selection.
- Prefer testing first on non-critical disks.

## Platform support

- Primary target: Linux.
- The current workflows rely on Linux tooling (`/sys`, `/proc/mounts`, `udisksctl`, `smartctl`, etc.).

## Requirements

- Rust toolchain (stable) and Cargo.
- Linux userland tools used by features in this project:
`smartctl`, `blkid`, `wipefs`, `parted`, `udisksctl`, `pkexec`, `mount`, `umount`,
`e2fsck`, `fsck.vfat`, `ntfsfix`, `xfs_repair`, `btrfs`, `mkfs.ext4`, `mkfs.vfat`,
`mkfs.ntfs`, `mkfs.exfat`, `mkfs.btrfs`, `mkfs.xfs`.

Optional but useful:
- `wl-copy` or `xclip` (copy logs from TUI).
- `xdg-open` (open output folders/gallery from TUI).

## Dependency install examples

Arch Linux:

```bash
sudo pacman -S --needed \
  rust cargo smartmontools util-linux parted udisks2 polkit \
  e2fsprogs dosfstools ntfs-3g exfatprogs btrfs-progs xfsprogs \
  wl-clipboard xclip xdg-utils
```

Debian/Ubuntu:

```bash
sudo apt update
sudo apt install -y \
  rustc cargo smartmontools util-linux parted udisks2 policykit-1 \
  e2fsprogs dosfstools ntfs-3g exfatprogs btrfs-progs xfsprogs \
  wl-clipboard xclip xdg-utils
```

Fedora:

```bash
sudo dnf install -y \
  rust cargo smartmontools util-linux parted udisks2 polkit \
  e2fsprogs dosfstools ntfs-3g exfatprogs btrfs-progs xfsprogs \
  wl-clipboard xclip xdg-utils
```

## Build

Debug build:

```bash
cargo build
```

Release build:

```bash
cargo build --release
```

Binaries:
- `target/release/hdtools`
- `target/release/hdtools-gallery`

## Quick start

List external disks:

```bash
hdtools info
```

List all disks:

```bash
hdtools info --all
```

Run TUI:

```bash
hdtools
```

Use explicit device:

```bash
hdtools smart /dev/sdb
```

If your environment requires elevated permissions for raw disk access:

```bash
sudo hdtools smart /dev/sdb
```

## CLI commands

`hdtools info [device] [--all]`
- Shows disk and partition metadata.
- Accepts `/dev/sdX`, `sdX`, `nvme0n1`, and alias names produced by discovery.

`hdtools smart <device>`
- Reads SMART data and prints health details.

`hdtools scan <device> [--block-size <KiB>]`
- Surface scan with bad/slow block detection.
- `--block-size` must be `>= 4` and multiple of `4` (KiB).
- Default: `1024` (1 MiB).

`hdtools bench <device> [--duration <sec>]`
- Runs sequential and random read benchmark.
- Default: `30` seconds.
- Includes guardrails for invalid durations and tiny devices.

`hdtools temp <device> [--interval <sec>]`
- Polls temperature in real time.
- Default: `2` seconds.

`hdtools report <device> [--output <file>]`
- Runs info + SMART + scan + benchmark and can save JSON output.

Example:

```bash
sudo hdtools report /dev/sdb --output hdtools-report.json
```

## TUI overview

Launch with:

```bash
hdtools
```

Main tabs:
- Disks
- Health (SMART)
- Scan
- Bench
- Temperature
- Report
- Media
- Repair
- Format
- Logs

Global navigation:
- `Tab` / `Shift+Tab` or arrow left/right to move between tabs.
- Number keys `1..0` jump directly to tabs.
- `q` to quit (except while blocking operations are active).
- `Ctrl+C` always forces exit.

## TUI key highlights

- Dashboard: `j/k` or arrow up/down to select disk, `r` reload devices.
- SMART: `r` refresh, `j/k` scroll.
- Scan: `Enter` start, `j/k` scroll.
- Bench: `Enter` start.
- Report: `Enter` start.
- Media:
`Enter` starts scan or copy (depending on phase), `d` toggle document inclusion before scan,
`Tab` cycles media category after scan, `o` opens output folder, `g` opens gallery, `r` resets flow.
- Repair:
`j/k` select partition, `Enter` start diagnose flow, `s` confirm repair, `n` cancel repair prompt, `r` reset/refresh.
- Format:
`Enter` starts formatting flow, `c` enters copy-only flow, triple confirmation required before format starts.
- Logs:
`c` copy logs to clipboard, `x` clear logs, `Home/End` jump.

## Media recovery pipeline

Media flow (inside TUI):
- Scans partitions in parallel.
- Skips system filesystems and known noise directories.
- Attempts auto-mount when needed.
- Validates file signatures (magic bytes) to reduce false positives.
- Copies output into:
`~/Documents/hdtools-midias/<MODEL_SERIAL>/{imagens,videos,audios,documentos}`

After copy, open gallery:

```bash
hdtools-gallery ~/Documents/hdtools-midias/<MODEL_SERIAL>
```

`hdtools-gallery` expects the category subfolders above and builds image thumbnails automatically.

## JSON reporting

`report --output <file>` writes a consolidated JSON payload with:
- Timestamp.
- Device metadata.
- SMART snapshot.
- Surface scan result.
- Benchmark result.

Useful for audit trails, support tickets, and regression tracking across disks.

## Development

Format:

```bash
cargo fmt
```

Tests:

```bash
cargo test
```

Lint (strict):

```bash
cargo clippy --all-targets -- -D warnings
```

## Troubleshooting

`smartctl not found`
- Install `smartmontools`.

`Permission denied` when reading device
- Run with `sudo` or ensure your user has required privileges.

`udisksctl` mount issues on NTFS
- Ensure `udisks2`, `ntfs-3g`/`ntfs3` support, and `polkit` are installed.

Format/repair tools missing
- Install the corresponding filesystem utilities listed in Requirements.

`wl-copy`/`xclip` not found
- Install one of them to enable log copy from TUI.

## Push to GitHub (matching your screenshot)

If the remote repository is `https://github.com/Iann29/hdtools.git`:

```bash
git add .
git commit -m "docs: add complete README with setup and usage"
git branch -M main
git remote add origin https://github.com/Iann29/hdtools.git
git push -u origin main
```

If `origin` already exists, update it:

```bash
git remote set-url origin https://github.com/Iann29/hdtools.git
git push -u origin main
```
