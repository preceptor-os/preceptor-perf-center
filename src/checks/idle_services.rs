use crate::checks::ScanContext;
use crate::host::{unit_state, wwan_present};
use crate::model::{Finding, Severity};

const BASE_UNITS: &[&str] = &[
    "bluetooth.service",
    "cups.service",
    "cups-browsed.service",
    "avahi-daemon.service",
];

pub fn check(ctx: &ScanContext) -> Finding {
    let mut units: Vec<&str> = BASE_UNITS.to_vec();
    if !wwan_present(ctx.root()) {
        units.push("ModemManager.service");
    }
    let mut noisy = Vec::new();
    let mut evidence_parts = Vec::new();
    for unit in units {
        let state = unit_state(ctx.root(), unit);
        evidence_parts.push(format!(
            "{unit}:enabled={} active={}",
            state.enabled, state.active
        ));
        let enabled = state.enabled == "enabled" || state.enabled == "enabled-runtime";
        let active = state.active == "active";
        if enabled && active {
            noisy.push(unit.to_string());
        }
    }
    let evidence = evidence_parts.join("; ");
    if noisy.is_empty() {
        Finding::pass(
            "perf_idle_services",
            "Idle services",
            "systemd",
            evidence,
            "Idle services are advisory in v1. The helper never disables units.",
            false,
        )
    } else {
        Finding::warn(
            "perf_idle_services",
            "Allowlisted idle services enabled and active",
            "systemd",
            format!("noisy=[{}] {evidence}", noisy.join(",")),
            "Idle services are advisory in v1. Disable unused units manually if they are not needed. The helper never disables them.",
            false,
            Severity::Medium,
        )
    }
}
