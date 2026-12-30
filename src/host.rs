//! Host readers: chassis, PCI, mounts, DMI, trusted exec, fixture root.

use std::env;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::apply::HELPER_PATH;
use crate::model::PerfProfile;

pub const NVIDIA_PCI_VENDOR: &str = "10de";
pub const LAPTOP_SWAPPINESS: u32 = 60;
pub const WORKSTATION_SWAPPINESS: u32 = 10;
const LAPTOP_CHASSIS: &[&str] = &["8", "9", "10", "11", "14", "30", "31", "32"];

/// Production always scans `/`. `PRECEPTOR_PERF_ROOT` is a test/fixture hook only.
pub fn resolve_scan_root() -> PathBuf {
    match env::var("PRECEPTOR_PERF_ROOT") {
        Ok(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed == "/" {
                PathBuf::from("/")
            } else {
                PathBuf::from(trimmed)
            }
        }
        Err(_) => PathBuf::from("/"),
    }
}

pub fn is_live_root(root: &Path) -> bool {
    root == Path::new("/")
}

pub fn rooted(root: &Path, rel: &str) -> PathBuf {
    if is_live_root(root) {
        PathBuf::from("/").join(rel)
    } else {
        root.join(rel)
    }
}

pub fn helper_path_for(root: &Path) -> PathBuf {
    if is_live_root(root) {
        PathBuf::from(HELPER_PATH)
    } else {
        rooted(root, "usr/local/libexec/preceptor-perf-apply")
    }
}

pub fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn read_to_string(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

/// Normalize sysfs vendor (`0x10DE`, `10de`) to four lowercase hex digits.
pub fn normalize_pci_vendor(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let hex = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    if hex.is_empty() || hex.len() > 4 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("{hex:0>4}").to_ascii_lowercase())
}

/// NVIDIA presence is PCI vendor `10de` in sysfs only. Never `nvidia-smi`.
pub fn nvidia_pci_10de_present(root: &Path) -> bool {
    let dir = rooted(root, "sys/bus/pci/devices");
    let Ok(entries) = fs::read_dir(&dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let Some(raw) = read_trimmed(&entry.path().join("vendor")) else {
            continue;
        };
        if normalize_pci_vendor(&raw).as_deref() == Some(NVIDIA_PCI_VENDOR) {
            return true;
        }
    }
    false
}

pub fn read_chassis_type(root: &Path) -> String {
    read_trimmed(&rooted(root, "sys/class/dmi/id/chassis_type")).unwrap_or_else(|| "unknown".into())
}

pub fn detect_profile_from_chassis(chassis: &str) -> PerfProfile {
    if LAPTOP_CHASSIS.contains(&chassis.trim()) {
        PerfProfile::Laptop
    } else {
        PerfProfile::Workstation
    }
}

pub fn resolve_profile(requested: PerfProfile, root: &Path) -> PerfProfile {
    match requested {
        PerfProfile::Auto => detect_profile_from_chassis(&read_chassis_type(root)),
        other => other,
    }
}

pub fn swappiness_for(profile: PerfProfile) -> u32 {
    match profile {
        PerfProfile::Laptop => LAPTOP_SWAPPINESS,
        PerfProfile::Workstation | PerfProfile::Auto => WORKSTATION_SWAPPINESS,
    }
}

pub fn strip_nvidia_drm_tokens(cmdline: &str) -> String {
    cmdline
        .split_whitespace()
        .filter(|tok| !tok.starts_with("nvidia_drm."))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn cmdline_has_nvidia_drm(cmdline: &str) -> bool {
    cmdline
        .split_whitespace()
        .any(|tok| tok.starts_with("nvidia_drm."))
}

pub fn read_grub_default_cmdline(root: &Path) -> Option<String> {
    let raw = read_to_string(&rooted(root, "etc/default/grub"))?;
    let mut combined = String::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        let value = trimmed
            .strip_prefix("GRUB_CMDLINE_LINUX_DEFAULT=")
            .or_else(|| trimmed.strip_prefix("GRUB_CMDLINE_LINUX="));
        if let Some(rest) = value {
            if !combined.is_empty() {
                combined.push(' ');
            }
            combined.push_str(rest.trim_matches('"'));
        }
    }
    if combined.is_empty() {
        None
    } else {
        Some(combined)
    }
}

