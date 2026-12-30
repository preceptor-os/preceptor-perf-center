//! Compact posture slice compatible with the OS CLI status ids.

use crate::model::{PerfProfile, PerfReport};
use crate::scan::run_status_report;

pub fn run_status(requested: PerfProfile) -> PerfReport {
    run_status_report(requested)
}
