//! Canonical 15 performance checks, in ARCHITECTURE.md scan order.

pub mod bios_age;
pub mod cpu_governor;
pub mod helper;
pub mod idle_services;
pub mod nvidia_pci;
pub mod power;
pub mod profile;
pub mod ram_zram;
pub mod swappiness;
pub mod sysctl_conflicts;
pub mod thermal;
pub mod thp;
pub mod tmp_caches;
pub mod tmp_mount;
pub mod wifi_band;

use std::path::{Path, PathBuf};

use crate::host::{self, ac_online, nvidia_pci_10de_present, read_chassis_type, resolve_profile};
use crate::model::{Finding, HostInfo, PerfProfile};

pub const CANONICAL_CHECK_IDS: [&str; 15] = [
    "perf_profile",
    "perf_ram_zram",
    "perf_tmp_mount",
    "perf_thp",
    "perf_swappiness",
    "perf_power",
    "perf_cpu_governor",
    "perf_nvidia_pci",
    "perf_tmp_caches",
    "perf_wifi_band",
    "perf_idle_services",
    "perf_sysctl_conflicts",
    "perf_bios_age",
    "perf_thermal",
    "perf_helper",
];

pub const STATUS_CHECK_IDS: [&str; 8] = [
    "perf_profile",
    "perf_swappiness",
    "perf_sysctl_conflicts",
    "perf_nvidia_pci",
    "perf_thp",
    "perf_power",
    "perf_tmp_mount",
    "perf_helper",
];

#[derive(Debug, Clone)]
pub struct ScanContext {
    pub root: PathBuf,
    pub requested: PerfProfile,
    pub resolved: PerfProfile,
    pub chassis: String,
    pub nvidia_pci_10de: bool,
    pub ac_online: Option<bool>,
}

impl ScanContext {
    pub fn collect(root: PathBuf, requested: PerfProfile) -> Self {
        let chassis = read_chassis_type(&root);
        let resolved = resolve_profile(requested, &root);
        let nvidia = nvidia_pci_10de_present(&root);
        let ac = ac_online(&root);
        Self {
            root,
            requested,
            resolved,
            chassis,
            nvidia_pci_10de: nvidia,
            ac_online: ac,
        }
    }

    pub fn host_info(&self) -> HostInfo {
        HostInfo {
            hostname: host::hostname(&self.root),
            os_name: host::os_name(&self.root),
            kernel: host::kernel(&self.root),
            chassis_type: self.chassis.clone(),
            requested_profile: self.requested.as_str().to_string(),
            resolved_profile: self.resolved.as_str().to_string(),
            nvidia_pci_10de: self.nvidia_pci_10de,
            ac_online: self.ac_online.unwrap_or(false),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

pub fn run_all(ctx: &ScanContext) -> Vec<Finding> {
    vec![
        profile::check(ctx),
        ram_zram::check(ctx),
        tmp_mount::check(ctx),
        thp::check(ctx),
        swappiness::check(ctx),
        power::check(ctx),
        cpu_governor::check(ctx),
        nvidia_pci::check(ctx),
        tmp_caches::check(ctx),
        wifi_band::check(ctx),
        idle_services::check(ctx),
        sysctl_conflicts::check(ctx),
        bios_age::check(ctx),
        thermal::check(ctx),
        helper::check(ctx),
    ]
}

pub fn run_status_slice(ctx: &ScanContext) -> Vec<Finding> {
    run_all(ctx)
        .into_iter()
        .filter(|f| STATUS_CHECK_IDS.contains(&f.id.as_str()))
        .collect()
}
