# Preceptor Performance Center (`preceptor-perf-center`)

> **Desktop UI migrated.** The PyQt6 window `preceptor-performance-center` moved to [Preceptor Panel](https://github.com/preceptor-os/preceptor-panel). This repository remains the performance scan, plan, and apply engine.

[![Repository](https://img.shields.io/badge/Preceptor_OS-Performance_Engine-D11F2C?style=for-the-badge)](https://github.com/preceptor-os/preceptor-perf-center)
[![Core](https://img.shields.io/badge/Core-Rust_Read--Only-171A20?style=for-the-badge&logo=rust&logoColor=white)](./src)
[![Desktop](https://img.shields.io/badge/KDE_Plasma_6-Obsidian_Crimson-D11F2C?style=for-the-badge)](#desktop-center-preceptor-performance-center)
[![License: MIT](https://img.shields.io/badge/License-MIT-282C35?style=for-the-badge)](./LICENSE)

Native Linux performance audit, read-only planning, and Polkit-assisted apply of an allowlisted profile. The engine is a standalone binary for Arch Linux, CachyOS, and Preceptor OS hosts running KDE Plasma 6.

Portuguese documentation: [README.pt-BR.md](./README.pt-BR.md).

This repository is the canonical source of truth for:

- **`preceptor-perf-center`**: unprivileged Rust scan, plan, and status engine (`schema_version` `1.0.0`).
- **`preceptor-performance-center`**: native PyQt6 desktop application with the Preceptor Obsidian/Crimson identity.
- **`packaging/preceptor-perf-apply`**: zero-injection Polkit helper at `/usr/local/libexec/preceptor-perf-apply`.

Current crate version: `0.1.0`. Canonical repository: [https://github.com/preceptor-os/preceptor-perf-center](https://github.com/preceptor-os/preceptor-perf-center).

---

## Architecture and invariants

`preceptor-perf-center` keeps the read-only Rust core separate from the privileged helper.

1. **Read-only scan, plan, and status.** These verbs read `/proc`, `/sys`, and `/etc`. They do not call `pkexec` and they do not write `/etc`, `/boot`, sysfs, sysctl, fstab, or GRUB.
2. **Polkit apply after `--confirm`.** `apply` and `revert` without `--confirm` print an error, exit `64`, and never start `pkexec`. After confirmation the engine runs exactly `["/usr/bin/pkexec", "/usr/local/libexec/preceptor-perf-apply", "apply"|"revert"]`.
3. **Zero Electron, zero TCP, zero root daemon.** The CLI and the desktop window run on demand. Neither process binds a listen port. There is no resident root service.
4. **Helper trust fails closed.** The helper must be a regular file owned by `root:root`, mode `0755`, not a symlink, and not group- or other-writable. Extra helper arguments exit `64`.
5. **Scan is wider than apply.** Fifteen checks run on every `scan`. The helper writes only the allowlist below. BIOS flash, Wi-Fi band steering, CPU governor changes, idle-service disable, fan control, reboot, and `mitigations=off` stay outside the helper.

The desktop window never execs `pkexec`. It execs the Rust engine with an argv list.

---

## What the scan detects

`scan` always emits these 15 check ids, in this order. Each finding has `status` `PASS`, `WARN`, or `FAIL`.

| Check id | What it reads | Apply in v1 |
| :--- | :--- | :--- |
| `perf_profile` | DMI chassis. Laptop chassis `{8,9,10,11,14,30,31,32}` resolve to laptop (`vm.swappiness` target `60`). Other chassis resolve to workstation (target `10`). `--profile auto\|laptop\|workstation`. | Identity only |
| `perf_ram_zram` | zram presence, zram used/size, `MemAvailable`/`MemTotal`, swap pressure | Advisory |
| `perf_tmp_mount` | `/tmp` in `/proc/mounts`: tmpfs plus `nosuid` and `nodev`. Used capacity `>= 80%` is `WARN`. Missing `/tmp` is `FAIL`. | Eligible |
| `perf_thp` | Transparent hugepages. Target token is `[madvise]`. The helper never recommends `always`. | Eligible |
| `perf_swappiness` | Live `vm.swappiness` against the resolved profile target | Eligible |
| `perf_power` | AC sysfs and `powerprofilesctl`. On AC the target profile is `performance`. | Eligible |
| `perf_cpu_governor` | `cpu0` `scaling_governor`. On AC, if the power profile is `performance` and the governor is `powersave`, the finding is `WARN`. | Advisory |
| `perf_nvidia_pci` | PCI vendor `10de` in `/sys/bus/pci/devices/*/vendor`, plus `nvidia_drm.*` tokens in `/etc/default/grub`. Presence is never taken from `nvidia-smi`. | Eligible |
| `perf_tmp_caches` | `TMPDIR`, `CARGO_TARGET_DIR`, and `TRIVY_CACHE_DIR` resolving under `/tmp` | Eligible |
| `perf_wifi_band` | Associated frequency. `< 3000 MHz` (2.4 GHz) is `WARN`. `>= 5000 MHz` is `PASS`. Unreadable association is `WARN`. | Advisory |
| `perf_idle_services` | Allowlisted units enabled and active: `bluetooth.service`, `cups.service`, `cups-browsed.service`, `avahi-daemon.service`, plus `ModemManager.service` when no WWAN device is present | Advisory |
| `perf_sysctl_conflicts` | `/etc/sysctl.d/*.conf` parsed lexicographically. Same key with two or more distinct values is `WARN`. Last file wins. | Eligible (`zz` drop-in only) |
| `perf_bios_age` | DMI BIOS date (`YYYY-MM-DD` or `MM/DD/YYYY`). Age older than 24 months is `WARN`. Age never becomes `FAIL`. | Advisory |
| `perf_thermal` | Prefer `thermal_zone*` type `x86_pkg_temp`. `PASS` below 85 C, `WARN` from 85 C to 94.999 C, `FAIL` at 95 C or above. Stalled fans at `>= 85 C` escalate one level. | Advisory |
| `perf_helper` | Helper present and trusted. Absent helper is `WARN`. Present but untrusted helper is `FAIL`. | Precondition |

`status` emits a compact slice: `perf_profile`, `perf_swappiness`, `perf_sysctl_conflicts`, `perf_nvidia_pci`, `perf_thp`, `perf_power`, `perf_tmp_mount`, `perf_helper`.

Typical laptop `WARN` findings include CPU governor `powersave` while the AC power profile is `performance`, Wi-Fi associated on 2.4 GHz, idle Bluetooth or Avahi units, conflicting sysctl drop-ins, BIOS firmware dated 2024, and compiler caches whose `CARGO_TARGET_DIR` points at `/tmp`. Those findings stay visible in the report. Apply does not clear them unless the check is on the helper allowlist.

JSON `recommendation` strings are English. The desktop window can switch its own labels between English and Portuguese.

`gate_status` is `BLOQUEADO` when any finding is `FAIL` or `CRITICAL`, `ATENCAO` when any finding is `WARN`, otherwise `LIMPO`. A successful `scan` still exits `0` when findings contain `WARN` or `FAIL`, unless `--fail-on` matches.

---

## Apply allowlist and advisory limits

Assisted apply is real, and it is narrow. After Polkit authentication the helper may write:

- `/etc/sysctl.d/zz-preceptor-perf.conf` (`vm.swappiness` only)
- `/etc/tmpfiles.d/preceptor-perf-thp.conf` (`madvise`)
- `/etc/systemd/system/preceptor-perf.service` (AC `powerprofilesctl set performance`)
- `/etc/default/grub` NVIDIA tokens based on PCI `10de`, then `grub-mkconfig` when present
- `/etc/fstab` `/tmp` `nosuid,nodev` when a tmpfs line already exists
- `$HOME/.config/environment.d/100-preceptor-perf.conf` so `PKEXEC_UID` caches stay off `/tmp`

The helper also remounts `/tmp` when mounted, applies the zz sysctl drop-in, writes THP `madvise`, and enables the oneshot unit. Backups live under `/var/lib/preceptor/perf-backup` (`0700`). `revert --confirm` restores MANIFEST entries on that allowlist.

The helper does not change BIOS, Wi-Fi band, CPU governor, idle services, or fans. Those checks remain `apply_eligible=false`. `plan` lists them under `manual_only` when they are not `PASS`.

`apply` refuses a `--profile` value that disagrees with the detected chassis, and it refuses to run against a fixture root.

---

## Installation

### Prerequisites (Arch Linux / CachyOS / Preceptor OS)

```bash
sudo pacman -S --needed python-pyqt6 polkit
```

`power-profiles-daemon` is required for a readable `perf_power` finding. Source builds need Rust stable and Cargo.

### Build and install from source

```bash
git clone https://github.com/preceptor-os/preceptor-perf-center.git
cd preceptor-perf-center

RUSTFLAGS="-C link-arg=-Wl,-z,relro,-z,now -C link-arg=-Wl,-z,noexecstack" \
  cargo build --release --locked

cargo test --locked
./target/release/preceptor-perf-center --self-test

# System-wide install: engine, desktop center, Polkit helper, and policy
./install.sh

# User-only install under ~/.local (no sudo). Apply and revert fail closed
# until a system install writes the helper as root:root 0755.
./install.sh --user
```

`install.sh` builds the hardened release binary when `target/release/preceptor-perf-center` and `bin/preceptor-perf-center` are both missing. It always runs `--self-test` before copying files. System install writes the helper as `root:root` `0755` and refuses `nobody` ownership.

A tagged GitHub Release workflow (`.github/workflows/release.yml`) packages `preceptor-perf-center-<tag>-linux-x86_64.tar.gz` and `SHA256SUMS.txt` when a `v*.*.*` tag is published.

### Uninstall

```bash
./install.sh --uninstall
```

---

## Desktop center (`preceptor-performance-center`)

The PyQt6 window lives in [`ui/preceptor-performance-center`](./ui/preceptor-performance-center). It uses the same Obsidian/Crimson identity as the Security Center: background `#171A20`, cards `#11141B`, hairline `#2B3242`, and Crimson accents `#D11F2C` / `#E02432` / `#C82330`. When the unified desktop shell exists, it is `preceptor-panel` (public target: [https://github.com/preceptor-os/preceptor-panel](https://github.com/preceptor-os/preceptor-panel)).

- Tabs: Overview KPIs, Findings, Plan, Apply / Revert, Raw JSON.
- Default locale is English. The locale button switches the window to Portuguese.
- Engine lookup order: `PRECEPTOR_PERF_ENGINE`, sibling `target/release` or `bin`, `/usr/bin`, `/usr/local/bin`, `~/.local/bin`, then `PATH`.
- JSON is accepted only when `schema_version` is `1.0.0`.
- Apply and revert open a confirmation dialog, then run `apply --confirm` or `revert --confirm` on the engine.

Launch after install:

```bash
preceptor-performance-center
```

---

## CLI reference

If no verb is given, the binary runs `scan`.

```bash
# Read-only scan of the 15 canonical checks
preceptor-perf-center scan

# Machine-readable JSON (schema 1.0.0)
preceptor-perf-center scan --json

# Pin the profile for a one-shot scan
preceptor-perf-center scan --profile laptop

# CI gate: exit 2 when a listed token matches
preceptor-perf-center scan --fail-on fail,warn

# Read-only apply/revert plan
preceptor-perf-center plan [--json]

# Compact read-only posture (8 checks)
preceptor-perf-center status [--json]

# Assisted apply through Polkit. --confirm is mandatory.
preceptor-perf-center apply --confirm [--json]

# Restore helper MANIFEST entries. --confirm is mandatory.
preceptor-perf-center revert --confirm [--json]

# Offline self-test: profile matrix, PCI, GRUB tokens, helper argv, schema, templar fixture
preceptor-perf-center --self-test
```

`--fail-on` accepts comma-separated tokens: `fail`, `warn`, `critical`, `high`, `medium`, `low`. Matching is case-insensitive.

With `--json`, stdout is only the JSON object. Human output is the default.

### Exit codes

| Code | Meaning |
| :--- | :--- |
| `0` | Command completed and `--fail-on` did not match |
| `2` | `--fail-on` matched, or helper/`pkexec` failed after confirm |
| `64` | Usage error: unknown verb or flag, missing `--confirm`, helper extra args |
| `66` | Helper refused the requested mutation |
| `1` | Unexpected internal error, or `--self-test` failed |

### Packaging layout

| Path | Target | Purpose |
| :--- | :--- | :--- |
| `target/release/preceptor-perf-center` | `/usr/bin/preceptor-perf-center` | Unprivileged Rust engine |
| `ui/preceptor-performance-center` | `/usr/local/bin/preceptor-performance-center` | Native PyQt6 desktop center |
| `packaging/preceptor-perf-apply` | `/usr/local/libexec/preceptor-perf-apply` | Zero-arg Polkit apply/revert helper |
| `packaging/org.preceptor.perf.policy` | `/usr/share/polkit-1/actions/org.preceptor.perf.policy` | Polkit action `org.preceptor.perf.apply` |
| `packaging/preceptor-performance-center.desktop` | `/usr/share/applications/` | Desktop launcher |

`--user` install copies the engine, UI, and desktop entry under `~/.local` and skips the Polkit helper and policy.

---

## Future OS hook

This product is a standalone binary. A later Preceptor OS hook may `exec` `preceptor-perf-center` or keep calling `/usr/local/libexec/preceptor-perf-apply`. That hook stays outside this crate. Preceptor OS `1.6.0` (`/usr/bin/preceptor`) is not modified here.

GitHub Actions CI is in [`.github/workflows/ci.yml`](./.github/workflows/ci.yml): whitebox hygiene, `cargo audit`, real `cargo test --locked`, hardened release build, `--self-test`, helper argv `64`, RELRO/`BIND_NOW`, and a zero-TCP check during `--self-test`.

---

## License

Licensed under the [MIT License](./LICENSE). Part of the [Preceptor OS](https://preceptor.eriktonon.com) ecosystem ([GitHub Org](https://github.com/preceptor-os)).
