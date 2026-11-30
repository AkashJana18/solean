//! Case minimization.
//!
//! The shrinker removes steps, unused accounts, and unused programs while a
//! caller-supplied predicate keeps reporting the same failure. It never changes
//! the semantics of a remaining step.

use std::collections::BTreeSet;

use crate::case::{Case, CaseError};

/// Reduce a case while `still_fails` remains true.
///
/// The input case must be valid. The predicate is responsible for preparing and
/// executing a candidate; returning false means the candidate no longer
/// reproduces the failure and is rejected.
pub fn shrink<F>(original: &Case, mut still_fails: F) -> Result<Case, CaseError>
where
    F: FnMut(&Case) -> bool,
{
    original.validate()?;
    let mut current = original.clone();
    if !still_fails(&current) {
        return Ok(current);
    }

    loop {
        let mut improved = false;

        if current.steps.len() > 1 {
            for index in (0..current.steps.len()).rev() {
                let mut candidate = current.clone();
                candidate.steps.remove(index);
                if candidate.validate().is_ok() && still_fails(&candidate) {
                    current = candidate;
                    improved = true;
                    break;
                }
            }
        }
        if improved {
            continue;
        }

        let referenced_accounts: BTreeSet<String> = current
            .steps
            .iter()
            .flat_map(|step| step.accounts.iter())
            .filter_map(|meta| meta.account.clone())
            .collect();
        let payer = current.payer.clone().unwrap_or_default();
        for index in (0..current.accounts.len()).rev() {
            let name = current.accounts[index].name.clone();
            if name == payer || referenced_accounts.contains(&name) {
                continue;
            }
            let mut candidate = current.clone();
            candidate.accounts.remove(index);
            if candidate.validate().is_ok() && still_fails(&candidate) {
                current = candidate;
                improved = true;
                break;
            }
        }
        if improved {
            continue;
        }

        let referenced_programs: BTreeSet<String> = current
            .steps
            .iter()
            .map(|step| step.program.clone())
            .collect();
        for index in (0..current.programs.len()).rev() {
            let name = current.programs[index].name.clone();
            if referenced_programs.contains(&name) {
                continue;
            }
            let mut candidate = current.clone();
            candidate.programs.remove(index);
            if candidate.validate().is_ok() && still_fails(&candidate) {
                current = candidate;
                improved = true;
                break;
            }
        }
        if improved {
            continue;
        }

        break;
    }

    Ok(current)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::case::Case;

    const SYSTEM: &str = "11111111111111111111111111111111";

    fn transfer_data(amount: u64) -> String {
        format!("hex:02000000{}", hex::encode(amount.to_le_bytes()))
    }

    fn case_with_steps(amounts: &[u64], extra_account: bool) -> Case {
        let mut steps = String::new();
        for amount in amounts {
            steps.push_str(&format!(
                r#"
[[steps]]
program = "system"
data = "{}"

[[steps.accounts]]
account = "payer"
is_signer = true
is_writable = true

[[steps.accounts]]
account = "recipient"
is_writable = true
"#,
                transfer_data(*amount)
            ));
        }
        let extra = if extra_account {
            r#"
[[accounts]]
name = "unused"
signer_seed = "unused"
lamports = 1
"#
        } else {
            ""
        };
        let raw = format!(
            r#"
schema_version = 1
name = "shrink/case"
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
{extra}
{steps}
"#
        );
        Case::from_toml_str(&raw).unwrap()
    }

    fn has_amount(case: &Case, amount: u64) -> bool {
        case.steps
            .iter()
            .any(|step| step.data.0.ends_with(&amount.to_le_bytes()))
    }

    #[test]
    fn removes_steps_that_are_not_needed() {
        let case = case_with_steps(&[1, 999, 2], false);
        let minimized = shrink(&case, |candidate| has_amount(candidate, 999)).unwrap();
        assert_eq!(minimized.steps.len(), 1);
        assert!(minimized.steps[0].data.0.ends_with(&999u64.to_le_bytes()));
    }

    #[test]
    fn removes_unused_accounts() {
        let case = case_with_steps(&[1, 2, 3], true);
        let minimized = shrink(&case, |_| true).unwrap();
        assert_eq!(minimized.steps.len(), 1);
        assert_eq!(minimized.accounts.len(), 2);
        assert!(!minimized.accounts.iter().any(|a| a.name == "unused"));
    }

    #[test]
    fn leaves_a_non_failing_case_alone() {
        let case = case_with_steps(&[1, 2], false);
        let minimized = shrink(&case, |_| false).unwrap();
        assert_eq!(minimized.steps.len(), 2);
    }
}
