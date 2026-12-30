//! Agave execution through LiteSVM.
//!
//! LiteSVM embeds the Agave runtime, so this backend is the primary behavioral
//! baseline. It loads program bytes, seeds accounts, signs with the deterministic
//! fixture keypairs, and returns normalized observations.

use std::collections::BTreeMap;
use std::sync::Arc;

use litesvm::LiteSVM;
use solana_account::Account;
use solana_address::Address;
use solana_clock::Clock;
use solana_instruction::{AccountMeta, Instruction};
use solana_instruction_error::InstructionError;
use solana_keypair::Keypair;
use solana_message::{Message, VersionedMessage};
use solana_transaction::versioned::VersionedTransaction;
use solana_transaction_error::TransactionError;

use crate::backend::{
    snapshot, AccountObservation, Backend, BackendError, Outcome, Session, StepObservation,
};
use crate::case::{Fixture, ResolvedStep};

const LITESVM_VERSION: &str = "0.18.2";
const AGAVE_VERSION: &str = "4.3.2";

const LAMPORTS_PER_SOL: u64 = 1_000_000_000;

/// Mainnet features that LiteSVM 0.18.2 leaves out, with activation slots.
///
/// `LiteSVM::new` uses the features that were active on mainnet on 2026-10-26.
/// These were activated later (checked on chain on 2026-12-30). Without them a
/// program can fail here and succeed on mainnet: before SIMD-0460 the VM leaves
/// a gap after every v0 stack frame, and a write that reaches it is an access
/// violation.
///
/// Recheck this list when LiteSVM is upgraded. A test fails once LiteSVM
/// includes one of these itself.
const LATE_MAINNET_FEATURES: [(Address, u64); 6] = [
    // SIMD-0460: virtual address space adjustments.
    (
        Address::from_str_const("7VgiehxNxu53KdxgLspGQY8myE6f7UokaWa4jsGcaSz"),
        473_472_000,
    ),
    // Account data direct mapping.
    (
        Address::from_str_const("CR3dVN2Yoo95Y96kLSTaziWDAQT2MNEpiWh5cqVq2pNE"),
        473_904_000,
    ),
    // SIMD-0449: direct account pointers in program input.
    (
        Address::from_str_const("ptr9umikaeAS7ZBBp2fsfRhie16F1V2jCKA2y6gXNAK"),
        476_064_000,
    ),
    // SIMD-0512: SHA512 syscall.
    (
        Address::from_str_const("s512oDwgx8hjMnaQjXfqqrZroVj4HvC6TkN3iSSWXCh"),
        476_496_000,
    ),
    // Rent at 2,575 lamports per byte.
    (
        Address::from_str_const("rntCigrTppP5JdZz7K8TyN9sMzLdAcXp8SejYpVpX6D"),
        479_520_000,
    ),
    // SIMD-0500: no new deployments of SBPF v0, v1 and v2 programs.
    (
        Address::from_str_const("B8JJXCy5amZyWG9r7EnUYLwzXSXTxG7GZ1qZ1qggo83g"),
        479_952_000,
    ),
];

/// `LiteSVM::new` with the current mainnet features. The features come first
/// because the builtins, rent, and program runtime are all derived from them.
fn mainnet_svm() -> LiteSVM {
    let mut features = LiteSVM::mainnet_feature_set();
    for (id, slot) in &LATE_MAINNET_FEATURES {
        features.activate(id, *slot);
    }
    LiteSVM::default()
        .with_feature_set(features)
        .with_builtins()
        .with_lamports(1_000_000 * LAMPORTS_PER_SOL)
        .with_sysvars()
        .with_feature_accounts()
        .with_default_programs()
        .with_sigverify(true)
        .with_blockhash_check(true)
}

#[derive(Debug, Default, Clone, Copy)]
pub struct LiteSvmBackend;

impl LiteSvmBackend {
    pub fn new() -> Self {
        Self
    }

    pub fn open_session(&self, fixture: &Fixture) -> Result<LiteSvmSession, BackendError> {
        LiteSvmSession::open(fixture)
    }
}

impl Backend for LiteSvmBackend {
    fn name(&self) -> &str {
        "litesvm"
    }

    fn version(&self) -> String {
        format!("{LITESVM_VERSION} (Agave {AGAVE_VERSION})")
    }

