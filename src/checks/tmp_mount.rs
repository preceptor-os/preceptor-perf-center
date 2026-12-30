use crate::checks::ScanContext;
use crate::host::{option_present, tmp_mount, tmp_usage_bytes};
use crate::model::{Finding, Severity};

pub fn check(ctx: &ScanContext) -> Finding {
    let Some(mount) = tmp_mount(ctx.root()) else {
        return Finding::fail(
            "perf_tmp_mount",
            "/tmp mount missing",
            "tmpfs",
            "/tmp absent from proc/mounts",
            "Mount /tmp as tmpfs with nosuid,nodev. Apply can add those flags when a tmpfs fstab line exists.",
            true,
            Severity::High,
        );
    };
    let usage = tmp_usage_bytes(ctx.root());
    let usage_note = match usage {
        Some((size, used)) if size > 0 => {
            let ratio = used as f64 / size as f64;
            format!(" size_bytes={size} used_bytes={used} used_ratio={ratio:.2}")
        }
        _ => String::new(),
    };
    let evidence = format!(
        "fstype={} options={}{usage_note}",
        mount.fstype, mount.options
    );
    let nosuid = option_present(&mount.options, "nosuid");
    let nodev = option_present(&mount.options, "nodev");
    let is_tmpfs = mount.fstype == "tmpfs";
    let high_use = usage
        .map(|(size, used)| size > 0 && (used as f64 / size as f64) >= 0.80)
        .unwrap_or(false);

    if !is_tmpfs || !nosuid || !nodev {
        return Finding::warn(
            "perf_tmp_mount",
            "/tmp flags incomplete",
            "tmpfs",
            evidence,
            "Mount /tmp as tmpfs with nosuid and nodev. The helper can add those flags on an existing tmpfs fstab line.",
            true,
            Severity::Medium,
        );
    }
    if high_use {
        return Finding::warn(
            "perf_tmp_mount",
            "/tmp almost full",
            "tmpfs",
            evidence,
            "Free space on /tmp. Used capacity is at least 80 percent.",
            true,
            Severity::Medium,
        );
    }
    Finding::pass(
        "perf_tmp_mount",
        "/tmp tmpfs flags",
        "tmpfs",
        evidence,
        "Keep /tmp as tmpfs with nosuid,nodev.",
        true,
    )
}
