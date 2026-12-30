use crate::checks::ScanContext;
use crate::host::thp_enabled;
use crate::model::{Finding, Severity};

pub fn check(ctx: &ScanContext) -> Finding {
    match thp_enabled(ctx.root()) {
        Some(thp) if thp.contains("[madvise]") => Finding::pass(
            "perf_thp",
            "Transparent hugepages",
            "thp",
            thp,
            "Keep transparent hugepages on madvise. Never recommend always.",
            true,
        ),
        Some(thp) => Finding::warn(
            "perf_thp",
            "Transparent hugepages not madvise",
            "thp",
            format!("state={thp} target=madvise"),
            "Set transparent hugepages to madvise. The helper never recommends always.",
            true,
            Severity::Medium,
        ),
        None => Finding::warn(
            "perf_thp",
            "Transparent hugepages unreadable",
            "thp",
            "sysfs transparent_hugepage/enabled unavailable",
            "Expose THP sysfs and set madvise. The helper never recommends always.",
            true,
            Severity::Low,
        ),
    }
}
