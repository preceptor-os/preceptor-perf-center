//! Assemble a full 15-check read-only report.

use std::time::Instant;

use crate::checks::{self, ScanContext};
use crate::clock::rfc3339_utc_now;
use crate::host::resolve_scan_root;
use crate::model::{PerfProfile, PerfReport, Summary, SCHEMA_VERSION};
use crate::plan::build_plan;

pub fn run_scan(requested: PerfProfile) -> PerfReport {
    run_named(requested, "scan", true, false)
}

pub fn run_plan(requested: PerfProfile) -> PerfReport {
    run_named(requested, "plan", true, false)
}

pub fn run_status_report(requested: PerfProfile) -> PerfReport {
    run_named(requested, "status", true, true)
}

pub fn run_named(
    requested: PerfProfile,
    command: &str,
    read_only: bool,
    status_slice: bool,
) -> PerfReport {
    let start = Instant::now();
    let ctx = ScanContext::collect(resolve_scan_root(), requested);
    let mut findings = if status_slice {
        checks::run_status_slice(&ctx)
    } else {
        checks::run_all(&ctx)
    };
    let plan = build_plan(&ctx, &findings);
    let summary = Summary::from_findings(&findings);
    findings.shrink_to_fit();
    PerfReport {
        schema_version: SCHEMA_VERSION.to_string(),
        generated_at: rfc3339_utc_now(),
        scan_duration_ms: start.elapsed().as_millis() as u64,
        command: command.to_string(),
        read_only,
        host: ctx.host_info(),
        summary,
        findings,
        plan,
    }
}

pub fn run_scan_at(root: std::path::PathBuf, requested: PerfProfile) -> PerfReport {
    let start = Instant::now();
    let ctx = ScanContext::collect(root, requested);
    let findings = checks::run_all(&ctx);
    let plan = build_plan(&ctx, &findings);
    let summary = Summary::from_findings(&findings);
    PerfReport {
        schema_version: SCHEMA_VERSION.to_string(),
        generated_at: rfc3339_utc_now(),
        scan_duration_ms: start.elapsed().as_millis() as u64,
        command: "scan".into(),
        read_only: true,
        host: ctx.host_info(),
        summary,
        findings,
        plan,
    }
}
