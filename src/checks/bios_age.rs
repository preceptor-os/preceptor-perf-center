use crate::checks::ScanContext;
use crate::clock::{age_months, parse_bios_date, utc_today};
use crate::host::{bios_date, bios_version};
use crate::model::{Finding, Severity};

pub fn check(ctx: &ScanContext) -> Finding {
    let version = bios_version(ctx.root()).unwrap_or_else(|| "unknown".into());
    let Some(raw_date) = bios_date(ctx.root()) else {
        return Finding::warn(
            "perf_bios_age",
            "BIOS date unreadable",
            "dmi",
            format!("bios_version={version} bios_date=unreadable"),
            "Update firmware from the vendor. The helper never flashes BIOS.",
            false,
            Severity::Low,
        );
    };
    let Some(parsed) = parse_bios_date(&raw_date) else {
        return Finding::warn(
            "perf_bios_age",
            "BIOS date unreadable",
            "dmi",
            format!("bios_version={version} bios_date={raw_date}"),
            "Update firmware from the vendor. The helper never flashes BIOS.",
            false,
            Severity::Low,
        );
    };
    let today = utc_today();
    let age = age_months(parsed, today);
    let evidence = format!(
        "bios_date={raw_date} parsed={:04}-{:02}-{:02} version={version} age_months={age}",
        parsed.0, parsed.1, parsed.2
    );
    if age > 24 {
        Finding::warn(
            "perf_bios_age",
            "BIOS older than 24 months",
            "dmi",
            evidence,
            "Update firmware from the vendor. The helper never flashes BIOS.",
            false,
            Severity::Medium,
        )
    } else {
        Finding::pass(
            "perf_bios_age",
            "BIOS age",
            "dmi",
            evidence,
            "Keep firmware current from the vendor. The helper never flashes BIOS.",
            false,
        )
    }
}
