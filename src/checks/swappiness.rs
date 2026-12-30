use crate::checks::ScanContext;
use crate::host::{live_swappiness, swappiness_for};
use crate::model::{Finding, Severity};

pub fn check(ctx: &ScanContext) -> Finding {
    let target = swappiness_for(ctx.resolved);
    let live = live_swappiness(ctx.root()).unwrap_or_else(|| "unknown".into());
    let evidence = format!(
        "live={live} target={target} profile={}",
        ctx.resolved.as_str()
    );
    if live == target.to_string() {
        Finding::pass(
            "perf_swappiness",
            "vm.swappiness",
            "sysctl",
            evidence,
            "Keep vm.swappiness at the profile target through the zz drop-in.",
            true,
        )
    } else {
        Finding::warn(
            "perf_swappiness",
            "vm.swappiness off target",
            "sysctl",
            evidence,
            "Apply writes vm.swappiness in /etc/sysctl.d/zz-preceptor-perf.conf only.",
            true,
            Severity::Medium,
        )
    }
}
