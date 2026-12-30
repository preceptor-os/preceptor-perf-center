//! Confirm gate, helper trust, and pkexec argv. Scan never calls this module's exec path.

use std::env;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use crate::checks::{self, ScanContext};
use crate::clock::rfc3339_utc_now;
use crate::host::{
    detect_profile_from_chassis, inspect_helper_fs, is_live_root, read_chassis_type,
    resolve_scan_root, resolve_trusted_bin,
};
use crate::model::{
    Finding, PerfAction, PerfProfile, PerfReport, Severity, Summary, SCHEMA_VERSION,
};
use crate::plan::build_plan;
use crate::scan::run_status_report;

pub const HELPER_PATH: &str = "/usr/local/libexec/preceptor-perf-apply";
pub const PKEXEC_PATH: &str = "/usr/bin/pkexec";

pub const EXIT_OK: i32 = 0;
pub const EXIT_FAIL: i32 = 2;
pub const EXIT_INTERNAL: i32 = 1;
pub const EXIT_USAGE: i32 = 64;
pub const EXIT_HELPER_REFUSE: i32 = 66;

#[derive(Debug)]
pub enum ApplyError {
    Usage(String),
    Internal(String),
}

pub fn planned_pkexec_argv(action: PerfAction) -> [&'static str; 3] {
    [PKEXEC_PATH, HELPER_PATH, action.as_str()]
}

pub fn fixture_root_blocks_apply() -> bool {
    !is_live_root(&resolve_scan_root())
}

pub fn run_apply(confirm: bool, requested: PerfProfile) -> Result<(PerfReport, i32), ApplyError> {
    run_privileged(PerfAction::Apply, confirm, Some(requested))
}

pub fn run_revert(confirm: bool) -> Result<(PerfReport, i32), ApplyError> {
    run_privileged(PerfAction::Revert, confirm, None)
}

fn run_privileged(
    action: PerfAction,
    confirm: bool,
    requested: Option<PerfProfile>,
) -> Result<(PerfReport, i32), ApplyError> {
    if !confirm {
        return Err(ApplyError::Usage(format!(
            "{} requires --confirm; pkexec is not started",
            action.as_str()
        )));
    }
    if fixture_root_blocks_apply() {
        return Err(ApplyError::Usage(
            "PRECEPTOR_PERF_ROOT is a test hook; apply/revert refuse fixture roots and do not start pkexec"
                .into(),
        ));
    }
    if let Some(profile) = requested {
        if profile != PerfProfile::Auto {
            let detected = detect_profile_from_chassis(&read_chassis_type(Path::new("/")));
            if profile != detected {
                return Err(ApplyError::Usage(format!(
                    "requested profile {} disagrees with detected chassis profile {}; apply refused",
                    profile.as_str(),
                    detected.as_str()
                )));
            }
        }
    }

    let start = Instant::now();
    let Some(pkexec) = resolve_pkexec() else {
        return Err(ApplyError::Internal(
            "pkexec not found at /usr/bin/pkexec or /bin/pkexec".into(),
        ));
    };
    let trust = inspect_helper_fs(Path::new(HELPER_PATH));
    if !trust.trusted {
        let report = helper_blocked_report(
            action,
            requested.unwrap_or(PerfProfile::Auto),
            &trust.reason,
            start,
        );
        return Ok((report, EXIT_FAIL));
    }

    let argv = planned_pkexec_argv(action);
    if argv[0] != PKEXEC_PATH || argv[1] != HELPER_PATH {
        return Err(ApplyError::Internal(
            "pkexec argv is not the frozen triple".into(),
        ));
    }
    if argv[2] != "apply" && argv[2] != "revert" {
        return Err(ApplyError::Internal(
            "helper verb must be apply|revert".into(),
        ));
    }

    let mut cmd = Command::new(pkexec);
    cmd.arg(HELPER_PATH).arg(action.as_str());
    cmd.env_clear();
    cmd.env("PATH", "/usr/bin:/bin");
    cmd.env("LC_ALL", "C");
    for key in [
        "DBUS_SESSION_BUS_ADDRESS",
        "DISPLAY",
        "XDG_RUNTIME_DIR",
        "HOME",
        "USER",
        "LOGNAME",
    ] {
        if let Ok(val) = env::var(key) {
            cmd.env(key, val);
        }
    }

    let output = cmd
        .output()
        .map_err(|e| ApplyError::Internal(format!("failed to start pkexec: {e}")))?;
    let code = output.status.code().unwrap_or(EXIT_FAIL);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);

    let mut report = run_status_report(requested.unwrap_or(PerfProfile::Auto));
    report.command = action.as_str().to_string();
    report.read_only = false;
    report.scan_duration_ms = start.elapsed().as_millis() as u64;
    report.generated_at = rfc3339_utc_now();

    let exec_finding = if output.status.success() {
        Finding::pass(
            "perf_helper_exec",
            "Polkit perf helper",
            "polkit",
            format!("argv={:?} status=0 stdout={}", argv, stdout.trim()),
            "Helper completed. Review status findings after apply or revert.",
            false,
        )
    } else {
        Finding::fail(
            "perf_helper_exec",
            "Polkit perf helper",
            "polkit",
            format!(
                "argv={:?} status={code} stderr={}",
                argv,
                stderr.trim()
            ),
            "Helper or pkexec failed. Scan remains read-only; retry only after the helper is trusted.",
            false,
            Severity::High,
        )
    };
    report.findings.push(exec_finding);
    report.summary = Summary::from_findings(&report.findings);

    let exit = if output.status.success() {
        EXIT_OK
    } else if code == EXIT_HELPER_REFUSE {
        EXIT_HELPER_REFUSE
    } else if code == EXIT_USAGE {
        EXIT_USAGE
    } else {
        EXIT_FAIL
    };
    Ok((report, exit))
}

fn resolve_pkexec() -> Option<&'static str> {
    resolve_trusted_bin(&[PKEXEC_PATH, "/bin/pkexec"])
}

fn helper_blocked_report(
    action: PerfAction,
    requested: PerfProfile,
    reason: &str,
    start: Instant,
) -> PerfReport {
    let ctx = ScanContext::collect(resolve_scan_root(), requested);
    let mut findings = checks::run_status_slice(&ctx);
    if let Some(helper) = findings.iter_mut().find(|f| f.id == "perf_helper") {
        *helper = checks::helper::check_with_apply_attempt(&ctx, true);
    }
    findings.push(Finding::fail(
        "perf_helper_exec",
        "Polkit perf helper",
        "polkit",
        reason.to_string(),
        "Apply fails closed until the helper is a root-owned regular file.",
        false,
        Severity::Critical,
    ));
    let plan = build_plan(&ctx, &findings);
    PerfReport {
        schema_version: SCHEMA_VERSION.to_string(),
        generated_at: rfc3339_utc_now(),
        scan_duration_ms: start.elapsed().as_millis() as u64,
        command: action.as_str().to_string(),
        read_only: false,
        host: ctx.host_info(),
        summary: Summary::from_findings(&findings),
        findings,
        plan,
    }
}
