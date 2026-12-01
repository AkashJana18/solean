//! Deterministic run reports.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::backend::Backend;
use crate::case::Fixture;
use crate::compare::{CompareConfig, Comparison, Divergence, ToleratedDelta};
use crate::{version, SCHEMA_VERSION};

pub const TRUST_BOUNDARY: &str = "A passing run establishes agreement on the tested inputs, the watched accounts, the outcome class, return data, program logs after runtime framing is removed unless ignored, compute units within tolerance, and payer lamports after cumulative fees are added back. In a build-diff run, agreement is between two builds on the same VM, not between two independent implementations. It does not establish that Agave is correct, that Lean source matches the compiled binary, that compiler proofs are sound, or that the corpus covers the reachable state space.";

#[derive(Debug, Clone, Serialize)]
pub struct ToolInfo {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BackendInfo {
    pub name: String,
    pub version: String,
}

impl BackendInfo {
    pub fn from_backend(backend: &dyn Backend) -> Self {
        Self {
            name: backend.name().to_string(),
            version: backend.version(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ProgramSummary {
    pub name: String,
    pub id: String,
    pub builtin: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CaseSummary {
    pub name: String,
    pub hash: String,
    pub programs: Vec<ProgramSummary>,
    pub accounts: usize,
    pub steps: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct BuildSummary {
    pub name: String,
    pub programs: Vec<ProgramSummary>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BuildReport {
    pub baseline: BuildSummary,
    pub candidate: BuildSummary,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReportConfig {
    pub cu_tolerance: u64,
    pub ignore_logs: bool,
    pub ignore_cu: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct StepCounts {
    pub executed: usize,
    pub compared: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Verdict {
    pub passed: bool,
    pub divergence_count: usize,
    pub tolerated_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunReport {
    pub schema_version: u32,
    pub tool: ToolInfo,
    pub case: CaseSummary,
    pub baseline: BackendInfo,
    pub candidate: BackendInfo,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub builds: Option<BuildReport>,
    pub config: ReportConfig,
    pub steps: StepCounts,
    pub divergences: Vec<Divergence>,
    pub tolerated: Vec<ToleratedDelta>,
    pub verdict: Verdict,
    pub trust: String,
}

impl RunReport {
    pub fn from_comparison(
        fixture: &Fixture,
        baseline: BackendInfo,
        candidate: BackendInfo,
        config: CompareConfig,
        executed: usize,
        comparison: Comparison,
    ) -> Self {
        let divergence_count = comparison.divergences.len();
        let tolerated_count = comparison.tolerated.len();
        Self {
            schema_version: SCHEMA_VERSION,
            tool: ToolInfo {
                name: "solean".to_string(),
                version: version().to_string(),
            },
            case: CaseSummary {
                name: fixture.case_name.clone(),
                hash: fixture.case_hash.clone(),
                programs: program_summaries(fixture),
                accounts: fixture.accounts.len(),
                steps: fixture.steps.len(),
            },
            baseline,
            candidate,
            builds: None,
            config: ReportConfig {
                cu_tolerance: config.cu_tolerance,
                ignore_logs: config.ignore_logs,
                ignore_cu: config.ignore_cu,
            },
            steps: StepCounts {
                executed,
                compared: comparison.steps_compared,
            },
            divergences: comparison.divergences,
            tolerated: comparison.tolerated,
            verdict: Verdict {
                passed: divergence_count == 0,
                divergence_count,
                tolerated_count,
            },
            trust: TRUST_BOUNDARY.to_string(),
        }
    }

    /// Attach the selected builds for a build-diff report.
    pub fn with_builds(
        mut self,
        baseline_name: &str,
        baseline: &Fixture,
        candidate_name: &str,
        candidate: &Fixture,
    ) -> Self {
        self.builds = Some(BuildReport {
            baseline: BuildSummary {
                name: baseline_name.to_string(),
                programs: program_summaries(baseline),
            },
            candidate: BuildSummary {
                name: candidate_name.to_string(),
                programs: program_summaries(candidate),
            },
        });
        self
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn write_json(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let json = self
            .to_json()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, json)
    }

    pub fn render_human(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "solean {}", self.tool.version);
        let _ = writeln!(out, "case: {} (hash {})", self.case.name, self.case.hash);
        let _ = writeln!(
            out,
            "baseline: {} {}",
            self.baseline.name, self.baseline.version
        );
        let _ = writeln!(
            out,
            "candidate: {} {}",
            self.candidate.name, self.candidate.version
        );
        if let Some(builds) = &self.builds {
            let _ = writeln!(out, "baseline build: {}", builds.baseline.name);
            render_build_programs(&mut out, &builds.baseline.programs);
            let _ = writeln!(out, "candidate build: {}", builds.candidate.name);
            render_build_programs(&mut out, &builds.candidate.programs);
        }
        let _ = writeln!(
            out,
            "steps: {} executed, {} compared; accounts watched: {}",
            self.steps.executed, self.steps.compared, self.case.accounts
        );
        if self.verdict.passed {
            let _ = writeln!(
                out,
                "verdict: PASS ({} divergences, {} tolerated delta(s))",
                self.verdict.divergence_count, self.verdict.tolerated_count
            );
        } else {
            let _ = writeln!(
                out,
                "verdict: FAIL ({} divergences, {} tolerated delta(s))",
                self.verdict.divergence_count, self.verdict.tolerated_count
            );
            for divergence in &self.divergences {
                self.render_divergence(&mut out, divergence);
            }
        }
        out
    }

    fn render_divergence(&self, out: &mut String, divergence: &Divergence) {
        let _ = write!(out, "\n[{}]", divergence.kind.as_str());
        if let Some(step) = divergence.step {
            let _ = write!(out, " step {step}");
        }
        if let Some(account) = &divergence.account {
            let _ = write!(out, " account {account}");
        }
        let _ = writeln!(out);
        let _ = writeln!(out, "  expected: {}", divergence.expected);
        let _ = writeln!(out, "  actual:   {}", divergence.actual);
        if let Some(detail) = &divergence.detail {
            let _ = writeln!(out, "  detail:   {detail}");
        }
    }
}

fn program_summaries(fixture: &Fixture) -> Vec<ProgramSummary> {
    fixture
        .programs
        .iter()
        .map(|program| ProgramSummary {
            name: program.name.clone(),
            id: program.id.to_string(),
            builtin: program.builtin,
            sha256: program.sha256.clone(),
        })
        .collect()
}

fn render_build_programs(out: &mut String, programs: &[ProgramSummary]) {
    for program in programs {
        if program.builtin {
            continue;
        }
        let _ = writeln!(
            out,
            "  {} {} sha256 {}",
            program.name,
            program.id,
            program.sha256.as_deref().unwrap_or("-")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Outcome;
    use crate::case::Case;
    use crate::compare::{Divergence, DivergenceKind};

    const SYSTEM: &str = "11111111111111111111111111111111";

    fn fixture() -> Fixture {
        let raw = format!(
            r#"
schema_version = 1
name = "report/case"
payer = "payer"

[[programs]]
name = "system"
id = "{SYSTEM}"
builtin = true

[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000

[[steps]]
program = "system"

[[steps.accounts]]
account = "payer"
is_signer = true
is_writable = true
"#
        );
        Case::from_toml_str(&raw).unwrap().prepare(".").unwrap()
    }

    #[test]
    fn human_report_contains_verdict_and_trust_is_present_in_json() {
        let fixture = fixture();
        let comparison = Comparison::default();
        let report = RunReport::from_comparison(
            &fixture,
            BackendInfo {
                name: "a".to_string(),
                version: "1".to_string(),
            },
            BackendInfo {
                name: "b".to_string(),
                version: "1".to_string(),
            },
            CompareConfig::default(),
            1,
            comparison,
        );
        let human = report.render_human();
        assert!(human.contains("verdict: PASS"));
        let json = report.to_json().unwrap();
        assert!(json.contains("trust"));
        assert!(json.contains("report/case"));
    }

    #[test]
    fn human_report_lists_divergences() {
        let fixture = fixture();
        let comparison = Comparison {
            divergences: vec![Divergence {
                kind: DivergenceKind::Outcome,
                step: Some(0),
                account: None,
                expected: "success".to_string(),
                actual: "custom(1)".to_string(),
                detail: None,
            }],
            ..Default::default()
        };
        let report = RunReport::from_comparison(
            &fixture,
            BackendInfo {
                name: "a".to_string(),
                version: "1".to_string(),
            },
            BackendInfo {
                name: "b".to_string(),
                version: "1".to_string(),
            },
            CompareConfig::default(),
            1,
            comparison,
        );
        let human = report.render_human();
        assert!(human.contains("verdict: FAIL"));
        assert!(human.contains("[outcome] step 0"));
        assert!(human.contains("expected: success"));
    }

    #[test]
    fn outcome_is_only_used_for_labels_here() {
        let value = Outcome::Success;
        assert!(value.is_success());
    }
}