pub fn ac_online(root: &Path) -> Option<bool> {
    let dir = rooted(root, "sys/class/power_supply");
    let Ok(entries) = fs::read_dir(&dir) else {
        return None;
    };
    let mut saw_mains = false;
    for entry in entries.flatten() {
        let path = entry.path();
        let ty = read_trimmed(&path.join("type")).unwrap_or_default();
        if ty != "Mains" {
            continue;
        }
        saw_mains = true;
        if read_trimmed(&path.join("online")).as_deref() == Some("1") {
            return Some(true);
        }
    }
    if saw_mains {
        Some(false)
    } else {
        None
    }
}

#[derive(Debug, Clone)]
pub struct TmpMount {
    pub fstype: String,
    pub options: String,
}

pub fn tmp_mount(root: &Path) -> Option<TmpMount> {
    let mounts = read_to_string(&rooted(root, "proc/mounts"))?;
    let mut found = None;
    for line in mounts.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 4 && cols[1] == "/tmp" {
            found = Some(TmpMount {
                fstype: cols[2].to_string(),
                options: cols[3].to_string(),
            });
        }
    }
    found
}

pub fn option_present(options: &str, name: &str) -> bool {
    options.split(',').any(|o| o == name)
}

/// Resolve a trusted absolute binary under `/usr/bin` or `/bin` only.
pub fn resolve_trusted_bin(candidates: &[&'static str]) -> Option<&'static str> {
    for candidate in candidates {
        if !is_trusted_bin_path(candidate) {
            continue;
        }
        let path = Path::new(candidate);
        if path.is_file() {
            return Some(*candidate);
        }
    }
    None
}

pub fn is_trusted_bin_path(path: &str) -> bool {
    (path.starts_with("/usr/bin/") || path.starts_with("/bin/"))
        && !path.contains("..")
        && path.matches('/').count() == 2 + usize::from(path.starts_with("/usr/bin/"))
}

pub fn trusted_output(bin: &str, args: &[&str]) -> Option<String> {
    if !is_trusted_bin_path(bin) {
        return None;
    }
    let mut cmd = Command::new(bin);
    cmd.args(args);
    cmd.env_clear();
    cmd.env("PATH", "/usr/bin:/bin");
    cmd.env("LC_ALL", "C");
    let output = cmd.output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

pub fn trusted_output_allow_fail(bin: &str, args: &[&str]) -> Option<(i32, String)> {
    if !is_trusted_bin_path(bin) {
        return None;
    }
    let mut cmd = Command::new(bin);
    cmd.args(args);
    cmd.env_clear();
    cmd.env("PATH", "/usr/bin:/bin");
    cmd.env("LC_ALL", "C");
    let output = cmd.output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Some((output.status.code().unwrap_or(1), text))
}

pub fn hostname(root: &Path) -> String {
    read_trimmed(&rooted(root, "proc/sys/kernel/hostname"))
        .or_else(|| read_trimmed(&rooted(root, "etc/hostname")))
        .unwrap_or_else(|| "unknown".into())
}

pub fn os_name(root: &Path) -> String {
    let raw = read_to_string(&rooted(root, "etc/os-release")).unwrap_or_default();
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("NAME=") {
            return rest.trim_matches('"').to_string();
        }
    }
    "Linux".into()
}

pub fn kernel(root: &Path) -> String {
    read_trimmed(&rooted(root, "proc/sys/kernel/osrelease")).unwrap_or_else(|| "unknown".into())
}

pub fn parse_meminfo_kb(root: &Path, key: &str) -> Option<u64> {
    let raw = read_to_string(&rooted(root, "proc/meminfo"))?;
    for line in raw.lines() {
        let Some(rest) = line.strip_prefix(key) else {
            continue;
        };
        let rest = rest.trim_start_matches(':').trim();
        let num = rest.split_whitespace().next()?;
        return num.parse().ok();
    }
    None
}

#[derive(Debug, Clone)]
pub struct SwapUsage {
    pub size_kb: u64,
    pub used_kb: u64,
    pub zram_present: bool,
}

pub fn swap_usage(root: &Path) -> SwapUsage {
    let mut size_kb = 0_u64;
    let mut used_kb = 0_u64;
    let mut zram_present = false;
    if let Some(raw) = read_to_string(&rooted(root, "proc/swaps")) {
        for line in raw.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 4 {
                continue;
            }
            if cols[0].contains("zram") {
                zram_present = true;
            }
            size_kb = size_kb.saturating_add(cols[2].parse().unwrap_or(0));
            used_kb = used_kb.saturating_add(cols[3].parse().unwrap_or(0));
        }
    }
    if !zram_present {
        let zram_dir = rooted(root, "sys/block");
        if let Ok(entries) = fs::read_dir(&zram_dir) {
            zram_present = entries.flatten().any(|e| {
                e.file_name()
                    .to_str()
                    .map(|n| n.starts_with("zram"))
                    .unwrap_or(false)
            });
        }
    }
    if size_kb == 0 {
        if let Some(disksize) = read_trimmed(&rooted(root, "sys/block/zram0/disksize"))
            .and_then(|s| s.parse::<u64>().ok())
        {
            size_kb = disksize / 1024;
            zram_present = true;
        }
    }
    SwapUsage {
        size_kb,
        used_kb,
        zram_present,
    }
}

pub fn tmp_usage_bytes(root: &Path) -> Option<(u64, u64)> {
    if !is_live_root(root) {
        let raw = read_to_string(&rooted(root, "run/preceptor-perf/tmp_statvfs"))?;
        let mut size = None;
        let mut used = None;
        for line in raw.lines() {
            if let Some(v) = line.strip_prefix("size=") {
                size = v.trim().parse().ok();
            }
            if let Some(v) = line.strip_prefix("used=") {
                used = v.trim().parse().ok();
            }
        }
        return match (size, used) {
            (Some(s), Some(u)) => Some((s, u)),
            _ => None,
        };
    }
    let bin = resolve_trusted_bin(&["/usr/bin/df", "/bin/df"])?;
    let text = trusted_output(bin, &["-B1", "--output=size,used", "/tmp"])?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let _header = lines.next()?;
    let data = lines.next()?;
    let cols: Vec<&str> = data.split_whitespace().collect();
    if cols.len() < 2 {
        return None;
    }
    let size = cols[0].parse().ok()?;
    let used = cols[1].parse().ok()?;
    Some((size, used))
}

pub fn power_profile(root: &Path) -> Option<String> {
    if !is_live_root(root) {
        return read_trimmed(&rooted(root, "run/preceptor-perf/power_profile"));
    }
    let bin = resolve_trusted_bin(&["/usr/bin/powerprofilesctl", "/bin/powerprofilesctl"])?;
    trusted_output(bin, &["get"])
}

#[derive(Debug, Clone)]
pub struct WifiLink {
    pub iface: String,
    pub freq_mhz: u32,
    pub channel: Option<u32>,
}

pub fn wifi_link(root: &Path) -> Option<WifiLink> {
    if !is_live_root(root) {
        return parse_fixture_wifi(&rooted(root, "run/preceptor-perf/wifi_link"));
    }
    if let Some(bin) = resolve_trusted_bin(&["/usr/bin/iw", "/bin/iw"]) {
        if let Some(text) = trusted_output(bin, &["dev"]) {
            if let Some(link) = parse_iw_dev(&text) {
                return Some(link);
            }
        }
    }
    if let Some(bin) = resolve_trusted_bin(&["/usr/bin/nmcli", "/bin/nmcli"]) {
        if let Some(text) = trusted_output(bin, &["-t", "-f", "IN-USE,FREQ,CHAN", "dev", "wifi"]) {
            if let Some(link) = parse_nmcli_wifi(&text) {
                return Some(link);
            }
        }
    }
    None
}

fn parse_fixture_wifi(path: &Path) -> Option<WifiLink> {
    let raw = read_to_string(path)?;
    let mut iface = "wlan".to_string();
    let mut freq = None;
    let mut channel = None;
    for line in raw.lines() {
        if let Some(v) = line.strip_prefix("iface=") {
            iface = v.trim().to_string();
        }
        if let Some(v) = line.strip_prefix("freq_mhz=") {
            freq = v.trim().parse().ok();
        }
        if let Some(v) = line.strip_prefix("channel=") {
            channel = v.trim().parse().ok();
        }
    }
    Some(WifiLink {
        iface,
        freq_mhz: freq?,
        channel,
    })
}

pub fn parse_iw_dev(text: &str) -> Option<WifiLink> {
    let mut iface = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Interface ") {
            iface = rest.trim().to_string();
        }
        if let Some(idx) = trimmed.find(" MHz") {
            let before = &trimmed[..idx];
            let freq_tok = before
                .rsplit(|c: char| !c.is_ascii_digit())
                .find(|t| !t.is_empty())?;
            let freq_mhz: u32 = freq_tok.parse().ok()?;
            let channel = trimmed
                .strip_prefix("channel ")
                .and_then(|rest| rest.split_whitespace().next())
                .and_then(|c| c.parse().ok());
            return Some(WifiLink {
                iface: if iface.is_empty() {
                    "wlan".into()
                } else {
                    iface
                },
                freq_mhz,
                channel,
            });
        }
    }
    None
}

