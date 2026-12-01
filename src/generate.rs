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
    Counter,
    LeanCounter,
}

impl GenProfile {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system-transfer" => Some(Self::SystemTransfer),
            "system-edge" => Some(Self::SystemEdge),
            "counter" => Some(Self::Counter),
            "lean-counter" => Some(Self::LeanCounter),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::SystemTransfer => "system-transfer",
            Self::SystemEdge => "system-edge",
            Self::Counter => "counter",
            Self::LeanCounter => "lean-counter",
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
    generate_in(config, Path::new("programs"))
}

pub fn generate_in(config: GenConfig, programs_dir: &Path) -> Vec<Case> {
    let programs_dir =
        fs::canonicalize(programs_dir).unwrap_or_else(|_| programs_dir.to_path_buf());
    (0..config.count)
        .map(|index| match config.profile {
            GenProfile::SystemTransfer | GenProfile::SystemEdge => generate_system(config, index),
            GenProfile::Counter => generate_counter(config, index, &programs_dir, false),
            GenProfile::LeanCounter => generate_counter(config, index, &programs_dir, true),
        })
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

fn generate_system(config: GenConfig, index: usize) -> Case {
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
        _ => unreachable!("generate_system called for a counter profile"),
    };
    let amount = amounts[(rng.next() as usize) % amounts.len()];
    let recipient_writable = match config.profile {
        GenProfile::SystemTransfer => true,
        GenProfile::SystemEdge => rng.below(4) != 0,
        _ => unreachable!("generate_system called for a counter profile"),
    };
    let step_count = match config.profile {
        GenProfile::SystemTransfer => 1 + (rng.below(3) as usize),
        GenProfile::SystemEdge => 1,
        _ => unreachable!("generate_system called for a counter profile"),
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

fn generate_counter(config: GenConfig, index: usize, programs_dir: &Path, lean: bool) -> Case {
    let mut rng = Rng::new(
        config
            .seed
            .wrapping_add((index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)),
    );
    let (program_path, sha256, profile) = if lean {
        (
            programs_dir.join("lean-counter/counter.so"),
            "3471f8b58586f753fe2cb86d82640a181dece639f337759095d733f160719e7b",
            "lean-counter",
        )
    } else {
        (
            programs_dir.join("counter/counter.so"),
            "f276f2d335a57d426fc81d699c6ce6472720eb9dd3eb390fe48370025d184b63",
            "counter",
        )
    };
    let payer_lamports = 1_000_000_000 + rng.below(9_000_000_000);
    let counter_lamports = 1_000_000 + rng.below(9_000_000);
    let initial = rng.next();
    let step_count = 1 + (rng.below(5) as usize);

    let steps = (0..step_count)
        .map(|_| {
            let op = rng.below(5);
            let data = if lean {
                match op {
                    0 => vec![0],
                    1 => vec![1],
                    2 => {
                        let amount = rng.next();
                        let mut data = vec![2];
                        data.extend_from_slice(&amount.to_le_bytes());
                        data
                    }
                    3 => vec![3],
                    _ => vec![0xff],
                }
            } else {
                match op {
                    0 => vec![0],
                    1 => vec![1],
                    2 => vec![2],
                    _ => vec![0xff],
                }
            };
            StepSpec {
                program: "counter".to_string(),
                accounts: vec![AccountMetaSpec {
                    account: Some("counter".to_string()),
                    pubkey: None,
                    is_signer: false,
                    is_writable: true,
                }],
                data: DataSpec(data),
                clock_slot: None,
            }
        })
        .collect();

    Case {
        schema_version: SCHEMA_VERSION,
        name: format!("generated/{profile}/{index}"),
        description: Some(format!(
            "seed {} index {index} profile {profile}",
            config.seed
        )),
        payer: Some("payer".to_string()),
        programs: vec![ProgramSpec {
            name: "counter".to_string(),
            id: "4D8KeegzuFvypMYfQjwbcParZgEzWtebV6BRon6hBdYz".to_string(),
            builtin: false,
            path: Some(program_path),
            sha256: Some(sha256.to_string()),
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
                name: "counter".to_string(),
                pubkey: None,
                signer_seed: Some(format!("gen-{}-{index}-counter", config.seed)),
                lamports: counter_lamports,
                owner: Some("4D8KeegzuFvypMYfQjwbcParZgEzWtebV6BRon6hBdYz".to_string()),
                executable: false,
                data: DataSpec(initial.to_le_bytes().to_vec()),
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
        for profile in [
            GenProfile::SystemTransfer,
            GenProfile::SystemEdge,
            GenProfile::Counter,
            GenProfile::LeanCounter,
        ] {
            let config = GenConfig {
                seed: 42,
                count: 5,
                profile,
            };
            let first = generate(config);
            let second = generate(config);
            assert_eq!(serialize(&first), serialize(&second));
            assert_eq!(first.len(), 5);
        }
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
        for profile in [
            GenProfile::SystemTransfer,
            GenProfile::SystemEdge,
            GenProfile::Counter,
            GenProfile::LeanCounter,
        ] {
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
    fn counter_profiles_reference_pinned_programs() {
        for (profile, expected) in [
            (GenProfile::Counter, "counter/counter.so"),
            (GenProfile::LeanCounter, "lean-counter/counter.so"),
        ] {
            let cases = generate(GenConfig {
                seed: 3,
                count: 1,
                profile,
            });
            let case = &cases[0];
            let path = case.programs[0].path.as_ref().unwrap();
            assert!(path.ends_with(expected), "unexpected path {path:?}");
            assert_eq!(
                case.programs[0].sha256.as_deref(),
                Some(if profile == GenProfile::LeanCounter {
                    "3471f8b58586f753fe2cb86d82640a181dece639f337759095d733f160719e7b"
                } else {
                    "f276f2d335a57d426fc81d699c6ce6472720eb9dd3eb390fe48370025d184b63"
                })
            );
            case.prepare(".").unwrap();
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
