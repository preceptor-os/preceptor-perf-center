use crate::checks::ScanContext;
use crate::host::inspect_helper;
use crate::model::{Finding, Severity};

pub fn check(ctx: &ScanContext) -> Finding {
    check_with_apply_attempt(ctx, false)
}

pub fn check_with_apply_attempt(ctx: &ScanContext, apply_attempted: bool) -> Finding {
    let trust = inspect_helper(ctx.root());
    if !trust.present {
        return Finding::warn(
            "perf_helper",
            "Polkit helper absent",
            "polkit",
            trust.reason,
            "Install /usr/local/libexec/preceptor-perf-apply as root:root 0755. Apply fails closed without a trusted helper.",
            false,
            Severity::Medium,
        );
    }
    if trust.trusted {
        return Finding::pass(
            "perf_helper",
            "Polkit helper",
            "polkit",
            trust.reason,
            "Keep the helper root-owned, regular, and not group/other-writable.",
            false,
        );
    }
    let severity = if apply_attempted {
        Severity::Critical
    } else {
        Severity::High
    };
    Finding::fail(
        "perf_helper",
        "Polkit helper untrusted",
        "polkit",
        trust.reason,
        "Replace the helper with a root-owned regular file. Apply fails closed on symlink, non-root owner, or writable mode.",
        false,
        severity,
    )
}
