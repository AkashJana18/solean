//! Backend and session traits plus the normalized observation model.
//!
//! Backends execute a prepared fixture and return observations. They never decide
//! whether a run passes; that belongs to the comparator.

use serde::{Deserialize, Serialize};
use solana_address::Address;
use thiserror::Error;

use crate::case::{Fixture, ResolvedStep};

/// A normalized execution result. Backend-specific error strings are not allowed
/// in `Custom` or `Vm`; adapters must map them deliberately.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Outcome {
    Success,
    Custom { code: u32 },
    Vm { name: String },
    Backend { message: String },
}

impl Outcome {
    pub fn is_success(&self) -> bool {
        matches!(self, Self::Success)
    }

    pub fn label(&self) -> String {
        match self {
            Self::Success => "success".to_string(),
            Self::Custom { code } => format!("custom({code})"),
            Self::Vm { name } => format!("vm({name})"),
            Self::Backend { message } => format!("backend({message})"),
        }
    }
}

/// One account after a step, normalized to strings and bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountObservation {
    pub pubkey: String,
    pub lamports: u64,
    pub owner: String,
    pub executable: bool,
    #[serde(with = "hex_bytes")]
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepObservation {
    pub outcome: Outcome,
    #[serde(default)]
    pub logs: Vec<String>,
    #[serde(default)]
    pub compute_units: Option<u64>,
    /// Transaction fee charged by a transaction-level backend, if any.
    ///
    /// Instruction-level backends omit this. The comparator adds the fee back to
    /// the payer's post-state before comparing lamports, so a fee is not reported
    /// as a program divergence.
    #[serde(default)]
    pub fee: Option<u64>,
    #[serde(default, with = "hex_bytes")]
    pub return_data: Vec<u8>,
    #[serde(default)]
    pub accounts: Vec<AccountObservation>,
}

impl StepObservation {
    pub fn new(outcome: Outcome) -> Self {
        Self {
            outcome,
            logs: Vec::new(),
            compute_units: None,
            fee: None,
            return_data: Vec::new(),
            accounts: Vec::new(),
        }
    }

    pub fn with_accounts(mut self, accounts: Vec<AccountObservation>) -> Self {
        self.accounts = accounts;
        self
    }
}

#[derive(Debug, Error)]
pub enum BackendError {
    #[error("backend {backend} failed to open: {message}")]
    Open { backend: String, message: String },
    #[error("backend {backend} failed at step {step}: {message}")]
    Execute {
        backend: String,
        step: usize,
        message: String,
    },
    #[error("backend {backend} protocol error: {message}")]
    Protocol { backend: String, message: String },
}

pub trait Backend: Send + Sync {
    /// Short stable identifier used in reports and the CLI.
    fn name(&self) -> &str;

    /// Human-readable version string, including the underlying Agave version when
    /// the backend is a VM.
    fn version(&self) -> String;

    fn open(&self, fixture: &Fixture) -> Result<Box<dyn Session>, BackendError>;
}

pub trait Session {
    fn execute(
        &mut self,
        step: &ResolvedStep,
        index: usize,
    ) -> Result<StepObservation, BackendError>;
}

/// Build a deterministic snapshot over the fixture watch set.
///
/// Backends pass a lookup closure; accounts absent from the VM are omitted so the
/// comparator can classify them as missing.
pub fn snapshot<F>(fixture: &Fixture, mut get: F) -> Vec<AccountObservation>
where
    F: FnMut(&Address) -> Option<AccountObservation>,
{
    let mut accounts: Vec<AccountObservation> = fixture
        .watch
        .iter()
        .filter_map(|watched| get(&watched.pubkey))
        .collect();
    accounts.sort_by(|a, b| a.pubkey.cmp(&b.pubkey));
    accounts
}

pub mod hex_bytes {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&format!("hex:{}", hex::encode(bytes)))
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Vec<u8>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        let body = raw.strip_prefix("hex:").unwrap_or(&raw);
        hex::decode(body).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::case::parse_address;
    use std::str::FromStr;

    #[test]
    fn observation_round_trips_through_json() {
        let observation = StepObservation {
            outcome: Outcome::Custom { code: 6001 },
            logs: vec!["Program log: nope".to_string()],
            compute_units: Some(42),
            fee: Some(5_000),
            return_data: vec![0, 1, 2],
            accounts: vec![AccountObservation {
                pubkey: "11111111111111111111111111111111".to_string(),
                lamports: 7,
                owner: "11111111111111111111111111111111".to_string(),
                executable: false,
                data: vec![9, 8],
            }],
        };
        let encoded = serde_json::to_string(&observation).unwrap();
        assert!(encoded.contains("hex:000102"));
        let decoded: StepObservation = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, observation);
    }

    #[test]
    fn outcome_json_shape_is_stable() {
        assert_eq!(
            serde_json::to_string(&Outcome::Success).unwrap(),
            r#"{"kind":"success"}"#
        );
        assert_eq!(
            serde_json::to_string(&Outcome::Custom { code: 3 }).unwrap(),
            r#"{"kind":"custom","code":3}"#
        );
    }

    #[test]
    fn address_parsing_is_shared_with_cases() {
        let address = parse_address("11111111111111111111111111111111", "test").unwrap();
        assert_eq!(
            Address::from_str("11111111111111111111111111111111").unwrap(),
            address
        );
    }
}