pub fn parse_nmcli_wifi(text: &str) -> Option<WifiLink> {
    for line in text.lines() {
        let cols: Vec<&str> = line.split(':').collect();
        if cols.len() < 3 {
            continue;
        }
        if cols[0] != "*" {
            continue;
        }
        let freq_mhz = cols[1]
            .split_whitespace()
            .next()
            .and_then(|n| n.parse().ok())?;
        let channel = cols[2].parse().ok();
        return Some(WifiLink {
            iface: "wlan".into(),
            freq_mhz,
            channel,
        });
    }
    None
}

pub fn wireless_present(root: &Path) -> bool {
    let dir = rooted(root, "sys/class/net");
    let Ok(entries) = fs::read_dir(&dir) else {
        return false;
    };
    entries
        .flatten()
        .any(|e| e.path().join("wireless").is_dir())
}

pub fn wwan_present(root: &Path) -> bool {
    if rooted(root, "sys/class/wwan").is_dir() {
        return true;
    }
    let dir = rooted(root, "sys/class/net");
    let Ok(entries) = fs::read_dir(&dir) else {
        return false;
    };
    entries.flatten().any(|e| {
        e.file_name()
            .to_str()
            .map(|n| n.starts_with("wwan") || n.starts_with("wwp"))
            .unwrap_or(false)
    })
}

