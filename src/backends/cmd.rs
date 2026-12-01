//! Out-of-process backend adapter.
//!
//! The harness writes one JSON request to stdin and reads one JSON response from
//! stdout. The protocol is versioned in `SPEC.md` section 8 and is intentionally
//! batch oriented: an adapter receives the whole fixture and returns one
//! observation per step.

use std::collections::{BTreeMap, VecDeque};
use std::io::Write;
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};
use solana_sdk_ids::system_program;

use crate::backend::{
    AccountObservation, Backend, BackendError, Outcome, Session, StepObservation,
};
use crate::case::{DataSpec, Fixture};
use crate::SCHEMA_VERSION;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CmdRequest {
    pub schema_version: u32,
    pub case_name: String,
    pub programs: Vec<WireProgram>,
    pub accounts: Vec<WireAccount>,
    pub payer: String,
    pub steps: Vec<WireStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireProgram {
    pub name: String,
    pub id: String,
    pub builtin: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireAccount {
    pub name: String,
    pub pubkey: String,
    pub lamports: u64,
    pub owner: String,
    pub executable: bool,
    pub data: DataSpec,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireStep {
    pub program_id: String,
    pub accounts: Vec<WireMeta>,
    pub data: DataSpec,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clock_slot: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireMeta {
    pub pubkey: String,
    pub is_signer: bool,
    pub is_writable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CmdResponse {
    pub schema_version: u32,
    pub steps: Vec<StepObservation>,
}

impl CmdRequest {
    pub fn from_fixture(fixture: &Fixture) -> Self {
        let programs = fixture
            .programs
            .iter()
            .map(|program| WireProgram {
                name: program.name.clone(),
                id: program.id.to_string(),
                builtin: program.builtin,
                path: program
                    .path
                    .as_ref()
                    .map(|path| path.to_string_lossy().into_owned()),
                sha256: program.sha256.clone(),
            })
            .collect();

        let mut accounts: BTreeMap<String, WireAccount> = BTreeMap::new();
        for account in &fixture.accounts {
            accounts.insert(
                account.pubkey.to_string(),
                WireAccount {
                    name: account.name.clone(),
                    pubkey: account.pubkey.to_string(),
                    lamports: account.lamports,
                    owner: account.owner.to_string(),
                    executable: account.executable,
                    data: DataSpec(account.data.clone()),
                },
            );
        }
        for watched in &fixture.watch {
            accounts
                .entry(watched.pubkey.to_string())
                .or_insert_with(|| WireAccount {
                    name: watched.name.clone(),
                    pubkey: watched.pubkey.to_string(),
                    lamports: 0,
                    owner: system_program::id().to_string(),
                    executable: false,
                    data: DataSpec::empty(),
                });
        }

        let steps = fixture
            .steps
            .iter()
            .map(|step| WireStep {
                program_id: step.program_id.to_string(),
                accounts: step
                    .accounts
                    .iter()
                    .map(|meta| WireMeta {
                        pubkey: meta.pubkey.to_string(),
                        is_signer: meta.is_signer,
                        is_writable: meta.is_writable,
                    })
                    .collect(),
                data: DataSpec(step.data.clone()),
                clock_slot: step.clock_slot,
            })
            .collect();

        Self {
            schema_version: SCHEMA_VERSION,
            case_name: fixture.case_name.clone(),
            programs,
            accounts: accounts.into_values().collect(),
            payer: fixture.payer.to_string(),
            steps,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CmdBackend {
    command: String,
    args: Vec<String>,
    name: String,
}

impl CmdBackend {
    pub fn new(command: impl Into<String>) -> Self {
        Self {
            command: command.into(),
            args: Vec::new(),
            name: "cmd".to_string(),
        }
    }

    pub fn with_args(command: impl Into<String>, args: Vec<String>) -> Self {
        Self {
            command: command.into(),
            args,
            name: "cmd".to_string(),
        }
    }

    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }
}

impl Backend for CmdBackend {
    fn name(&self) -> &str {
        &self.name
    }

    fn version(&self) -> String {
        if self.args.is_empty() {
            self.command.clone()
        } else {
            format!("{} {}", self.command, self.args.join(" "))
        }
    }

    fn open(&self, fixture: &Fixture) -> Result<Box<dyn Session>, BackendError> {
        let request = CmdRequest::from_fixture(fixture);
        let payload = serde_json::to_vec(&request).map_err(|e| BackendError::Protocol {
            backend: self.version(),
            message: format!("failed to serialize request: {e}"),
        })?;

        let mut child = Command::new(&self.command)
            .args(&self.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| BackendError::Open {
                backend: self.version(),
                message: format!("failed to spawn {:?}: {e}", self.command),
            })?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(&payload)
                .map_err(|e| BackendError::Protocol {
                    backend: self.version(),
                    message: format!("failed to write request: {e}"),
                })?;
        }

        let output = child
            .wait_with_output()
            .map_err(|e| BackendError::Protocol {
                backend: self.version(),
                message: format!("failed to wait for adapter: {e}"),
            })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(BackendError::Protocol {
                backend: self.version(),
                message: format!(
                    "adapter exited with {}; stderr: {}",
                    output.status,
                    stderr.trim()
                ),
            });
        }

        let response: CmdResponse =
            serde_json::from_slice(&output.stdout).map_err(|e| BackendError::Protocol {
                backend: self.version(),
                message: format!("failed to parse response: {e}"),
            })?;

        if response.schema_version != SCHEMA_VERSION {
            return Err(BackendError::Protocol {
                backend: self.version(),
                message: format!(
                    "response schema_version {} does not match {}",
                    response.schema_version, SCHEMA_VERSION
                ),
            });
        }
        if response.steps.len() != fixture.steps.len() {
            return Err(BackendError::Protocol {
                backend: self.version(),
                message: format!(
                    "expected {} step observations, got {}",
                    fixture.steps.len(),
                    response.steps.len()
                ),
            });
        }

        Ok(Box::new(CmdSession {
            backend: self.version(),
            steps: response.steps.into(),
        }))
    }
}

struct CmdSession {
    backend: String,
    steps: VecDeque<StepObservation>,
}

impl Session for CmdSession {
    fn execute(
        &mut self,
        _step: &crate::case::ResolvedStep,
        index: usize,
    ) -> Result<StepObservation, BackendError> {
        self.steps.pop_front().ok_or_else(|| BackendError::Execute {
            backend: self.backend.clone(),
            step: index,
            message: "adapter returned fewer observations than requested".to_string(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MockMode {
    Pass,
    Lamports,
    Data,
    ComputeUnits,
    Error,
    DropAccount,
}

impl MockMode {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pass" => Some(Self::Pass),
            "lamports" => Some(Self::Lamports),
            "data" => Some(Self::Data),
            "cu" => Some(Self::ComputeUnits),
            "error" => Some(Self::Error),
            "drop" => Some(Self::DropAccount),
            _ => None,
        }
    }
}

/// Build a protocol response for tests. This is not a VM and must never be used as
/// evidence in a real report.
pub fn mock_response(request: &CmdRequest, mode: MockMode) -> CmdResponse {
    let steps = request
        .steps
        .iter()
        .map(|_| {
            let mut accounts: Vec<AccountObservation> = request
                .accounts
                .iter()
                .map(|account| AccountObservation {
                    pubkey: account.pubkey.clone(),
                    lamports: account.lamports,
                    owner: account.owner.clone(),
                    executable: account.executable,
                    data: account.data.0.clone(),
                })
                .collect();

            let mut outcome = Outcome::Success;
            let mut compute_units = Some(100);
            match mode {
                MockMode::Pass => {}
                MockMode::Lamports => {
                    if let Some(account) = accounts.first_mut() {
                        account.lamports = account.lamports.wrapping_add(1);
                    }
                }
                MockMode::Data => {
                    if let Some(account) = accounts.first_mut() {
                        if account.data.is_empty() {
                            account.data.push(1);
                        } else {
                            account.data[0] ^= 0xff;
                        }
                    }
                }
                MockMode::ComputeUnits => compute_units = Some(101),
                MockMode::Error => outcome = Outcome::Custom { code: 6001 },
                MockMode::DropAccount => {
                    accounts.pop();
                }
            }

            StepObservation {
                outcome,
                logs: vec!["Program log: mock".to_string()],
                compute_units,
                fee: None,
                return_data: Vec::new(),
                accounts,
            }
        })
        .collect();

    CmdResponse {
        schema_version: SCHEMA_VERSION,
        steps,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::case::Case;

    const SYSTEM: &str = "11111111111111111111111111111111";

    fn fixture() -> Fixture {
        let raw = format!(
            r#"
schema_version = 1
name = "cmd/case"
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
    fn request_round_trips_and_contains_the_watch_set() {
        let request = CmdRequest::from_fixture(&fixture());
        assert_eq!(request.accounts.len(), 2);
        assert_eq!(request.steps.len(), 1);
        let encoded = serde_json::to_string(&request).unwrap();
        let decoded: CmdRequest = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.case_name, "cmd/case");
        assert_eq!(
            decoded.steps[0].data.0,
            vec![2, 0, 0, 0, 0, 225, 245, 5, 0, 0, 0, 0]
        );
    }

    #[test]
    fn mock_lamports_changes_exactly_one_account() {
        let request = CmdRequest::from_fixture(&fixture());
        let response = mock_response(&request, MockMode::Lamports);
        let changed = response.steps[0]
            .accounts
            .iter()
            .filter(|account| {
                request
                    .accounts
                    .iter()
                    .any(|seed| seed.pubkey == account.pubkey && seed.lamports != account.lamports)
            })
            .count();
        assert_eq!(changed, 1);
    }

    #[test]
    fn mock_error_sets_a_custom_code() {
        let request = CmdRequest::from_fixture(&fixture());
        let response = mock_response(&request, MockMode::Error);
        assert_eq!(response.steps[0].outcome, Outcome::Custom { code: 6001 });
    }
}
