//! Read-only apply/revert plan derived from findings.

use crate::apply::{planned_pkexec_argv, HELPER_PATH};
use crate::checks::ScanContext;
use crate::host::{inspect_helper, swappiness_for};
use crate::model::{ApplyPlan, Finding, FindingStatus, ManualOnlyItem, PerfAction, PlanStep};

pub fn build_plan(ctx: &ScanContext, findings: &[Finding]) -> ApplyPlan {
    let trust = inspect_helper(ctx.root());
    let target = swappiness_for(ctx.resolved);
    let mut steps = Vec::new();
    let mut order = 1_u32;

    let mut push_step = |id: &str, detail: String| {
        steps.push(PlanStep {
            order,
            id: id.to_string(),
            apply_eligible: true,
            detail,
        });
        order = order.saturating_add(1);
    };

    push_step(
        "write_sysctl_dropin",
        format!("Write /etc/sysctl.d/zz-preceptor-perf.conf vm.swappiness={target}"),
    );
    push_step(
        "write_thp_tmpfiles",
        "Write /etc/tmpfiles.d/preceptor-perf-thp.conf madvise".into(),
    );
    push_step(
        "enable_ac_performance_unit",
        "Write /etc/systemd/system/preceptor-perf.service (AC powerprofilesctl set performance)"
            .into(),
    );
    if ctx.nvidia_pci_10de {
        push_step(
            "grub_nvidia_tokens",
            "Keep nvidia_drm tokens in /etc/default/grub because PCI 10de is present".into(),
        );
    } else {
        push_step(
            "grub_nvidia_tokens",
            "Strip nvidia_drm tokens from /etc/default/grub because PCI 10de is absent".into(),
        );
    }
    push_step(
        "tmp_fstab_flags",
        "Ensure /tmp tmpfs fstab line has nosuid,nodev when present".into(),
    );
    push_step(
        "user_cache_environment",
        "Write environment.d so PKEXEC_UID caches stay off /tmp".into(),
    );

    let mut manual_only = Vec::new();
    for finding in findings {
        if finding.manual_only && finding.status != FindingStatus::Pass {
            manual_only.push(ManualOnlyItem {
                id: finding.id.clone(),
                recommendation: finding.recommendation.clone(),
            });
        }
    }

    ApplyPlan {
        helper_path: HELPER_PATH.to_string(),
        helper_trusted: trust.trusted,
        pkexec_argv_apply: planned_pkexec_argv(PerfAction::Apply)
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        pkexec_argv_revert: planned_pkexec_argv(PerfAction::Revert)
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        requires_confirm: true,
        reboot_required: false,
        steps,
        manual_only,
    }
}
