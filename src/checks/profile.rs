use crate::checks::ScanContext;
use crate::host::detect_profile_from_chassis;
use crate::model::{Finding, PerfProfile, Severity};

pub fn check(ctx: &ScanContext) -> Finding {
    let detected = detect_profile_from_chassis(&ctx.chassis);
    let evidence = format!(
        "requested={} resolved={} chassis={} detected={}",
        ctx.requested.as_str(),
        ctx.resolved.as_str(),
        ctx.chassis,
        detected.as_str()
    );
    if ctx.requested != PerfProfile::Auto && ctx.requested != detected {
        return Finding::warn(
            "perf_profile",
            "Requested profile disagrees with chassis",
            "dmi",
            evidence,
            "Use --profile auto or the profile that matches the detected chassis. Apply refuses a mismatched profile.",
            false,
            Severity::Medium,
        );
    }
    Finding::pass(
        "perf_profile",
        "Resolved performance profile",
        "dmi",
        evidence,
        "Keep --profile auto unless a one-shot scan must pin laptop or workstation.",
        false,
    )
}
