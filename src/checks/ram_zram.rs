use crate::checks::ScanContext;
use crate::host::{parse_meminfo_kb, swap_usage};
use crate::model::{Finding, PerfProfile, Severity};

pub fn check(ctx: &ScanContext) -> Finding {
    let swap = swap_usage(ctx.root());
    let mem_total = parse_meminfo_kb(ctx.root(), "MemTotal").unwrap_or(0);
    let mem_avail = parse_meminfo_kb(ctx.root(), "MemAvailable").unwrap_or(0);
    let swap_ratio = if swap.size_kb == 0 {
        0.0
    } else {
        swap.used_kb as f64 / swap.size_kb as f64
    };
    let mem_ratio = if mem_total == 0 {
        1.0
    } else {
        mem_avail as f64 / mem_total as f64
    };
    let evidence = format!(
        "zram_present={} swap_used_kb={} swap_size_kb={} swap_ratio={:.2} mem_available_kb={} mem_total_kb={} mem_avail_ratio={:.2}",
        swap.zram_present, swap.used_kb, swap.size_kb, swap_ratio, mem_avail, mem_total, mem_ratio
    );

    if mem_ratio < 0.05 && swap.size_kb > 0 && swap_ratio >= 0.90 {
        return Finding::fail(
            "perf_ram_zram",
            "RAM and swap pressure",
            "memory",
            evidence,
            "Free memory or reduce swap pressure. The helper does not kill processes.",
            false,
            Severity::High,
        );
    }
    if ctx.resolved == PerfProfile::Laptop && !swap.zram_present {
        return Finding::warn(
            "perf_ram_zram",
            "Laptop without zram",
            "memory",
            evidence,
            "Enable zram on laptops so compressed swap absorbs memory spikes.",
            false,
            Severity::Medium,
        );
    }
    if swap.zram_present && swap.size_kb > 0 && swap_ratio >= 0.80 {
        return Finding::warn(
            "perf_ram_zram",
            "zram swap nearly full",
            "memory",
            evidence,
            "zram used/size is at least 0.80. Close memory-heavy apps or add RAM.",
            false,
            Severity::Medium,
        );
    }
    Finding::pass(
        "perf_ram_zram",
        "RAM and zram posture",
        "memory",
        evidence,
        "Keep zram enabled on laptops and watch used/size stay below 0.80.",
        false,
    )
}