#[derive(Debug, Clone)]
pub struct UnitState {
    pub enabled: String,
    pub active: String,
}

pub fn unit_state(root: &Path, unit: &str) -> UnitState {
    if !is_live_root(root) {
        let path = rooted(root, &format!("run/preceptor-perf/units/{unit}"));
        let raw = read_to_string(&path).unwrap_or_default();
        let mut enabled = "unknown".to_string();
        let mut active = "unknown".to_string();
        for line in raw.lines() {
            if let Some(v) = line.strip_prefix("enabled=") {
                enabled = v.trim().to_string();
            }
            if let Some(v) = line.strip_prefix("active=") {
                active = v.trim().to_string();
            }
        }
        return UnitState { enabled, active };
    }
    let enabled = resolve_trusted_bin(&["/usr/bin/systemctl", "/bin/systemctl"])
        .and_then(|bin| trusted_output_allow_fail(bin, &["is-enabled", unit]))
        .map(|(_, text)| {
            if text.is_empty() {
                "unknown".into()
            } else {
                text
            }
        })
        .unwrap_or_else(|| "unknown".into());
    let active = resolve_trusted_bin(&["/usr/bin/systemctl", "/bin/systemctl"])
        .and_then(|bin| trusted_output_allow_fail(bin, &["is-active", unit]))
        .map(|(_, text)| {
            if text.is_empty() {
                "unknown".into()
            } else {
                text
            }
        })
        .unwrap_or_else(|| "unknown".into());
    UnitState { enabled, active }
}

