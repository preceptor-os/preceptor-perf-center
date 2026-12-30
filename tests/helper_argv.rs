#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;
use std::process::Command;

fn helper_path() -> PathBuf {
    let packaging =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packaging/preceptor-perf-apply");
    if packaging.is_file() {
        packaging
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/preceptor-perf-apply")
    }
}

#[test]
fn helper_rejects_extra_args_with_exit_64() {
    let helper = helper_path();
    assert!(helper.is_file(), "missing helper {}", helper.display());
    let extra = Command::new("/usr/bin/bash")
        .arg(&helper)
        .args(["apply", "extra"])
        .output()
        .unwrap();
    assert_eq!(
        extra.status.code(),
        Some(64),
        "helper={} stderr={}",
        helper.display(),
        String::from_utf8_lossy(&extra.stderr)
    );
}

#[test]
fn helper_rejects_unknown_verb_with_exit_64() {
    let helper = helper_path();
    let unknown = Command::new("/usr/bin/bash")
        .arg(&helper)
        .arg("status")
        .output()
        .unwrap();
    assert_eq!(unknown.status.code(), Some(64));
}

#[test]
fn helper_rejects_zero_args_with_exit_64() {
    let helper = helper_path();
    let none = Command::new("/usr/bin/bash").arg(&helper).output().unwrap();
    assert_eq!(none.status.code(), Some(64));
}

#[test]
fn planned_pkexec_argv_is_frozen() {
    use preceptor_perf_center::apply::planned_pkexec_argv;
    use preceptor_perf_center::PerfAction;
    assert_eq!(
        planned_pkexec_argv(PerfAction::Apply),
        [
            "/usr/bin/pkexec",
            "/usr/local/libexec/preceptor-perf-apply",
            "apply"
        ]
    );
    assert_eq!(
        planned_pkexec_argv(PerfAction::Revert),
        [
            "/usr/bin/pkexec",
            "/usr/local/libexec/preceptor-perf-apply",
            "revert"
        ]
    );
}
