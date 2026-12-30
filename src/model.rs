//! JSON schema 1.0.0 types. Field names are frozen for Wave 1.

use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: &str = "1.0.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Severity {
    Critical,
    High,
    Medium,
    Low,
    Info,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Critical => "CRITICAL",
            Self::High => "HIGH",
            Self::Medium => "MEDIUM",
            Self::Low => "LOW",
            Self::Info => "INFO",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FindingStatus {
    Pass,
    Warn,
    Fail,
}

impl FindingStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Warn => "WARN",
            Self::Fail => "FAIL",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub status: FindingStatus,
    pub severity: Severity,
    pub title: String,
    pub component: String,
    pub evidence: String,
    pub recommendation: String,
    pub apply_eligible: bool,
    pub manual_only: bool,
}

impl Finding {
    pub fn pass(
        id: &str,
        title: &str,
        component: &str,
        evidence: impl Into<String>,
        recommendation: &str,
        apply_eligible: bool,
    ) -> Self {
        Self {
            id: id.to_string(),
            status: FindingStatus::Pass,
            severity: Severity::Info,
            title: title.to_string(),
            component: component.to_string(),
            evidence: evidence.into(),
            recommendation: recommendation.to_string(),
            apply_eligible,
            manual_only: false,
        }
    }

    pub fn warn(
        id: &str,
        title: &str,
        component: &str,
        evidence: impl Into<String>,
        recommendation: &str,
        apply_eligible: bool,
        severity: Severity,
    ) -> Self {
        Self {
            id: id.to_string(),
            status: FindingStatus::Warn,
            severity,
            title: title.to_string(),
            component: component.to_string(),
            evidence: evidence.into(),
            recommendation: recommendation.to_string(),
            apply_eligible,
            manual_only: !apply_eligible,
        }
    }

    pub fn fail(
        id: &str,
        title: &str,
        component: &str,
        evidence: impl Into<String>,
        recommendation: &str,
        apply_eligible: bool,
        severity: Severity,
    ) -> Self {
        Self {
            id: id.to_string(),
            status: FindingStatus::Fail,
            severity,
            title: title.to_string(),
            component: component.to_string(),
            evidence: evidence.into(),
            recommendation: recommendation.to_string(),
            apply_eligible,
            manual_only: !apply_eligible,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostInfo {
    pub hostname: String,
    pub os_name: String,
    pub kernel: String,
    pub chassis_type: String,
    pub requested_profile: String,
    pub resolved_profile: String,
    pub nvidia_pci_10de: bool,
    pub ac_online: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Summary {
    pub gate_status: String,
    pub pass_count: usize,
    pub warn_count: usize,
    pub fail_count: usize,
    pub critical_count: usize,
    pub high_count: usize,
    pub medium_count: usize,
    pub low_count: usize,
    pub info_count: usize,
}

impl Summary {
    pub fn from_findings(findings: &[Finding]) -> Self {
        let pass_count = findings
            .iter()
            .filter(|f| f.status == FindingStatus::Pass)
            .count();
        let warn_count = findings
            .iter()
            .filter(|f| f.status == FindingStatus::Warn)
            .count();
        let fail_count = findings
            .iter()
            .filter(|f| f.status == FindingStatus::Fail)
            .count();
        let critical_count = findings
            .iter()
            .filter(|f| f.severity == Severity::Critical)
            .count();
        let high_count = findings
            .iter()
            .filter(|f| f.severity == Severity::High)
            .count();
        let medium_count = findings
            .iter()
            .filter(|f| f.severity == Severity::Medium)
            .count();
        let low_count = findings
            .iter()
            .filter(|f| f.severity == Severity::Low)
            .count();
        let info_count = findings
            .iter()
            .filter(|f| f.severity == Severity::Info)
            .count();
        let gate_status = if fail_count > 0 || critical_count > 0 {
            "BLOQUEADO"
        } else if warn_count > 0 || high_count > 0 {
            "ATENCAO"
        } else {
            "LIMPO"
        };
        Self {
            gate_status: gate_status.to_string(),
            pass_count,
            warn_count,
            fail_count,
            critical_count,
            high_count,
            medium_count,
            low_count,
            info_count,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanStep {
    pub order: u32,
    pub id: String,
    pub apply_eligible: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManualOnlyItem {
    pub id: String,
    pub recommendation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyPlan {
    pub helper_path: String,
    pub helper_trusted: bool,
    pub pkexec_argv_apply: Vec<String>,
    pub pkexec_argv_revert: Vec<String>,
    pub requires_confirm: bool,
    pub reboot_required: bool,
    pub steps: Vec<PlanStep>,
    pub manual_only: Vec<ManualOnlyItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerfReport {
    pub schema_version: String,
    pub generated_at: String,
    pub scan_duration_ms: u64,
    pub command: String,
    pub read_only: bool,
    pub host: HostInfo,
    pub summary: Summary,
    pub findings: Vec<Finding>,
    pub plan: ApplyPlan,
}

impl PerfReport {
    pub fn should_fail_on(&self, spec: &str) -> bool {
        for token in spec.split(',').map(|s| s.trim().to_ascii_lowercase()) {
            if token.is_empty() {
                continue;
            }
            let matched = match token.as_str() {
                "fail" => self.summary.fail_count > 0,
                "warn" => self.summary.warn_count > 0,
                "critical" => self.summary.critical_count > 0,
                "high" => self.summary.high_count > 0,
                "medium" => self.summary.medium_count > 0,
                "low" => self.summary.low_count > 0,
                _ => false,
            };
            if matched {
                return true;
            }
        }
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerfProfile {
    Auto,
    Laptop,
    Workstation,
}

impl PerfProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Laptop => "laptop",
            Self::Workstation => "workstation",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "auto" => Some(Self::Auto),
            "laptop" => Some(Self::Laptop),
            "workstation" => Some(Self::Workstation),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerfAction {
    Apply,
    Revert,
}

impl PerfAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Apply => "apply",
            Self::Revert => "revert",
        }
    }
}
