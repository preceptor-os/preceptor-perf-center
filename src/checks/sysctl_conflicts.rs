use crate::checks::ScanContext;
use crate::host::collect_sysctl_conflicts;
use crate::model::{Finding, Severity};

pub fn check(ctx: &ScanContext) -> Finding {
    let conflicts = collect_sysctl_conflicts(ctx.root());
    if conflicts.is_empty() {
        return Finding::pass(
            "perf_sysctl_conflicts",
            "sysctl.d conflict report",
            "sysctl",
            "no conflicting values across sysctl.d drop-ins",
            "Keep a single winning value per key. Apply writes only the zz-preceptor-perf.conf drop-in.",
            true,
        );
    }
    let summary = conflicts
        .iter()
        .map(|c| {
            format!(
                "{} winner={}:{} sources=[{}]",
                c.key,
                c.winner_file,
                c.winner_value,
                c.sources.join(", ")
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    Finding::warn(
        "perf_sysctl_conflicts",
        "Conflicting sysctl.d values",
        "sysctl",
        summary,
        "Last lexicographic drop-in wins. Apply writes only zz-preceptor-perf.conf and never hardening keys.",
        true,
        Severity::Medium,
    )
}
