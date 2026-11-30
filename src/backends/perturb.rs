//! Test-only backend that injects a known difference.
//!
//! Used to prove the comparator detects each divergence class without needing a
//! second real VM. It wraps the LiteSVM session and mutates the observation.

use crate::backend::{Backend, BackendError, Outcome, Session, StepObservation};
use crate::backends::litesvm::{LiteSvmBackend, LiteSvmSession};
use crate::case::{Fixture, ResolvedStep};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerturbMode {
    Lamports,
    Data,
    ComputeUnits,
    Outcome,
    DropAccount,
}

impl PerturbMode {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "lamports" => Some(Self::Lamports),
            "data" => Some(Self::Data),
            "cu" => Some(Self::ComputeUnits),
            "outcome" => Some(Self::Outcome),
            "drop-account" => Some(Self::DropAccount),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lamports => "lamports",
            Self::Data => "data",
            Self::ComputeUnits => "cu",
            Self::Outcome => "outcome",
            Self::DropAccount => "drop-account",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PerturbBackend {
    mode: PerturbMode,
}

impl PerturbBackend {
    pub fn new(mode: PerturbMode) -> Self {
        Self { mode }
    }
}

impl Backend for PerturbBackend {
    fn name(&self) -> &str {
        "perturb"
    }

    fn version(&self) -> String {
        format!(
            "solean {} ({} perturbation)",
            crate::version(),
            self.mode.as_str()
        )
    }

    fn open(&self, fixture: &Fixture) -> Result<Box<dyn Session>, BackendError> {
        let inner = LiteSvmBackend::new().open_session(fixture)?;
        Ok(Box::new(PerturbSession {
            inner,
            mode: self.mode,
        }))
    }
}

struct PerturbSession {
    inner: LiteSvmSession,
    mode: PerturbMode,
}

impl Session for PerturbSession {
    fn execute(
        &mut self,
        step: &ResolvedStep,
        index: usize,
    ) -> Result<StepObservation, BackendError> {
        let mut observation = self.inner.execute(step, index)?;
        match self.mode {
            PerturbMode::Lamports => {
                if let Some(account) = observation.accounts.first_mut() {
                    account.lamports = account.lamports.wrapping_add(1);
                }
            }
            PerturbMode::Data => {
                if let Some(account) = observation.accounts.first_mut() {
                    if account.data.is_empty() {
                        account.data.push(0);
                    } else {
                        account.data[0] ^= 0xff;
                    }
                }
            }
            PerturbMode::ComputeUnits => {
                observation.compute_units = Some(observation.compute_units.unwrap_or(0) + 1);
            }
            PerturbMode::Outcome => {
                observation.outcome = Outcome::Custom { code: 1 };
            }
            PerturbMode::DropAccount => {
                observation.accounts.pop();
            }
        }
        Ok(observation)
    }
}
