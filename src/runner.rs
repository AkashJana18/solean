//! Execute a fixture on two backends and build a report.

use thiserror::Error;

use crate::backend::{Backend, BackendError, StepObservation};
use crate::case::Fixture;
use crate::compare::{compare, CompareConfig};
use crate::report::{BackendInfo, RunReport};

#[derive(Debug, Error)]
pub enum RunError {
    #[error(transparent)]
    Backend(#[from] BackendError),
}

pub struct RunOutput {
    pub report: RunReport,
    pub baseline_steps: Vec<StepObservation>,
    pub candidate_steps: Vec<StepObservation>,
}

pub fn run(
    fixture: &Fixture,
    baseline: &dyn Backend,
    candidate: &dyn Backend,
    config: CompareConfig,
) -> Result<RunReport, RunError> {
    Ok(run_detailed(fixture, baseline, candidate, config)?.report)
}

pub fn run_detailed(
    fixture: &Fixture,
    baseline: &dyn Backend,
    candidate: &dyn Backend,
    config: CompareConfig,
) -> Result<RunOutput, RunError> {
    let mut baseline_session = baseline.open(fixture)?;
    let mut candidate_session = candidate.open(fixture)?;

    let mut baseline_steps = Vec::with_capacity(fixture.steps.len());
    let mut candidate_steps = Vec::with_capacity(fixture.steps.len());

    for (index, step) in fixture.steps.iter().enumerate() {
        baseline_steps.push(baseline_session.execute(step, index)?);
        candidate_steps.push(candidate_session.execute(step, index)?);
    }

    let comparison = compare(fixture, &baseline_steps, &candidate_steps, config);
    let report = RunReport::from_comparison(
        fixture,
        BackendInfo::from_backend(baseline),
        BackendInfo::from_backend(candidate),
        config,
        fixture.steps.len(),
        comparison,
    );
    Ok(RunOutput {
        report,
        baseline_steps,
        candidate_steps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::litesvm::LiteSvmBackend;
    use crate::backends::perturb::{PerturbBackend, PerturbMode};
    use crate::case::Case;

    const SYSTEM: &str = "11111111111111111111111111111111";

    fn fixture() -> Fixture {
        let raw = format!(
            r#"
schema_version = 1
name = "runner/transfer"
payer = "payer"

[[programs]]
name = "system"
id = "{SYSTEM}"
builtin = true

[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000

[[accounts]]
name = "recipient"
signer_seed = "recipient"
lamports = 1_000_000

[[steps]]
program = "system"
data = "hex:0200000000e1f50500000000"

[[steps.accounts]]
account = "payer"
is_signer = true
is_writable = true

[[steps.accounts]]
account = "recipient"
is_writable = true
"#
        );
        Case::from_toml_str(&raw).unwrap().prepare(".").unwrap()
    }

    #[test]
    fn identical_backends_pass() {
        let fixture = fixture();
        let report = run(
            &fixture,
            &LiteSvmBackend::new(),
            &LiteSvmBackend::new(),
            CompareConfig::default(),
        )
        .unwrap();
        assert!(report.verdict.passed);
        assert_eq!(report.steps.executed, 1);
        assert_eq!(report.steps.compared, 1);
    }

    #[test]
    fn perturbed_lamports_fail() {
        let fixture = fixture();
        let report = run(
            &fixture,
            &LiteSvmBackend::new(),
            &PerturbBackend::new(PerturbMode::Lamports),
            CompareConfig::default(),
        )
        .unwrap();
        assert!(!report.verdict.passed);
        assert!(report
            .divergences
            .iter()
            .any(|d| d.kind == crate::compare::DivergenceKind::Lamports));
    }

    #[test]
    fn perturbed_outcome_fails() {
        let fixture = fixture();
        let report = run(
            &fixture,
            &LiteSvmBackend::new(),
            &PerturbBackend::new(PerturbMode::Outcome),
            CompareConfig::default(),
        )
        .unwrap();
        assert!(!report.verdict.passed);
        assert!(report
            .divergences
            .iter()
            .any(|d| d.kind == crate::compare::DivergenceKind::Outcome));
    }
}
