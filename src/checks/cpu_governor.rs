use crate::checks::ScanContext;
use crate::host::{cpu_governor, power_profile};
use crate::model::{Finding, Severity};

pub fn check(ctx: &ScanContext) -> Finding {
    let governor = cpu_governor(ctx.root());
    let power = power_profile(ctx.root());
    let evidence = format!(
        "governor={} ac_online={:?} power_profile={}",
        governor.as_deref().unwrap_or("unreadable"),
        ctx.ac_online,
        power.as_deref().unwrap_or("unreadable")
    );
    if ctx.ac_online == Some(true)
        && power.as_deref() == Some("performance")
        && governor.as_deref() == Some("powersave")
    {
        return Finding::warn(
            "perf_cpu_governor",
            "CPU governor powersave while AC performance",
            "cpufreq",
            evidence,
            "CPU governor is advisory in v1. The helper does not change scaling_governor.",
            false,
            Severity::Medium,
        );
    }
    match governor {
        Some(_) => Finding::pass(
            "perf_cpu_governor",
            "CPU governor",
            "cpufreq",
            evidence,
            "CPU governor is advisory in v1. The helper does not change scaling_governor.",
            false,
        ),
        None => Finding::warn(
            "perf_cpu_governor",
            "CPU governor unreadable",
            "cpufreq",
            evidence,
            "Expose cpu0 scaling_governor. The helper does not change the governor in v1.",
            false,
            Severity::Low,
        ),
    }
}
