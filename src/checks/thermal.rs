use crate::checks::ScanContext;
use crate::host::{hwmon_fan_inputs, thermal_pkg_millicelsius};
use crate::model::{Finding, FindingStatus, Severity};

pub fn check(ctx: &ScanContext) -> Finding {
    let Some((zone, temp)) = thermal_pkg_millicelsius(ctx.root()) else {
        return Finding::warn(
            "perf_thermal",
            "Thermal sensors unreadable",
            "thermal",
            "no thermal_zone temperature",
            "Expose x86_pkg_temp. Thermal posture is advisory; the helper does not change fans.",
            false,
            Severity::Low,
        );
    };
    let fans = hwmon_fan_inputs(ctx.root());
    let fans_stalled = !fans.is_empty() && fans.iter().all(|v| *v == 0) && temp >= 85_000;
    let (mut status, mut severity, title) = if temp < 85_000 {
        (FindingStatus::Pass, Severity::Info, "Package temperature")
    } else if temp < 95_000 {
        (
            FindingStatus::Warn,
            Severity::Medium,
            "Package temperature elevated",
        )
    } else {
        (
            FindingStatus::Fail,
            Severity::High,
            "Package temperature critical",
        )
    };
    if fans_stalled {
        match status {
            FindingStatus::Pass => {
                status = FindingStatus::Warn;
                severity = Severity::Medium;
            }
            FindingStatus::Warn => {
                status = FindingStatus::Fail;
                severity = Severity::High;
            }
            FindingStatus::Fail => {}
        }
    }
    let evidence =
        format!("zone={zone} temp_millicelsius={temp} fans={fans:?} fans_stalled={fans_stalled}");
    let recommendation =
        "Keep package temperature below 85 C. Thermal posture is advisory; the helper does not change fans.";
    match status {
        FindingStatus::Pass => Finding::pass(
            "perf_thermal",
            title,
            "thermal",
            evidence,
            recommendation,
            false,
        ),
        FindingStatus::Warn => Finding::warn(
            "perf_thermal",
            title,
            "thermal",
            evidence,
            recommendation,
            false,
            severity,
        ),
        FindingStatus::Fail => Finding::fail(
            "perf_thermal",
            title,
            "thermal",
            evidence,
            recommendation,
            false,
            severity,
        ),
    }
}
