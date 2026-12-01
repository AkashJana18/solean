//! Deterministic case generation.
//!
//! The generator is intentionally small and seeded. It produces valid cases over
//! the builtin System program so the harness can run without an external program
//! corpus. A failing seed is always reproducible.

use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::case::{
    AccountMetaSpec, AccountSpec, Case, DataSpec, Expectations, ProgramSpec, StepSpec,
};
use crate::SCHEMA_VERSION;

pub const SYSTEM_PROGRAM_ID: &str = "11111111111111111111111111111111";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenProfile {
    SystemTransfer,
    SystemEdge,
}

impl GenProfile {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system-transfer" => Some(Self::SystemTransfer),
            "system-edge" => Some(Self::SystemEdge),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::SystemTransfer => "system-transfer",
            Self::SystemEdge => "system-edge",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GenConfig {
    pub seed: u64,
    pub count: usize,
    pub profile: GenProfile,
}

impl Default for GenConfig {
    fn default() -> Self {
        Self {
            seed: 0,
            count: 10,
            profile: GenProfile::SystemTransfer,
        }
    }
}

#[derive(Debug, Error)]
pub enum GenerateError {
    #[error("failed to create {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to serialize generated case: {0}")]
    Toml(#[from] toml::ser::Error),
}

pub fn generate(config: GenConfig) -> Vec<Case> {
    (0..config.count)
        .map(|index| generate_one(config, index))
        .collect()
}

pub fn write_cases(dir: impl AsRef<Path>, cases: &[Case]) -> Result<Vec<PathBuf>, GenerateError> {
    let dir = dir.as_ref();
    fs::create_dir_all(dir).map_err(|source| GenerateError::Io {
        path: dir.to_path_buf(),
        source,
    })?;

    let mut written = Vec::with_capacity(cases.len());
    for (index, case) in cases.iter().enumerate() {
        let path = dir.join(format!("{index:03}-{}.toml", slug(&case.name)));
        let raw = toml::to_string_pretty(case)?;
        fs::write(&path, raw).map_err(|source| GenerateError::Io {
            path: path.clone(),
            source,
        })?;
        written.push(path);
    }
    Ok(written)
}

fn generate_one(config: GenConfig, index: usize) -> Case {
    let mut rng = Rng::new(
        config
            .seed
            .wrapping_add((index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)),
    );
    let payer_lamports = 1_000_000_000 + rng.below(9_000_000_000);
    let recipient_lamports = rng.below(2_000_000_000);

    let amounts = match config.profile {
        GenProfile::SystemTransfer => vec![
            0,
            1,
            payer_lamports / 2,
            payer_lamports,
            payer_lamports.saturating_add(1),
            u64::MAX,
            rng.below(payer_lamports.saturating_add(1)),
        ],
        GenProfile::SystemEdge => vec![0, 1, payer_lamports, payer_lamports + 1, u64::MAX],
    };
    let amount = amounts[(rng.next() as usize) % amounts.len()];
    let recipient_writable = match config.profile {
        GenProfile::SystemTransfer => true,
        GenProfile::SystemEdge => rng.below(4) != 0,
    };
    let step_count = match config.profile {
        GenProfile::SystemTransfer => 1 + (rng.below(3) as usize),
        GenProfile::SystemEdge => 1,
    };

    let steps = (0..step_count)
        .map(|step_index| StepSpec {
            program: "system".to_string(),
            accounts: vec![
                AccountMetaSpec {
                    account: Some("payer".to_string()),
                    pubkey: None,
                    is_signer: true,
                    is_writable: true,
                },
                AccountMetaSpec {
                    account: Some("recipient".to_string()),
                    pubkey: None,
                    is_signer: false,
                    is_writable: recipient_writable,
                },
            ],
            data: transfer_data(if step_index == 0 {
                amount
            } else {
                rng.below(payer_lamports.saturating_add(1))
            }),
            clock_slot: None,
        })
        .collect();

    Case {
        schema_version: SCHEMA_VERSION,
        name: format!("generated/{}/{index}", config.profile.as_str()),
        description: Some(format!(
            "seed {} index {index} profile {}",
            config.seed,
            config.profile.as_str()
        )),
        payer: Some("payer".to_string()),
        programs: vec![ProgramSpec {
            name: "system".to_string(),
            id: SYSTEM_PROGRAM_ID.to_string(),
            builtin: true,
            path: None,
            sha256: None,
            builds: Vec::new(),
        }],
        accounts: vec![
            AccountSpec {
                name: "payer".to_string(),
                pubkey: None,
                signer_seed: Some(format!("gen-{}-{index}-payer", config.seed)),
                lamports: payer_lamports,
                owner: None,
                executable: false,
                data: DataSpec::empty(),
            },
            AccountSpec {
                name: "recipient".to_string(),
                pubkey: None,
                signer_seed: Some(format!("gen-{}-{index}-recipient", config.seed)),
                lamports: recipient_lamports,
                owner: None,
                executable: false,
                data: DataSpec::empty(),
            },
        ],
        steps,
        expect: Expectations {
            max_compute_units: Some(200_000),
            cu_tolerance: None,
            ignore_logs: None,
        },
    }
}

fn transfer_data(amount: u64) -> DataSpec {
    let mut data = Vec::with_capacity(12);
    data.extend_from_slice(&2u32.to_le_bytes());
    data.extend_from_slice(&amount.to_le_bytes());
    DataSpec(data)
}

fn slug(value: &str) -> String {
    value
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            0
        } else {
            self.next() % bound
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn serialize(cases: &[Case]) -> String {
        cases
            .iter()
            .map(|case| toml::to_string_pretty(case).unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn generation_is_deterministic() {
        let config = GenConfig {
            seed: 42,
            count: 5,
            profile: GenProfile::SystemTransfer,
        };
        let first = generate(config);
        let second = generate(config);
        assert_eq!(serialize(&first), serialize(&second));
        assert_eq!(first.len(), 5);
    }

    #[test]
    fn different_seeds_differ() {
        let a = generate(GenConfig {
            seed: 1,
            count: 3,
            ..Default::default()
        });
        let b = generate(GenConfig {
            seed: 2,
            count: 3,
            ..Default::default()
        });
        assert_ne!(serialize(&a), serialize(&b));
    }

    #[test]
    fn every_generated_case_validates_and_prepares() {
        for profile in [GenProfile::SystemTransfer, GenProfile::SystemEdge] {
            let cases = generate(GenConfig {
                seed: 7,
                count: 25,
                profile,
            });
            for case in cases {
                case.validate().unwrap();
                case.prepare(".").unwrap();
            }
        }
    }

    #[test]
    fn writes_one_file_per_case() {
        let dir = tempfile::tempdir().unwrap();
        let cases = generate(GenConfig {
            seed: 9,
            count: 3,
            profile: GenProfile::SystemTransfer,
        });
        let paths = write_cases(dir.path(), &cases).unwrap();
        assert_eq!(paths.len(), 3);
        for path in paths {
            assert!(path.exists());
        }
    }
}
