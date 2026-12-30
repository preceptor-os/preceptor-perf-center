//! Offline self-test. Never calls pkexec and never writes /etc.

use std::env;
use std::path::PathBuf;

use crate::apply::planned_pkexec_argv;
use crate::checks::CANONICAL_CHECK_IDS;
use crate::host::{
    detect_profile_from_chassis, normalize_pci_vendor, strip_nvidia_drm_tokens, swappiness_for,
};
use crate::model::{FindingStatus, PerfAction, PerfProfile, SCHEMA_VERSION};
use crate::scan::run_scan_at;

pub fn run_self_test() -> Result<String, String> {
    profile_matrix()?;
    pci_and_grub()?;
    helper_argv()?;
    schema_fields()?;
    templar_fixture()?;
    Ok("SELF_TEST_OK: profile matrix + PCI normalize + GRUB strip + helper argv + schema 1.0.0 + templar fixture".into())
}

fn profile_matrix() -> Result<(), String> {
    if PerfProfile::parse("auto") != Some(PerfProfile::Auto)
        || PerfProfile::parse("laptop") != Some(PerfProfile::Laptop)
        || PerfProfile::parse("workstation") != Some(PerfProfile::Workstation)
        || PerfProfile::parse("desktop").is_some()
    {
        return Err("profile parser rejected canonical auto|laptop|workstation matrix".into());
    }
    if swappiness_for(PerfProfile::Laptop) != 60 || swappiness_for(PerfProfile::Workstation) != 10 {
        return Err("laptop/workstation swappiness matrix mismatch".into());
    }
    if detect_profile_from_chassis("10") != PerfProfile::Laptop
        || detect_profile_from_chassis("3") != PerfProfile::Workstation
    {
        return Err("chassis 10/3 profile matrix mismatch".into());
    }
    Ok(())
}

fn pci_and_grub() -> Result<(), String> {
    if normalize_pci_vendor("0x10DE").as_deref() != Some("10de") {
        return Err("PCI vendor normalize failed for 0x10DE".into());
    }
    let stripped =
        strip_nvidia_drm_tokens("quiet splash nvidia_drm.modeset=1 nvidia_drm.fbdev=1 loglevel=3");
    if stripped != "quiet splash loglevel=3" {
        return Err(format!(
            "GRUB token strip kept unexpected tokens: {stripped}"
        ));
    }
    Ok(())
}

fn helper_argv() -> Result<(), String> {
    let apply = planned_pkexec_argv(PerfAction::Apply);
    let revert = planned_pkexec_argv(PerfAction::Revert);
    if apply
        != [
            "/usr/bin/pkexec",
            "/usr/local/libexec/preceptor-perf-apply",
            "apply",
        ]
    {
        return Err("pkexec apply argv drifted from the frozen triple".into());
    }
    if revert
        != [
            "/usr/bin/pkexec",
            "/usr/local/libexec/preceptor-perf-apply",
            "revert",
        ]
    {
        return Err("pkexec revert argv drifted from the frozen triple".into());
    }
    if apply
        .iter()
        .any(|a| a.contains("target/release") || a.contains("/home/"))
    {
        return Err("pkexec argv leaked a user-writable binary path".into());
    }
    Ok(())
}

fn schema_fields() -> Result<(), String> {
    if SCHEMA_VERSION != "1.0.0" {
        return Err("schema_version is not 1.0.0".into());
    }
    if CANONICAL_CHECK_IDS.len() != 15 {
        return Err("canonical check id count is not 15".into());
    }
    Ok(())
}

fn templar_fixture() -> Result<(), String> {
    let dir = locate_templar_fixture().ok_or_else(|| {
        "templar fixture not found (tests/fixtures/templar or PRECEPTOR_PERF_FIXTURE)".to_string()
    })?;
    let report = run_scan_at(dir, PerfProfile::Auto);

    if report.schema_version != "1.0.0" {
        return Err("templar scan schema_version drifted".into());
    }
    if report.findings.len() != 15 {
        return Err(format!(
            "templar scan emitted {} findings, expected 15",
            report.findings.len()
        ));
    }
    for (idx, id) in CANONICAL_CHECK_IDS.iter().enumerate() {
        if report.findings[idx].id != *id {
            return Err(format!(
                "templar finding order mismatch at {idx}: {} != {id}",
                report.findings[idx].id
            ));
        }
        if report.findings[idx].recommendation.trim().is_empty() {
            return Err(format!("empty recommendation for {id}"));
        }
    }

    let expect = [
        ("perf_profile", FindingStatus::Pass),
        ("perf_ram_zram", FindingStatus::Pass),
        ("perf_tmp_mount", FindingStatus::Pass),
        ("perf_thp", FindingStatus::Pass),
        ("perf_swappiness", FindingStatus::Pass),
        ("perf_power", FindingStatus::Pass),
        ("perf_cpu_governor", FindingStatus::Warn),
        ("perf_nvidia_pci", FindingStatus::Pass),
        ("perf_tmp_caches", FindingStatus::Warn),
        ("perf_wifi_band", FindingStatus::Warn),
        ("perf_idle_services", FindingStatus::Warn),
        ("perf_sysctl_conflicts", FindingStatus::Warn),
        ("perf_bios_age", FindingStatus::Warn),
        ("perf_thermal", FindingStatus::Pass),
        ("perf_helper", FindingStatus::Fail),
    ];
    for (id, status) in expect {
        let finding = report
            .findings
            .iter()
            .find(|f| f.id == id)
            .ok_or_else(|| format!("missing finding {id}"))?;
        if finding.status != status {
            return Err(format!(
                "templar {id} status {} expected {}",
                finding.status.as_str(),
                status.as_str()
            ));
        }
    }
    if report.host.chassis_type != "10" || report.host.resolved_profile != "laptop" {
        return Err("templar host profile is not laptop chassis 10".into());
    }
    if report.host.nvidia_pci_10de {
        return Err("templar fixture must not report PCI 10de".into());
    }
    Ok(())
}

pub fn locate_templar_fixture() -> Option<PathBuf> {
    if let Ok(raw) = env::var("PRECEPTOR_PERF_FIXTURE") {
        let path = PathBuf::from(raw);
        if path.is_dir() {
            return Some(path);
        }
    }
    let baked = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/templar");
    if baked.is_dir() {
        return Some(baked);
    }
    let cwd = env::current_dir().ok()?.join("tests/fixtures/templar");
    if cwd.is_dir() {
        return Some(cwd);
    }
    None
}
