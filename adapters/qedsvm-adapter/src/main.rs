//! `solean` process-protocol adapter for qedsvm.
//!
//! This binary is built inside a qedsvm checkout by `install.sh`. It reads one
//! `solean` batch request from stdin and writes one batch response to stdout.
//! See `docs/ADAPTERS.md` for the protocol contract.

use std::collections::HashMap;
use std::io::{self, Read};
use std::str::FromStr;

use anyhow::{bail, Context, Result};
use base64::Engine;
use qedsvm::{vm_fault_name, InstructionResult, ProgramResult, Svm, SysvarWire};
use serde::{Deserialize, Serialize};
use solana_account::{Account, AccountSharedData, ReadableAccount};
use solana_instruction::{AccountMeta, Instruction};
use solana_program_error::ProgramError;
use solana_pubkey::Pubkey;

const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    schema_version: u32,
    case_name: String,
    programs: Vec<Program>,
    accounts: Vec<SeedAccount>,
    #[serde(rename = "payer")]
    _payer: String,
    steps: Vec<Step>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Program {
    name: String,
    id: String,
    builtin: bool,
    path: Option<String>,
    sha256: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct SeedAccount {
    name: String,
    pubkey: String,
    lamports: u64,
    owner: String,
    executable: bool,
    data: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    program_id: String,
    accounts: Vec<Meta>,
    data: String,
    #[serde(default, rename = "clock_slot")]
    clock_slot: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Meta {
    pubkey: String,
    is_signer: bool,
    is_writable: bool,
}

#[derive(Debug, Serialize)]
struct Response {
    schema_version: u32,
    steps: Vec<StepObservation>,
}

#[derive(Debug, Serialize)]
struct StepObservation {
    outcome: Outcome,
    logs: Vec<String>,
    compute_units: Option<u64>,
    return_data: String,
    accounts: Vec<AccountObservation>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Outcome {
    Success,
    Custom { code: u32 },
    Vm { name: String },
    Backend { message: String },
}

#[derive(Debug, Serialize)]
struct AccountObservation {
    pubkey: String,
    lamports: u64,
    owner: String,
    executable: bool,
    data: String,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("solean-qedsvm-adapter: {error:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let mut raw = String::new();
    io::stdin()
        .read_to_string(&mut raw)
        .context("failed to read request from stdin")?;
    let request: Request = serde_json::from_str(&raw).context("failed to parse request")?;
    if request.schema_version != SCHEMA_VERSION {
        bail!(
            "request schema_version {} does not match {SCHEMA_VERSION}",
            request.schema_version
        );
    }

    let mut programs: Vec<(Pubkey, Vec<u8>)> = Vec::new();
    for program in &request.programs {
        if program.builtin {
            continue;
        }
        let path = program
            .path
            .as_ref()
            .with_context(|| format!("program {:?} has no path", program.name))?;
        let bytes = std::fs::read(path)
            .with_context(|| format!("failed to read program {:?} at {path}", program.name))?;
        if let Some(expected) = &program.sha256 {
            let actual = sha256_hex(&bytes);
            if !actual.eq_ignore_ascii_case(expected) {
                bail!(
                    "program {:?} hash mismatch: expected {expected}, got {actual}",
                    program.name
                );
            }
        }
        let id = parse_pubkey(&program.id)?;
        programs.push((id, bytes));
    }

    let mut accounts: HashMap<Pubkey, AccountSharedData> = HashMap::new();
    for account in &request.accounts {
        let owner = parse_pubkey(&account.owner)?;
        let data = parse_data(&account.data)?;
        let shared = AccountSharedData::from(Account {
            lamports: account.lamports,
            data,
            owner,
            executable: account.executable,
            rent_epoch: 0,
        });
        accounts.insert(parse_pubkey(&account.pubkey)?, shared);
    }

    // Registered programs are executable on-chain. When a step passes a program
    // account to an instruction, present it as an executable account owned by
    // the upgradeable loader, like the Agave baseline does.
    let program_ids: std::collections::HashSet<Pubkey> =
        programs.iter().map(|(id, _)| *id).collect();
    let loader = Pubkey::from_str("BPFLoaderUpgradeab1e11111111111111111111111")
        .context("invalid loader pubkey")?;

    let mut steps = Vec::with_capacity(request.steps.len());
    let mut clock_slot: Option<u64> = None;
    for (index, step) in request.steps.iter().enumerate() {
        if let Some(slot) = step.clock_slot {
            clock_slot = Some(slot);
        }
        let program_id = parse_pubkey(&step.program_id)?;
        let metas = step
            .accounts
            .iter()
            .map(|meta| {
                Ok(AccountMeta {
                    pubkey: parse_pubkey(&meta.pubkey)?,
                    is_signer: meta.is_signer,
                    is_writable: meta.is_writable,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let instruction = Instruction {
            program_id,
            accounts: metas,
            data: parse_data(&step.data)?,
        };

        let pairs: Vec<(Pubkey, AccountSharedData)> = step
            .accounts
            .iter()
            .map(|meta| {
                let pubkey = parse_pubkey(&meta.pubkey)?;
                let account = accounts
                    .get(&pubkey)
                    .cloned()
                    .or_else(|| {
                        program_ids.contains(&pubkey).then(|| {
                            AccountSharedData::from(Account {
                                lamports: 1,
                                data: Vec::new(),
                                owner: loader,
                                executable: true,
                                rent_epoch: 0,
                            })
                        })
                    })
                    .unwrap_or_default();
                Ok((pubkey, account))
            })
            .collect::<Result<Vec<_>>>()?;

        let mut svm = Svm::new();
        for (id, bytes) in &programs {
            svm.add_program(id, bytes);
        }
        if let Some(slot) = clock_slot {
            svm = svm.with_sysvars(sysvars_at_slot(slot));
        }

        let result = svm
            .process_instruction(&instruction, &pairs)
            .with_context(|| format!("qedsvm failed at step {index} for {}", request.case_name))?;

        for (pubkey, account) in &result.resulting_accounts {
            accounts.insert(*pubkey, account.clone());
        }

        steps.push(observe(&request, &accounts, &result));
    }

    let response = Response {
        schema_version: SCHEMA_VERSION,
        steps,
    };
    serde_json::to_writer(io::stdout(), &response).context("failed to write response")?;
    println!();
    Ok(())
}

/// qedsvm's default sysvars with the clock slot replaced.
///
/// The byte layouts match the pinned defaults in `SVM/Syscalls/SysvarData.lean`
/// at the qedsvm revision this adapter targets. A case's `clock_slot` only
/// changes the clock, which is what the Agave baseline does.
fn sysvars_at_slot(slot: u64) -> SysvarWire {
    let mut clock = Vec::with_capacity(40);
    clock.extend_from_slice(&slot.to_le_bytes());
    clock.resize(40, 0);

    let mut schedule = Vec::with_capacity(33);
    schedule.extend_from_slice(&432_000u64.to_le_bytes());
    schedule.extend_from_slice(&432_000u64.to_le_bytes());
    schedule.resize(33, 0);

    let rent: [u8; 17] = [
        0x30, 0x1b, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xf0, 0x3f, 0x32,
    ];

    // `SlotHashes` default: a bincode Vec with one zero entry.
    let mut slot_hashes = vec![0u8; 20_488];
    slot_hashes[1] = 2;

    // `StakeHistory` default: a bincode Vec with one zero entry.
    let mut stake_history = vec![0u8; 40];
    stake_history[0] = 1;

    SysvarWire {
        clock,
        rent: rent.to_vec(),
        epoch_schedule: schedule,
        epoch_rewards: vec![0u8; 81],
        last_restart_slot: vec![0u8; 8],
        slot_hashes,
        stake_history,
        total_stake: 0,
        vote_stake: Vec::new(),
    }
}

fn observe(
    request: &Request,
    accounts: &HashMap<Pubkey, AccountSharedData>,
    result: &InstructionResult,
) -> StepObservation {
    let outcome = if let Some(violation) = &result.poststate_violation {
        Outcome::Backend {
            message: format!("poststate violation: {violation:?}"),
        }
    } else {
        match &result.program_result {
            ProgramResult::Success => Outcome::Success,
            ProgramResult::ProgramError(ProgramError::Custom(code)) => {
                Outcome::Custom { code: *code }
            }
            ProgramResult::ProgramError(error) => Outcome::Vm {
                name: format!("{error:?}"),
            },
            ProgramResult::Failure { exit_code } => {
                // Agave decodes a nonzero low-half r0 as `ProgramError::Custom`.
                // qedsvm keeps it as a raw exit code, so normalize it here instead
                // of reporting a VM fault that the baseline never produced.
                if *exit_code <= u64::from(u32::MAX) {
                    Outcome::Custom {
                        code: *exit_code as u32,
                    }
                } else {
                    Outcome::Vm {
                        name: format!("exit_code:{exit_code}"),
                    }
                }
            }
            ProgramResult::OutOfBudget => Outcome::Vm {
                name: "out_of_budget".to_string(),
            },
            ProgramResult::VmFault { sentinel } => Outcome::Vm {
                name: format!("vm_fault:{}", vm_fault_name(*sentinel)),
            },
        }
    };

    let mut observed = Vec::new();
    for account in &request.accounts {
        let Ok(pubkey) = parse_pubkey(&account.pubkey) else {
            continue;
        };
        if let Some(state) = accounts.get(&pubkey) {
            // Agave purges a zero-lamport account at the transaction boundary.
            // qedsvm keeps the map entry, so drop it to match the observation.
            if state.lamports() == 0 {
                continue;
            }
            observed.push(AccountObservation {
                pubkey: pubkey.to_string(),
                lamports: state.lamports(),
                owner: state.owner().to_string(),
                executable: state.executable(),
                data: format!("hex:{}", hex::encode(state.data())),
            });
        }
    }
    observed.sort_by(|a, b| a.pubkey.cmp(&b.pubkey));

    StepObservation {
        outcome,
        logs: result
            .logs
            .iter()
            .map(|line| String::from_utf8_lossy(line).into_owned())
            .collect(),
        compute_units: Some(result.compute_units_consumed),
        return_data: format!("hex:{}", hex::encode(&result.return_data)),
        accounts: observed,
    }
}

fn parse_pubkey(raw: &str) -> Result<Pubkey> {
    Pubkey::from_str(raw).with_context(|| format!("invalid pubkey {raw:?}"))
}

fn parse_data(raw: &str) -> Result<Vec<u8>> {
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    if let Some(rest) = raw.strip_prefix("hex:") {
        return hex::decode(rest).context("invalid hex data");
    }
    if let Some(rest) = raw.strip_prefix("base64:") {
        return base64::engine::general_purpose::STANDARD
            .decode(rest)
            .context("invalid base64 data");
    }
    if let Some(rest) = raw.strip_prefix("utf8:") {
        return Ok(rest.as_bytes().to_vec());
    }
    bail!("data must use a hex:, base64:, or utf8: prefix")
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(bytes))
}