pub fn parse_sysctl_assignments(content: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            continue;
        };
        out.push((key.trim().to_string(), value.trim().to_string()));
    }
    out
}

fn sysctl_d_files(root: &Path) -> Vec<PathBuf> {
    let dir = rooted(root, "etc/sysctl.d");
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("conf"))
        .collect();
    files.sort();
    files
}

#[derive(Debug, Clone)]
pub struct SysctlConflict {
    pub key: String,
    pub winner_file: String,
    pub winner_value: String,
    pub sources: Vec<String>,
}

pub fn collect_sysctl_conflicts(root: &Path) -> Vec<SysctlConflict> {
    let mut by_key: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for path in sysctl_d_files(root) {
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let fname = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        for (key, value) in parse_sysctl_assignments(&content) {
            if let Some((_, sources)) = by_key.iter_mut().find(|(k, _)| k == &key) {
                sources.push((fname.clone(), value));
            } else {
                by_key.push((key, vec![(fname.clone(), value)]));
            }
        }
    }
    let mut conflicts = Vec::new();
    for (key, sources) in by_key {
        if sources.len() < 2 {
            continue;
        }
        let distinct: Vec<&str> = {
            let mut vals: Vec<&str> = sources.iter().map(|(_, v)| v.as_str()).collect();
            vals.sort_unstable();
            vals.dedup();
            vals
        };
        if distinct.len() < 2 {
            continue;
        }
        let Some((winner_file, winner_value)) = sources.last() else {
            continue;
        };
        conflicts.push(SysctlConflict {
            key,
            winner_file: winner_file.clone(),
            winner_value: winner_value.clone(),
            sources: sources.iter().map(|(f, v)| format!("{f}={v}")).collect(),
        });
    }
    conflicts
}

pub fn cpu_governor(root: &Path) -> Option<String> {
    read_trimmed(&rooted(
        root,
        "sys/devices/system/cpu/cpu0/cpufreq/scaling_governor",
    ))
}

pub fn thp_enabled(root: &Path) -> Option<String> {
    read_trimmed(&rooted(root, "sys/kernel/mm/transparent_hugepage/enabled"))
}

pub fn live_swappiness(root: &Path) -> Option<String> {
    read_trimmed(&rooted(root, "proc/sys/vm/swappiness"))
}

pub fn bios_date(root: &Path) -> Option<String> {
    read_trimmed(&rooted(root, "sys/class/dmi/id/bios_date"))
}

pub fn bios_version(root: &Path) -> Option<String> {
    read_trimmed(&rooted(root, "sys/class/dmi/id/bios_version"))
}

pub fn thermal_pkg_millicelsius(root: &Path) -> Option<(String, i64)> {
    let dir = rooted(root, "sys/class/thermal");
    let Ok(entries) = fs::read_dir(&dir) else {
        return None;
    };
    let mut fallback = None;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !name.starts_with("thermal_zone") {
            continue;
        }
        let ty = read_trimmed(&path.join("type")).unwrap_or_default();
        let Some(temp) = read_trimmed(&path.join("temp")).and_then(|s| s.parse::<i64>().ok())
        else {
            continue;
        };
        if ty == "x86_pkg_temp" {
            return Some((ty, temp));
        }
        if fallback.is_none() {
            fallback = Some((ty, temp));
        }
    }
    fallback
}

