#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;
use std::process::Command;

fn templar() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/templar")
}

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_preceptor-perf-center"))
}

fn scan(fail_on: Option<&str>) -> std::process::Output {
    let mut cmd = Command::new(bin());
    cmd.env("PRECEPTOR_PERF_ROOT", templar());
    cmd.args(["scan", "--json"]);
    if let Some(spec) = fail_on {
        cmd.args(["--fail-on", spec]);
    }
    cmd.output().unwrap()
}

#[test]
fn default_scan_exits_zero_even_with_warn_and_fail() {
    let output = scan(None);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn fail_on_warn_and_fail_exit_2() {
    for spec in ["warn", "fail", "FAIL,HIGH", "medium"] {
        let output = scan(Some(spec));
        assert_eq!(
            output.status.code(),
            Some(2),
            "fail-on={spec} stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("\"schema_version\": \"1.0.0\""), "{stdout}");
    }
}

#[test]
fn fail_on_low_does_not_match_templar() {
    let output = scan(Some("low"));
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
}
