//! clap verbs and flags. Default verb is scan.

use clap::{Parser, Subcommand, ValueEnum};

use crate::model::PerfProfile;

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ProfileArg {
    Auto,
    Laptop,
    Workstation,
}

impl From<ProfileArg> for PerfProfile {
    fn from(value: ProfileArg) -> Self {
        match value {
            ProfileArg::Auto => PerfProfile::Auto,
            ProfileArg::Laptop => PerfProfile::Laptop,
            ProfileArg::Workstation => PerfProfile::Workstation,
        }
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "preceptor-perf-center",
    version,
    about = "Preceptor Performance Center — read-only scan, plan, and Polkit apply",
    disable_help_subcommand = true
)]
pub struct Cli {
    /// Offline self-test: profile matrix, PCI, GRUB tokens, helper argv, schema, templar fixture
    #[arg(long)]
    pub self_test: bool,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Read-only scan of the 15 canonical performance checks
    Scan {
        #[arg(long)]
        json: bool,
        /// Comma-separated tokens: fail,warn,critical,high,medium,low
        #[arg(long)]
        fail_on: Option<String>,
        #[arg(long, value_enum, default_value_t = ProfileArg::Auto)]
        profile: ProfileArg,
    },
    /// Read-only apply/revert plan
    Plan {
        #[arg(long)]
        json: bool,
        #[arg(long, value_enum, default_value_t = ProfileArg::Auto)]
        profile: ProfileArg,
    },
    /// Compact read-only posture
    Status {
        #[arg(long)]
        json: bool,
        #[arg(long, value_enum, default_value_t = ProfileArg::Auto)]
        profile: ProfileArg,
    },
    /// Apply the allowlisted profile through pkexec after --confirm
    Apply {
        #[arg(long)]
        confirm: bool,
        #[arg(long)]
        json: bool,
        #[arg(long, value_enum, default_value_t = ProfileArg::Auto)]
        profile: ProfileArg,
    },
    /// Revert helper MANIFEST entries after --confirm
    Revert {
        #[arg(long)]
        confirm: bool,
        #[arg(long)]
        json: bool,
    },
}

impl Commands {
    pub fn default_scan() -> Self {
        Self::Scan {
            json: false,
            fail_on: None,
            profile: ProfileArg::Auto,
        }
    }
}
