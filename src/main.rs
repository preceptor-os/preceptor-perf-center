#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used)]

use std::io::Write;
use std::process::ExitCode;

use clap::error::ErrorKind;
use clap::Parser;
use preceptor_perf_center::apply::{run_apply, run_revert, ApplyError, EXIT_INTERNAL, EXIT_USAGE};
use preceptor_perf_center::cli::{Cli, Commands};
use preceptor_perf_center::model::PerfReport;
use preceptor_perf_center::scan::{run_plan, run_scan};
use preceptor_perf_center::self_test::run_self_test;
use preceptor_perf_center::status::run_status;

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) => {
            let _ = err.print();
            return match err.kind() {
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => ExitCode::SUCCESS,
                _ => ExitCode::from(EXIT_USAGE as u8),
            };
        }
    };

    if cli.self_test {
        return match run_self_test() {
            Ok(msg) => {
                println!("{msg}");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("SELF_TEST_FAIL: {err}");
                ExitCode::from(EXIT_FAIL_SELF)
            }
        };
    }

    let command = cli.command.unwrap_or_else(Commands::default_scan);
    match command {
        Commands::Scan {
            json,
            fail_on,
            profile,
        } => {
            let report = run_scan(profile.into());
            if let Err(code) = emit(&report, json) {
                return ExitCode::from(code as u8);
            }
            if let Some(spec) = fail_on {
                if report.should_fail_on(&spec) {
                    return ExitCode::from(2);
                }
            }
            ExitCode::SUCCESS
        }
        Commands::Plan { json, profile } => {
            let report = run_plan(profile.into());
            match emit(&report, json) {
                Ok(()) => ExitCode::SUCCESS,
                Err(code) => ExitCode::from(code as u8),
            }
        }
        Commands::Status { json, profile } => {
            let report = run_status(profile.into());
            match emit(&report, json) {
                Ok(()) => ExitCode::SUCCESS,
                Err(code) => ExitCode::from(code as u8),
            }
        }
        Commands::Apply {
            confirm,
            json,
            profile,
        } => finish_privileged(run_apply(confirm, profile.into()), json),
        Commands::Revert { confirm, json } => finish_privileged(run_revert(confirm), json),
    }
}

const EXIT_FAIL_SELF: u8 = 1;

fn finish_privileged(result: Result<(PerfReport, i32), ApplyError>, json: bool) -> ExitCode {
    match result {
        Ok((report, code)) => {
            if let Err(emit_code) = emit(&report, json) {
                return ExitCode::from(emit_code as u8);
            }
            ExitCode::from(code as u8)
        }
        Err(ApplyError::Usage(msg)) => {
            eprintln!("{msg}");
            ExitCode::from(EXIT_USAGE as u8)
        }
        Err(ApplyError::Internal(msg)) => {
            eprintln!("{msg}");
            ExitCode::from(EXIT_INTERNAL as u8)
        }
    }
}

fn emit(report: &PerfReport, json: bool) -> Result<(), i32> {
    if json {
        match serde_json::to_string_pretty(report) {
            Ok(payload) => {
                let mut stdout = std::io::stdout();
                if writeln!(stdout, "{payload}").is_err() {
                    return Err(EXIT_INTERNAL);
                }
                Ok(())
            }
            Err(err) => {
                eprintln!("JSON serialize failed: {err}");
                Err(EXIT_INTERNAL)
            }
        }
    } else {
        print_human(report);
        Ok(())
    }
}

fn print_human(report: &PerfReport) {
    println!(
        "preceptor-perf-center {} | {} | {} ms | schema {}",
        report.command, report.summary.gate_status, report.scan_duration_ms, report.schema_version
    );
    println!(
        "host={} profile={} chassis={} nvidia_10de={} ac_online={}",
        report.host.hostname,
        report.host.resolved_profile,
        report.host.chassis_type,
        report.host.nvidia_pci_10de,
        report.host.ac_online
    );
    println!(
        "PASS={} WARN={} FAIL={} CRITICAL={} HIGH={} MEDIUM={} LOW={} INFO={}",
        report.summary.pass_count,
        report.summary.warn_count,
        report.summary.fail_count,
        report.summary.critical_count,
        report.summary.high_count,
        report.summary.medium_count,
        report.summary.low_count,
        report.summary.info_count
    );
    for finding in &report.findings {
        println!(
            "  [{} / {}] {} — {} ({})",
            finding.status.as_str(),
            finding.severity.as_str(),
            finding.id,
            finding.title,
            finding.evidence
        );
        println!("      {}", finding.recommendation);
    }
}
