use crate::checks::ScanContext;
use crate::host::power_profile;
use crate::model::{Finding, Severity};

pub fn check(ctx: &ScanContext) -> Finding {
    let profile = power_profile(ctx.root());
    match (ctx.ac_online, profile.as_deref()) {
        (Some(true), Some("performance")) => Finding::pass(
            "perf_power",
            "Power profile on AC",
            "power",
            "AC online; powerprofilesctl=performance",
            "Keep the performance power profile while on AC.",
            true,
        ),
        (Some(true), Some(other)) => Finding::warn(
            "perf_power",
            "Power profile on AC is not performance",
            "power",
            format!("AC online; powerprofilesctl={other} target=performance"),
            "On AC, apply enables a oneshot that sets powerprofilesctl to performance.",
            true,
            Severity::Medium,
        ),
        (Some(false), Some(current)) => Finding::pass(
            "perf_power",
            "Power profile on battery",
            "power",
            format!("AC offline; profile={current} oneshot applies only on AC"),
            "The AC oneshot applies performance only when mains power is online.",
            true,
        ),
        _ => Finding::warn(
            "perf_power",
            "Power profile incomplete",
            "power",
            format!(
                "ac_online={:?} power_profile={}",
                ctx.ac_online,
                profile.unwrap_or_else(|| "unreadable".into())
            ),
            "Install power-profiles-daemon and expose AC sysfs so the scan can read the profile.",
            true,
            Severity::Low,
        ),
    }
}
