//! Divergence classification.
//!
//! The comparator is deliberately narrow: it compares normalized observations and
//! never re-executes semantics. See `SPEC.md` section 9.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::backend::{AccountObservation, Outcome, StepObservation};
use crate::case::Fixture;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CompareConfig {
    pub cu_tolerance: u64,
    pub ignore_logs: bool,
    pub ignore_cu: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DivergenceKind {
    StepCount,
    Outcome,
    Logs,
    ComputeUnits,
    ReturnData,
    AccountMissing,
    AccountUnexpected,
    Lamports,
    Owner,
    Executable,
    AccountData,
    Expectation,
}

impl DivergenceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::StepCount => "step_count",
            Self::Outcome => "outcome",
            Self::Logs => "logs",
            Self::ComputeUnits => "compute_units",
            Self::ReturnData => "return_data",
            Self::AccountMissing => "account_missing",
            Self::AccountUnexpected => "account_unexpected",
            Self::Lamports => "lamports",
            Self::Owner => "owner",
            Self::Executable => "executable",
            Self::AccountData => "account_data",
            Self::Expectation => "expectation",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Divergence {
    pub kind: DivergenceKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    pub expected: String,
    pub actual: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl Divergence {
    fn new(kind: DivergenceKind, expected: impl Into<String>, actual: impl Into<String>) -> Self {
        Self {
            kind,
            step: None,
            account: None,
            expected: expected.into(),
            actual: actual.into(),
            detail: None,
        }
    }

    fn at_step(mut self, step: usize) -> Self {
        self.step = Some(step);
        self
    }

    fn for_account(mut self, account: impl Into<String>) -> Self {
        self.account = Some(account.into());
        self
    }

    fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToleratedDelta {
    pub step: usize,
    pub baseline: u64,
    pub candidate: u64,
    pub delta: u64,
    pub tolerance: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comparison {
    pub divergences: Vec<Divergence>,
    pub tolerated: Vec<ToleratedDelta>,
    pub steps_compared: usize,
    pub accounts_compared: usize,
}

impl Comparison {
    pub fn passed(&self) -> bool {
        self.divergences.is_empty()
    }
}

pub fn compare(
    fixture: &Fixture,
    baseline: &[StepObservation],
    candidate: &[StepObservation],
    config: CompareConfig,
) -> Comparison {
    let mut result = Comparison::default();
    let watched: BTreeSet<String> = fixture
        .watch
        .iter()
        .map(|watched| watched.pubkey.to_string())
        .collect();
    let labels: BTreeMap<String, String> = fixture
        .watch
        .iter()
        .map(|watched| (watched.pubkey.to_string(), watched.name.clone()))
        .collect();
    let payer = fixture.payer.to_string();

    result.accounts_compared = fixture.watch.len();

    if baseline.len() != candidate.len() {
        result.divergences.push(Divergence::new(
            DivergenceKind::StepCount,
            baseline.len().to_string(),
            candidate.len().to_string(),
        ));
    }

    if let Some(max) = fixture.expectations.max_compute_units {
        for (label, observations) in [("baseline", baseline), ("candidate", candidate)] {
            for (index, step) in observations.iter().enumerate() {
                if let Some(units) = step.compute_units {
                    if units > max {
                        result.divergences.push(
                            Divergence::new(
                                DivergenceKind::Expectation,
                                format!("<= {max} compute units"),
                                format!("{label} used {units}"),
                            )
                            .at_step(index),
                        );
                    }
                }
            }
        }
    }

    let steps = baseline.len().min(candidate.len());
    result.steps_compared = steps;

    let mut baseline_fees = 0u64;
    let mut candidate_fees = 0u64;

    for index in 0..steps {
        let left = &baseline[index];
        let right = &candidate[index];
        baseline_fees = baseline_fees.saturating_add(left.fee.unwrap_or(0));
        candidate_fees = candidate_fees.saturating_add(right.fee.unwrap_or(0));

        if left.outcome != right.outcome {
            result.divergences.push(
                Divergence::new(
                    DivergenceKind::Outcome,
                    outcome_label(&left.outcome),
                    outcome_label(&right.outcome),
                )
                .at_step(index),
            );
        }

        if left.return_data != right.return_data {
            result.divergences.push(
                Divergence::new(
                    DivergenceKind::ReturnData,
                    format!("hex:{}", hex::encode(&left.return_data)),
                    format!("hex:{}", hex::encode(&right.return_data)),
                )
                .at_step(index)
                .with_detail(bytes_detail(&left.return_data, &right.return_data)),
            );
        }

        if !config.ignore_logs {
            let left_logs = normalize_logs(&left.logs);
            let right_logs = normalize_logs(&right.logs);
            if left_logs != right_logs {
                result.divergences.push(
                    Divergence::new(
                        DivergenceKind::Logs,
                        truncate(&left_logs.join(" | "), 2_000),
                        truncate(&right_logs.join(" | "), 2_000),
                    )
                    .at_step(index)
                    .with_detail(first_log_difference(&left_logs, &right_logs)),
                );
            }
        }

        if !config.ignore_cu {
            match (left.compute_units, right.compute_units) {
                (Some(a), Some(b)) => {
                    let delta = a.abs_diff(b);
                    if delta > config.cu_tolerance {
                        result.divergences.push(
                            Divergence::new(
                                DivergenceKind::ComputeUnits,
                                a.to_string(),
                                b.to_string(),
                            )
                            .at_step(index)
                            .with_detail(format!(
                                "delta {delta} exceeds tolerance {}",
                                config.cu_tolerance
                            )),
                        );
                    } else if delta > 0 {
                        result.tolerated.push(ToleratedDelta {
                            step: index,
                            baseline: a,
                            candidate: b,
                            delta,
                            tolerance: config.cu_tolerance,
                        });
                    }
                }
                (Some(a), None) => {
                    result.divergences.push(
                        Divergence::new(DivergenceKind::ComputeUnits, a.to_string(), "missing")
                            .at_step(index),
                    );
                }
                (None, Some(b)) => {
                    result.divergences.push(
                        Divergence::new(DivergenceKind::ComputeUnits, "missing", b.to_string())
                            .at_step(index),
                    );
                }
                (None, None) => {}
            }
        }

        let left_accounts: BTreeMap<&str, &AccountObservation> = left
            .accounts
            .iter()
            .filter(|account| watched.contains(&account.pubkey))
            .map(|account| (account.pubkey.as_str(), account))
            .collect();
        let right_accounts: BTreeMap<&str, &AccountObservation> = right
            .accounts
            .iter()
            .filter(|account| watched.contains(&account.pubkey))
            .map(|account| (account.pubkey.as_str(), account))
            .collect();

        for pubkey in watched.iter() {
            let label = labels
                .get(pubkey)
                .cloned()
                .unwrap_or_else(|| pubkey.clone());
            match (
                left_accounts.get(pubkey.as_str()),
                right_accounts.get(pubkey.as_str()),
            ) {
                (Some(a), Some(b)) => {
                    let is_payer = pubkey == &payer;
                    let left_lamports = if is_payer {
                        a.lamports.saturating_add(baseline_fees)
                    } else {
                        a.lamports
                    };
                    let right_lamports = if is_payer {
                        b.lamports.saturating_add(candidate_fees)
                    } else {
                        b.lamports
                    };
                    if left_lamports != right_lamports {
                        result.divergences.push(
                            Divergence::new(
                                DivergenceKind::Lamports,
                                a.lamports.to_string(),
                                b.lamports.to_string(),
                            )
                            .at_step(index)
                            .for_account(label.clone())
                            .with_detail(format!(
                                "fee-adjusted {} vs {}; cumulative baseline fee {baseline_fees}, candidate fee {candidate_fees}",
                                left_lamports, right_lamports
                            )),
                        );
                    }
                    if a.owner != b.owner {
                        result.divergences.push(
                            Divergence::new(
                                DivergenceKind::Owner,
                                a.owner.clone(),
                                b.owner.clone(),
                            )
                            .at_step(index)
                            .for_account(label.clone()),
                        );
                    }
                    if a.executable != b.executable {
                        result.divergences.push(
                            Divergence::new(
                                DivergenceKind::Executable,
                                a.executable.to_string(),
                                b.executable.to_string(),
                            )
                            .at_step(index)
                            .for_account(label.clone()),
                        );
                    }
                    if a.data != b.data {
                        result.divergences.push(
                            Divergence::new(
                                DivergenceKind::AccountData,
                                format!("hex:{}", hex::encode(&a.data)),
                                format!("hex:{}", hex::encode(&b.data)),
                            )
                            .at_step(index)
                            .for_account(label.clone())
                            .with_detail(bytes_detail(&a.data, &b.data)),
                        );
                    }
                }
                (Some(_), None) => {
                    result.divergences.push(
                        Divergence::new(DivergenceKind::AccountMissing, "present", "missing")
                            .at_step(index)
                            .for_account(label),
                    );
                }
                (None, Some(_)) => {
                    result.divergences.push(
                        Divergence::new(DivergenceKind::AccountUnexpected, "missing", "present")
                            .at_step(index)
                            .for_account(label),
                    );
                }
                (None, None) => {}
            }
        }
    }

    result
}

fn normalize_logs(logs: &[String]) -> Vec<String> {
    logs.iter().filter_map(|log| normalize_log(log)).collect()
}

/// Remove runtime framing and keep program output.
///
/// Agave emits `Program <id> invoke [1]`, `Program <id> consumed ...`,
/// `Program <id> success`, and `Program <id> failed: ...` around the program's
/// own output. An instruction-level VM does not. The framing is not part of the
/// program, so it is dropped. A `Program log:` prefix is stripped so a raw
/// message and an Agave-framed message compare equal.
fn normalize_log(log: &str) -> Option<String> {
    let line = log.trim_end();
    if let Some(rest) = line.strip_prefix("Program log: ") {
        return Some(rest.to_string());
    }
    if let Some(rest) = line.strip_prefix("Program ") {
        if let Some((_, message)) = rest.split_once(" log: ") {
            return Some(message.to_string());
        }
        if rest.contains(" invoke [")
            || rest.contains(" consumed ")
            || rest.ends_with(" success")
            || rest.contains(" failed:")
            || rest.starts_with("return:")
        {
            return None;
        }
    }
    Some(line.to_string())
}

fn outcome_label(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Success => "success".to_string(),
        Outcome::Custom { code } => format!("custom({code})"),
        Outcome::Vm { name } => format!("vm({name})"),
        Outcome::Backend { message } => format!("backend({})", truncate(message, 200)),
    }
}

fn bytes_detail(expected: &[u8], actual: &[u8]) -> String {
    let offset = expected
        .iter()
        .zip(actual)
        .position(|(a, b)| a != b)
        .unwrap_or(expected.len().min(actual.len()));
    format!(
        "first difference at byte {offset}; lengths {} and {}; baseline {}; candidate {}",
        expected.len(),
        actual.len(),
        hex_window(expected, offset),
        hex_window(actual, offset)
    )
}

fn hex_window(bytes: &[u8], offset: usize) -> String {
    let start = offset.saturating_sub(8);
    let end = (offset + 8).min(bytes.len());
    format!("[{}..{}]={}", start, end, hex::encode(&bytes[start..end]))
}

fn first_log_difference(left: &[String], right: &[String]) -> String {
    for index in 0..left.len().max(right.len()) {
        let a = left.get(index).map(String::as_str).unwrap_or("<missing>");
        let b = right.get(index).map(String::as_str).unwrap_or("<missing>");
        if a != b {
            return format!(
                "first difference at log line {index}; baseline {:?}; candidate {:?}",
                truncate(a, 300),
                truncate(b, 300)
            );
        }
    }
    "logs differ".to_string()
}

fn truncate(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    let mut out: String = value.chars().take(max).collect();
    out.push_str("...");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::{AccountObservation, Outcome, StepObservation};
    use crate::case::Case;

    const SYSTEM: &str = "11111111111111111111111111111111";

    fn fixture() -> Fixture {
        let raw = format!(
            r#"
schema_version = 1
name = "compare/case"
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

    fn account(pubkey: &str, lamports: u64, data: Vec<u8>) -> AccountObservation {
        AccountObservation {
            pubkey: pubkey.to_string(),
            lamports,
            owner: SYSTEM.to_string(),
            executable: false,
            data,
        }
    }

    fn observation(accounts: Vec<AccountObservation>) -> StepObservation {
        StepObservation {
            outcome: Outcome::Success,
            logs: vec!["Program log: ok".to_string()],
            compute_units: Some(100),
            fee: None,
            return_data: vec![],
            accounts,
        }
    }

    fn base_accounts(fixture: &Fixture) -> Vec<AccountObservation> {
        fixture
            .watch
            .iter()
            .enumerate()
            .map(|(i, watched)| account(&watched.pubkey.to_string(), 1_000 + i as u64, vec![1, 2]))
            .collect()
    }

    #[test]
    fn identical_observations_pass() {
        let fixture = fixture();
        let left = vec![observation(base_accounts(&fixture))];
        let right = left.clone();
        let result = compare(&fixture, &left, &right, CompareConfig::default());
        assert!(result.passed());
        assert_eq!(result.accounts_compared, 2);
    }

    #[test]
    fn detects_lamport_difference() {
        let fixture = fixture();
        let left = vec![observation(base_accounts(&fixture))];
        let mut right_accounts = base_accounts(&fixture);
        right_accounts[0].lamports += 1;
        let right = vec![observation(right_accounts)];
        let result = compare(&fixture, &left, &right, CompareConfig::default());
        assert_eq!(result.divergences.len(), 1);
        assert_eq!(result.divergences[0].kind, DivergenceKind::Lamports);
        assert!(result.divergences[0].account.is_some());
    }

    #[test]
    fn data_detail_reports_first_difference() {
        let fixture = fixture();
        let left = vec![observation(base_accounts(&fixture))];
        let mut right_accounts = base_accounts(&fixture);
        right_accounts[0].data[1] = 9;
        let right = vec![observation(right_accounts)];
        let result = compare(&fixture, &left, &right, CompareConfig::default());
        let divergence = &result.divergences[0];
        assert_eq!(divergence.kind, DivergenceKind::AccountData);
        assert!(divergence.detail.as_ref().unwrap().contains("byte 1"));
    }

    #[test]
    fn cu_tolerance_accepts_small_delta() {
        let fixture = fixture();
        let left = vec![observation(base_accounts(&fixture))];
        let mut right = left.clone();
        right[0].compute_units = Some(105);
        let config = CompareConfig {
            cu_tolerance: 5,
            ..Default::default()
        };
        let result = compare(&fixture, &left, &right, config);
        assert!(result.passed());
        assert_eq!(result.tolerated.len(), 1);
        assert_eq!(result.tolerated[0].delta, 5);
    }

    #[test]
    fn cu_delta_above_tolerance_fails() {
        let fixture = fixture();
        let left = vec![observation(base_accounts(&fixture))];
        let mut right = left.clone();
        right[0].compute_units = Some(106);
        let config = CompareConfig {
            cu_tolerance: 5,
            ..Default::default()
        };
        let result = compare(&fixture, &left, &right, config);
        assert_eq!(result.divergences[0].kind, DivergenceKind::ComputeUnits);
    }

    #[test]
    fn outcome_class_mismatch_fails() {
        let fixture = fixture();
        let left = vec![observation(base_accounts(&fixture))];
        let mut right = left.clone();
        right[0].outcome = Outcome::Custom { code: 1 };
        let result = compare(&fixture, &left, &right, CompareConfig::default());
        assert_eq!(result.divergences[0].kind, DivergenceKind::Outcome);
    }

    #[test]
    fn same_custom_code_passes() {
        let fixture = fixture();
        let mut left = vec![observation(base_accounts(&fixture))];
        left[0].outcome = Outcome::Custom { code: 6001 };
        let right = left.clone();
        let result = compare(&fixture, &left, &right, CompareConfig::default());
        assert!(result.passed());
    }

    #[test]
    fn missing_and_unexpected_accounts_are_distinct() {
        let fixture = fixture();
        let left = vec![observation(base_accounts(&fixture))];
        let mut right_accounts = base_accounts(&fixture);
        right_accounts.pop();
        let right = vec![observation(right_accounts)];
        let result = compare(&fixture, &left, &right, CompareConfig::default());
        assert_eq!(result.divergences[0].kind, DivergenceKind::AccountMissing);

        let result = compare(&fixture, &right, &left, CompareConfig::default());
        assert_eq!(
            result.divergences[0].kind,
            DivergenceKind::AccountUnexpected
        );
    }

    #[test]
    fn logs_can_be_ignored() {
        let fixture = fixture();
        let left = vec![observation(base_accounts(&fixture))];
        let mut right = left.clone();
        right[0].logs = vec!["Program log: different".to_string()];
        let strict = compare(&fixture, &left, &right, CompareConfig::default());
        assert_eq!(strict.divergences[0].kind, DivergenceKind::Logs);
        let relaxed = compare(
            &fixture,
            &left,
            &right,
            CompareConfig {
                ignore_logs: true,
                ..Default::default()
            },
        );
        assert!(relaxed.passed());
    }

    #[test]
    fn runtime_framing_is_not_program_output() {
        let fixture = fixture();
        let mut left = vec![observation(base_accounts(&fixture))];
        left[0].logs = vec![
            "Program 4D8KeegzuFvypMYfQjwbcParZgEzWtebV6BRon6hBdYz invoke [1]".to_string(),
            "Program 4D8KeegzuFvypMYfQjwbcParZgEzWtebV6BRon6hBdYz consumed 50 of 200000 compute units".to_string(),
            "Program log: counter ok".to_string(),
            "Program 4D8KeegzuFvypMYfQjwbcParZgEzWtebV6BRon6hBdYz success".to_string(),
        ];
        let mut right = vec![observation(base_accounts(&fixture))];
        right[0].logs = vec!["counter ok".to_string()];
        let result = compare(&fixture, &left, &right, CompareConfig::default());
        assert!(result.passed());
    }

    #[test]
    fn cumulative_payer_fees_are_added_back_before_comparing_lamports() {
        let fixture = fixture();
        let payer = fixture.payer.to_string();

        let mut left = vec![observation(base_accounts(&fixture)); 2];
        left[0].fee = Some(5_000);
        left[1].fee = Some(5_000);
        for account in &mut left[0].accounts {
            if account.pubkey == payer {
                account.lamports = 1_000_000 - 5_000;
            }
        }
        for account in &mut left[1].accounts {
            if account.pubkey == payer {
                account.lamports = 1_000_000 - 10_000;
            }
        }

        let mut right = vec![observation(base_accounts(&fixture)); 2];
        for step in &mut right {
            for account in &mut step.accounts {
                if account.pubkey == payer {
                    account.lamports = 1_000_000;
                }
            }
        }

        let result = compare(&fixture, &left, &right, CompareConfig::default());
        assert!(result.passed());
    }

    #[test]
    fn compute_unit_budget_is_enforced_per_backend() {
        let mut fixture = fixture();
        fixture.expectations.max_compute_units = Some(50);
        let left = vec![observation(base_accounts(&fixture))];
        let right = left.clone();
        let result = compare(&fixture, &left, &right, CompareConfig::default());
        assert_eq!(result.divergences.len(), 2);
        assert!(result
            .divergences
            .iter()
            .all(|d| d.kind == DivergenceKind::Expectation));
    }

    #[test]
    fn step_count_mismatch_is_reported() {
        let fixture = fixture();
        let left = vec![observation(base_accounts(&fixture))];
        let right = vec![];
        let result = compare(&fixture, &left, &right, CompareConfig::default());
        assert_eq!(result.divergences[0].kind, DivergenceKind::StepCount);
        assert_eq!(result.steps_compared, 0);
    }
}