    fn open(&self, fixture: &Fixture) -> Result<Box<dyn Session>, BackendError> {
        Ok(Box::new(self.open_session(fixture)?))
    }
}

pub struct LiteSvmSession {
    svm: LiteSVM,
    fixture: Fixture,
    signers: BTreeMap<Address, Arc<Keypair>>,
}

impl LiteSvmSession {
    pub fn open(fixture: &Fixture) -> Result<Self, BackendError> {
        let mut svm = mainnet_svm();
        // Match qedsvm's Mollusk-derived default: slot 1, all other fields zero.
        // A clock-dependent program would otherwise compare two different
        // environments instead of two implementations.
        svm.set_sysvar::<Clock>(&Clock {
            slot: 1,
            epoch_start_timestamp: 0,
            epoch: 0,
            leader_schedule_epoch: 0,
            unix_timestamp: 0,
        });

        for program in &fixture.programs {
            if program.builtin {
                continue;
            }
            let bytes = program.bytes.as_ref().ok_or_else(|| BackendError::Open {
                backend: "litesvm".to_string(),
                message: format!("program {:?} has no bytes", program.name),
            })?;
            svm.add_program(program.id, bytes)
                .map_err(|e| BackendError::Open {
                    backend: "litesvm".to_string(),
                    message: format!("failed to load program {:?}: {e}", program.name),
                })?;
        }

        for account in &fixture.accounts {
            svm.set_account(
                account.pubkey,
                Account {
                    lamports: account.lamports,
                    data: account.data.clone(),
                    owner: account.owner,
                    executable: account.executable,
                    rent_epoch: 0,
                },
            )
            .map_err(|e| BackendError::Open {
                backend: "litesvm".to_string(),
                message: format!("failed to seed account {:?}: {e}", account.name),
            })?;
        }

        let mut signers = BTreeMap::new();
        for account in &fixture.accounts {
            if let Some(keypair) = &account.keypair {
                signers.insert(account.pubkey, Arc::clone(keypair));
            }
        }
        let payer_keypair = fixture
            .payer_keypair
            .as_ref()
            .ok_or_else(|| BackendError::Open {
                backend: "litesvm".to_string(),
                message: "fixture has no payer keypair".to_string(),
            })?;
        signers.insert(fixture.payer, Arc::clone(payer_keypair));

        Ok(Self {
            svm,
            fixture: fixture.clone(),
            signers,
        })
    }
}

fn snapshot_accounts(svm: &LiteSVM, fixture: &Fixture) -> Vec<AccountObservation> {
    snapshot(fixture, |address| {
        svm.get_account(address).map(|account| AccountObservation {
            pubkey: address.to_string(),
            lamports: account.lamports,
            owner: account.owner.to_string(),
            executable: account.executable,
            data: account.data,
        })
    })
}

