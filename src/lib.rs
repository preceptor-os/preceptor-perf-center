//! Preceptor Performance Center engine.
//! Scan/plan/status are read-only. Apply/revert require `--confirm`, helper trust, and pkexec.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used)]

pub mod apply;
pub mod checks;
pub mod cli;
pub mod clock;
pub mod host;
pub mod model;
pub mod plan;
pub mod scan;
pub mod self_test;
pub mod status;

pub use apply::{planned_pkexec_argv, HELPER_PATH, PKEXEC_PATH};
pub use checks::CANONICAL_CHECK_IDS;
pub use host::{normalize_pci_vendor, resolve_scan_root};
pub use model::{PerfAction, PerfProfile, PerfReport, SCHEMA_VERSION};