pub fn hwmon_fan_inputs(root: &Path) -> Vec<i64> {
    let dir = rooted(root, "sys/class/hwmon");
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut fans = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(files) = fs::read_dir(&path) else {
            continue;
        };
        for file in files.flatten() {
            let fname = file.file_name();
            let Some(fname) = fname.to_str() else {
                continue;
            };
            if fname.starts_with("fan") && fname.ends_with("_input") {
                if let Some(v) = read_trimmed(&file.path()).and_then(|s| s.parse::<i64>().ok()) {
                    fans.push(v);
                }
            }
        }
    }
    fans
}

#[derive(Debug, Clone)]
pub struct HelperTrust {
    pub present: bool,
    pub trusted: bool,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct HelperMeta {
    pub symlink: bool,
    pub regular: bool,
    pub uid: u32,
    pub mode: u32,
    pub parent_symlink: bool,
    pub parent_uid: u32,
    pub parent_mode: u32,
}

pub fn evaluate_helper_meta(meta: &HelperMeta) -> HelperTrust {
    if meta.symlink {
        return HelperTrust {
            present: true,
            trusted: false,
            reason: "helper is a symlink".into(),
        };
    }
    if !meta.regular {
        return HelperTrust {
            present: true,
            trusted: false,
            reason: "helper is not a regular file".into(),
        };
    }
    if meta.uid != 0 {
        return HelperTrust {
            present: true,
            trusted: false,
            reason: format!("helper uid={} is not root", meta.uid),
        };
    }
    if meta.mode & 0o022 != 0 {
        return HelperTrust {
            present: true,
            trusted: false,
            reason: "helper is group/other-writable".into(),
        };
    }
    if meta.parent_symlink || meta.parent_uid != 0 || meta.parent_mode & 0o022 != 0 {
        return HelperTrust {
            present: true,
            trusted: false,
            reason: "helper parent directory is untrusted".into(),
        };
    }
    HelperTrust {
        present: true,
        trusted: true,
        reason: "regular file, root-owned, not group/other-writable, parent trusted".into(),
    }
}

fn parse_trust_sidecar(path: &Path) -> Option<HelperMeta> {
    let raw = read_to_string(path)?;
    let mut symlink = false;
    let mut regular = true;
    let mut uid = None;
    let mut mode = None;
    let mut parent_symlink = false;
    let mut parent_uid = None;
    let mut parent_mode = None;
    for line in raw.lines() {
        if let Some(v) = line.strip_prefix("symlink=") {
            symlink = v.trim() == "1" || v.trim() == "true";
        }
        if let Some(v) = line.strip_prefix("regular=") {
            regular = v.trim() == "1" || v.trim() == "true";
        }
        if let Some(v) = line.strip_prefix("uid=") {
            uid = v.trim().parse().ok();
        }
        if let Some(v) = line.strip_prefix("mode=") {
            mode = parse_mode(v.trim());
        }
        if let Some(v) = line.strip_prefix("parent_symlink=") {
            parent_symlink = v.trim() == "1" || v.trim() == "true";
        }
        if let Some(v) = line.strip_prefix("parent_uid=") {
            parent_uid = v.trim().parse().ok();
        }
        if let Some(v) = line.strip_prefix("parent_mode=") {
            parent_mode = parse_mode(v.trim());
        }
    }
    Some(HelperMeta {
        symlink,
        regular,
        uid: uid?,
        mode: mode?,
        parent_symlink,
        parent_uid: parent_uid?,
        parent_mode: parent_mode?,
    })
}

fn parse_mode(raw: &str) -> Option<u32> {
    if let Some(oct) = raw.strip_prefix("0o") {
        return u32::from_str_radix(oct, 8).ok();
    }
    if raw.chars().all(|c| matches!(c, '0'..='7')) && raw.len() >= 3 {
        return u32::from_str_radix(raw, 8).ok();
    }
    raw.parse().ok()
}

pub fn inspect_helper(root: &Path) -> HelperTrust {
    let path = helper_path_for(root);
    if !is_live_root(root) {
        let sidecar = PathBuf::from(format!("{}.trust", path.display()));
        if sidecar.is_file() {
            if let Some(meta) = parse_trust_sidecar(&sidecar) {
                return evaluate_helper_meta(&meta);
            }
        }
    }
    inspect_helper_fs(&path)
}

pub fn inspect_helper_fs(path: &Path) -> HelperTrust {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => {
            return HelperTrust {
                present: false,
                trusted: false,
                reason: format!("helper absent: {}", path.display()),
            };
        }
    };
    let parent = path.parent().unwrap_or_else(|| Path::new("/"));
    let parent_meta = match fs::symlink_metadata(parent) {
        Ok(m) => m,
        Err(_) => {
            return HelperTrust {
                present: true,
                trusted: false,
                reason: format!("helper parent absent: {}", parent.display()),
            };
        }
    };
    evaluate_helper_meta(&HelperMeta {
        symlink: meta.file_type().is_symlink(),
        regular: meta.is_file() && !meta.file_type().is_symlink(),
        uid: meta.uid(),
        mode: meta.mode(),
        parent_symlink: parent_meta.file_type().is_symlink(),
        parent_uid: parent_meta.uid(),
        parent_mode: parent_meta.mode(),
    })
}