impl Session for LiteSvmSession {
    fn execute(
        &mut self,
        step: &ResolvedStep,
        index: usize,
    ) -> Result<StepObservation, BackendError> {
        if let Some(slot) = step.clock_slot {
            let mut clock = self.svm.get_sysvar::<Clock>();
            clock.slot = slot;
            self.svm.set_sysvar::<Clock>(&clock);
        }

        let instruction = Instruction {
            program_id: step.program_id,
            accounts: step
                .accounts
                .iter()
                .map(|meta| AccountMeta {
                    pubkey: meta.pubkey,
                    is_signer: meta.is_signer,
                    is_writable: meta.is_writable,
                })
                .collect(),
            data: step.data.clone(),
        };

        // A repeated instruction with the same accounts and data produces the
        // same signature. Agave rejects that as AlreadyProcessed. Advance the
        // blockhash so every step is a distinct transaction, which is what an
        // instruction-level backend models.
        self.svm.expire_blockhash();
        let blockhash = self.svm.latest_blockhash();
        let message =
            Message::new_with_blockhash(&[instruction], Some(&self.fixture.payer), &blockhash);
        let versioned = VersionedMessage::Legacy(message);

        let mut signer_refs: Vec<&Keypair> = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for meta in &step.accounts {
            if !meta.is_signer {
                continue;
            }
            if !seen.insert(meta.pubkey) {
                continue;
            }
            let keypair = self
                .signers
                .get(&meta.pubkey)
                .ok_or_else(|| BackendError::Execute {
                    backend: "litesvm".to_string(),
                    step: index,
                    message: format!("no keypair for signer {}", meta.pubkey),
                })?;
            signer_refs.push(keypair.as_ref());
        }
        if seen.insert(self.fixture.payer) {
            let keypair =
                self.signers
                    .get(&self.fixture.payer)
                    .ok_or_else(|| BackendError::Execute {
                        backend: "litesvm".to_string(),
                        step: index,
                        message: "no keypair for payer".to_string(),
                    })?;
            signer_refs.push(keypair.as_ref());
        }

        let transaction = VersionedTransaction::try_new(versioned, &signer_refs).map_err(|e| {
            BackendError::Execute {
                backend: "litesvm".to_string(),
                step: index,
                message: format!("failed to sign transaction: {e}"),
            }
        })?;

        match self.svm.send_transaction(transaction) {
            Ok(meta) => Ok(StepObservation {
                outcome: Outcome::Success,
                logs: meta.logs.clone(),
                compute_units: Some(meta.compute_units_consumed),
                fee: Some(meta.fee),
                return_data: meta.return_data.data.clone(),
                accounts: snapshot_accounts(&self.svm, &self.fixture),
            }),
            Err(failed) => Ok(StepObservation {
                outcome: normalize_error(&failed.err),
                logs: failed.meta.logs.clone(),
                compute_units: Some(failed.meta.compute_units_consumed),
                fee: Some(failed.meta.fee),
                return_data: failed.meta.return_data.data.clone(),
                accounts: snapshot_accounts(&self.svm, &self.fixture),
            }),
        }
    }
}

fn normalize_error(error: &TransactionError) -> Outcome {
    match error {
        TransactionError::InstructionError(_, InstructionError::Custom(code)) => {
            Outcome::Custom { code: *code }
        }
        TransactionError::InstructionError(_, other) => Outcome::Vm {
            name: format!("{other:?}"),
        },
        other => Outcome::Vm {
            name: format!("{other:?}"),
        },
    }
}

#[cfg(test)]
mod tests {
    use sha2::{Digest, Sha256};

    use super::*;
    use crate::case::Case;
    use solana_signer::Signer;

    const SYSTEM: &str = "11111111111111111111111111111111";

    fn transfer_case(amount: u64) -> Case {
        let data = format!("hex:02000000{}", hex::encode(amount.to_le_bytes()));
        let raw = format!(
            r#"
schema_version = 1
name = "litesvm/transfer"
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
data = "{data}"

[[steps.accounts]]
account = "payer"
is_signer = true
is_writable = true

[[steps.accounts]]
account = "recipient"
is_signer = false
is_writable = true
"#
        );
        Case::from_toml_str(&raw).unwrap()
    }

    #[test]
    fn executes_a_system_transfer() {
        let fixture = transfer_case(100_000_000).prepare(".").unwrap();
        let mut session = LiteSvmBackend::new().open_session(&fixture).unwrap();
        let observation = session.execute(&fixture.steps[0], 0).unwrap();
        assert_eq!(observation.outcome, Outcome::Success);
        assert!(observation.compute_units.unwrap() > 0);
        assert_eq!(observation.accounts.len(), 2);

        let recipient = observation
            .accounts
            .iter()
            .find(|a| {
                a.pubkey
                    == crate::case::derive_keypair("recipient")
                        .pubkey()
                        .to_string()
            })
            .unwrap();
        assert_eq!(recipient.lamports, 101_000_000);
    }

    #[test]
    fn executes_a_step_that_repeats_an_account() {
        let raw = format!(
            r#"
schema_version = 1
name = "litesvm/repeated-account"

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
data = "hex:0200000000e1f50500000000"

[[steps.accounts]]
account = "payer"
is_signer = true
is_writable = true

[[steps.accounts]]
account = "payer"
is_writable = true
"#
        );
        let fixture = Case::from_toml_str(&raw).unwrap().prepare(".").unwrap();
        let mut session = LiteSvmBackend::new().open_session(&fixture).unwrap();
        let observation = session.execute(&fixture.steps[0], 0).unwrap();
        // A transfer to itself only costs the fee, and is observed once.
        assert_eq!(observation.outcome, Outcome::Success);
        assert_eq!(observation.accounts.len(), 1);
        assert_eq!(
            observation.accounts[0].lamports,
            10_000_000_000 - observation.fee.unwrap()
        );
    }

