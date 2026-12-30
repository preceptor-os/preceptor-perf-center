use crate::checks::ScanContext;
use crate::host::cache_paths_under_tmp;
use crate::model::{Finding, Severity};

pub fn check(ctx: &ScanContext) -> Finding {
    let hits = cache_paths_under_tmp(ctx.root());
    if hits.is_empty() {
        Finding::pass(
            "perf_tmp_caches",
            "Build caches off /tmp",
            "environment",
            "TMPDIR/CARGO_TARGET_DIR/TRIVY_CACHE_DIR not under /tmp",
            "Keep compiler and scanner caches off /tmp so tmpfs pressure stays low.",
            true,
        )
    } else {
        Finding::warn(
            "perf_tmp_caches",
            "Caches resolve under /tmp",
            "environment",
            hits.join(" "),
            "Point TMPDIR, CARGO_TARGET_DIR, and TRIVY_CACHE_DIR away from /tmp. Apply can write environment.d for the pkexec user.",
            true,
            Severity::Medium,
        )
    }
}