pub fn cache_paths_under_tmp(root: &Path) -> Vec<String> {
    let mut hits = Vec::new();
    for key in ["TMPDIR", "CARGO_TARGET_DIR", "TRIVY_CACHE_DIR"] {
        if let Ok(val) = env::var(key) {
            if path_resolves_under_tmp(&val) {
                hits.push(format!("{key}={val}"));
            }
        }
    }
    if !is_live_root(root) {
        if let Some(raw) = read_to_string(&rooted(root, "run/preceptor-perf/cache_env")) {
            for line in raw.lines() {
                let Some((key, val)) = line.split_once('=') else {
                    continue;
                };
                if path_resolves_under_tmp(val.trim()) {
                    let entry = format!("{}={}", key.trim(), val.trim());
                    if !hits.iter().any(|h| h == &entry) {
                        hits.push(entry);
                    }
                }
            }
        }
    }
    hits
}

fn path_resolves_under_tmp(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed == "/tmp" || trimmed.starts_with("/tmp/") {
        return true;
    }
    if let Ok(canon) = fs::canonicalize(trimmed) {
        let s = canon.to_string_lossy();
        return s == "/tmp" || s.starts_with("/tmp/");
    }
    false
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn pci_normalize_and_trusted_paths() {
        assert_eq!(normalize_pci_vendor("0x10DE").as_deref(), Some("10de"));
        assert_eq!(normalize_pci_vendor("8086").as_deref(), Some("8086"));
        assert!(is_trusted_bin_path("/usr/bin/pkexec"));
        assert!(is_trusted_bin_path("/bin/pkexec"));
        assert!(!is_trusted_bin_path("/tmp/pkexec"));
        assert!(!is_trusted_bin_path("pkexec"));
        assert!(!is_trusted_bin_path("/usr/bin/../bin/pkexec"));
    }

    #[test]
    fn grub_strip_keeps_other_tokens() {
        let input = "quiet splash nvidia_drm.modeset=1 nvidia_drm.fbdev=1 loglevel=3";
        assert_eq!(strip_nvidia_drm_tokens(input), "quiet splash loglevel=3");
        assert!(cmdline_has_nvidia_drm(input));
    }

    #[test]
    fn helper_meta_nobody_fails_root_passes() {
        let nobody = HelperMeta {
            symlink: false,
            regular: true,
            uid: 65534,
            mode: 0o755,
            parent_symlink: false,
            parent_uid: 0,
            parent_mode: 0o755,
        };
        let root = HelperMeta {
            symlink: false,
            regular: true,
            uid: 0,
            mode: 0o755,
            parent_symlink: false,
            parent_uid: 0,
            parent_mode: 0o755,
        };
        assert!(!evaluate_helper_meta(&nobody).trusted);
        assert!(evaluate_helper_meta(&root).trusted);
    }
}