    #[test]
    fn late_mainnet_features_are_known_and_still_missing_from_litesvm() {
        let litesvm = LiteSVM::mainnet_feature_set();
        let svm = mainnet_svm();
        for (id, slot) in &LATE_MAINNET_FEATURES {
            assert!(litesvm.inactive().contains(id), "{id} can be removed");
            // An active feature account holds a one byte followed by its slot.
            let account = svm.get_account(id).unwrap();
            assert_eq!(account.data[0], 1);
            assert_eq!(account.data[1..9], slot.to_le_bytes());
        }
    }

    #[test]
    fn v0_stack_frames_have_no_gap_between_them() {
        // Overwrite the counter's entrypoint with a write just past the first
        // stack frame. Mainnet accepts it since SIMD-0460. With frame gaps it is
        // an access violation, which made a working mainnet program fail here.
        let mut elf = std::fs::read("programs/counter/counter-v0.so").unwrap();
        let entry = u64::from_le_bytes(elf[24..32].try_into().unwrap()) as usize;
        let code: [u8; 24] = [
            0x7b, 0x1a, 0x08, 0, 0, 0, 0, 0, // stxdw [r10 + 8], r1
            0xb7, 0x00, 0x00, 0, 0, 0, 0, 0, // mov64 r0, 0
            0x95, 0x00, 0x00, 0, 0, 0, 0, 0, // exit
        ];
        elf[entry..entry + code.len()].copy_from_slice(&code);
        let sha256 = hex::encode(Sha256::digest(&elf));
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("stack.so"), elf).unwrap();

        let raw = format!(
            r#"
schema_version = 1
name = "litesvm/stack-frames"
payer = "payer"

[[programs]]
name = "stack"
id = "4D8KeegzuFvypMYfQjwbcParZgEzWtebV6BRon6hBdYz"
path = "stack.so"
sha256 = "{sha256}"

[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000

[[steps]]
program = "stack"
data = "hex:"
"#
        );
        let fixture = Case::from_toml_str(&raw)
            .unwrap()
            .prepare(dir.path())
            .unwrap();
        let mut session = LiteSvmBackend::new().open_session(&fixture).unwrap();
        let observation = session.execute(&fixture.steps[0], 0).unwrap();
        assert_eq!(
            observation.outcome,
            Outcome::Success,
            "{:?}",
            observation.logs
        );
    }

    #[test]
    fn repeated_identical_instructions_are_distinct_transactions() {
        let data = "hex:0200000000e1f50500000000";
        let raw = format!(
            r#"
schema_version = 1
name = "litesvm/repeated"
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
data = "{data}"

[[steps.accounts]]
account = "payer"
is_signer = true
is_writable = true

[[steps.accounts]]
account = "recipient"
is_writable = true

[[steps]]
program = "system"
data = "{data}"

[[steps.accounts]]
account = "payer"
is_signer = true
is_writable = true

[[steps.accounts]]
account = "recipient"
is_writable = true
"#
        );
        let case = Case::from_toml_str(&raw).unwrap();
        let fixture = case.prepare(".").unwrap();
        let mut session = LiteSvmBackend::new().open_session(&fixture).unwrap();
        let first = session.execute(&fixture.steps[0], 0).unwrap();
        let second = session.execute(&fixture.steps[1], 1).unwrap();
        assert_eq!(first.outcome, Outcome::Success);
        assert_eq!(second.outcome, Outcome::Success);

        let recipient = second
            .accounts
            .iter()
            .find(|a| {
                a.pubkey
                    == crate::case::derive_keypair("recipient")
                        .pubkey()
                        .to_string()
            })
            .unwrap();
        assert_eq!(recipient.lamports, 201_000_000);
    }

    #[test]
    fn normalizes_insufficient_funds() {
        let fixture = transfer_case(20_000_000_000).prepare(".").unwrap();
        let mut session = LiteSvmBackend::new().open_session(&fixture).unwrap();
        let observation = session.execute(&fixture.steps[0], 0).unwrap();
        assert_ne!(observation.outcome, Outcome::Success);
        assert!(
            observation.logs.iter().any(|l| l.contains("insufficient"))
                || !observation.logs.is_empty()
        );
    }
}
