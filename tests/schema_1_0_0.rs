#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;
use std::process::Command;

use preceptor_perf_center::checks::CANONICAL_CHECK_IDS;
use preceptor_perf_center::model::PerfReport;
use preceptor_perf_center::scan::run_scan_at;
use preceptor_perf_center::PerfProfile;

fn templar() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/templar")
}

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_preceptor-perf-center"))
}

#[test]
fn templar_scan_emits_schema_1_0_0_and_fifteen_ids_in_order() {
    let report = run_scan_at(templar(), PerfProfile::Auto);
    assert_eq!(report.schema_version, "1.0.0");
    assert_eq!(report.command, "scan");
    assert!(report.read_only);
    assert_eq!(report.findings.len(), 15);
    for (idx, id) in CANONICAL_CHECK_IDS.iter().enumerate() {
        assert_eq!(report.findings[idx].id, *id);
        assert!(!report.findings[idx].recommendation.trim().is_empty());
    }
    assert_eq!(report.host.chassis_type, "10");
    assert_eq!(report.host.resolved_profile, "laptop");
    assert!(!report.host.nvidia_pci_10de);
}

#[test]
fn cli_scan_json_matches_schema_contract() {
    let output = Command::new(bin())
        .env("PRECEPTOR_PERF_ROOT", templar())
        .args(["scan", "--json"])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let report: PerfReport = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report.schema_version, "1.0.0");
    let value: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    for key in [
        "schema_version",
        "generated_at",
        "scan_duration_ms",
        "command",
        "read_only",
        "host",
        "summary",
        "findings",
        "plan",
    ] {
        assert!(value.get(key).is_some(), "missing {key}");
    }
    let generated = value["generated_at"].as_str().unwrap();
    assert!(generated.ends_with('Z'), "{generated}");
    assert_eq!(value["plan"]["reboot_required"], false);
    assert_eq!(value["plan"]["requires_confirm"], true);
    let argv = value["plan"]["pkexec_argv_apply"].as_array().unwrap();
    assert_eq!(argv.len(), 3);
    assert_eq!(argv[0], "/usr/bin/pkexec");
    assert_eq!(argv[1], "/usr/local/libexec/preceptor-perf-apply");
    assert_eq!(argv[2], "apply");
}

#[test]
fn templar_expected_warn_pass_fail_set() {
    let report = run_scan_at(templar(), PerfProfile::Auto);
    let expect = [
        ("perf_profile", "PASS"),
        ("perf_ram_zram", "PASS"),
        ("perf_tmp_mount", "PASS"),
        ("perf_thp", "PASS"),
        ("perf_swappiness", "PASS"),
        ("perf_power", "PASS"),
        ("perf_cpu_governor", "WARN"),
        ("perf_nvidia_pci", "PASS"),
        ("perf_tmp_caches", "WARN"),
        ("perf_wifi_band", "WARN"),
        ("perf_idle_services", "WARN"),
        ("perf_sysctl_conflicts", "WARN"),
        ("perf_bios_age", "WARN"),
        ("perf_thermal", "PASS"),
        ("perf_helper", "FAIL"),
    ];
    for (id, status) in expect {
        let finding = report.findings.iter().find(|f| f.id == id).unwrap();
        assert_eq!(
            finding.status.as_str(),
            status,
            "{id} evidence={}",
            finding.evidence
        );
    }
    let wifi = report
        .findings
        .iter()
        .find(|f| f.id == "perf_wifi_band")
        .unwrap();
    assert!(wifi.evidence.contains("2452"), "{}", wifi.evidence);
    let bios = report
        .findings
        .iter()
        .find(|f| f.id == "perf_bios_age")
        .unwrap();
    assert!(bios.evidence.contains("R0YET54W"), "{}", bios.evidence);
}

#[test]
fn helper_root_sidecar_passes_and_nobody_fails() {
    use preceptor_perf_center::host::{evaluate_helper_meta, inspect_helper, HelperMeta};

    let nobody = inspect_helper(&templar());
    assert!(nobody.present);
    assert!(!nobody.trusted, "{}", nobody.reason);

    let root_meta = HelperMeta {
        symlink: false,
        regular: true,
        uid: 0,
        mode: 0o755,
        parent_symlink: false,
        parent_uid: 0,
        parent_mode: 0o755,
    };
    let nobody_meta = HelperMeta {
        uid: 65534,
        ..root_meta.clone()
    };
    assert!(evaluate_helper_meta(&root_meta).trusted);
    assert!(!evaluate_helper_meta(&nobody_meta).trusted);
}
