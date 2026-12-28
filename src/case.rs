//! Case schema, validation, and fixture preparation.
//!
//! A case is the declarative input to the harness: programs to load, accounts to
//! seed, and ordered instructions to execute. A fixture is the validated,
//! resolved form that backends receive. See `SPEC.md` sections 7 and 10.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;

use base64::Engine;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};
use solana_address::Address;
use solana_keypair::Keypair;
use solana_sdk_ids::system_program;
use solana_signer::Signer;
use thiserror::Error;

use crate::SCHEMA_VERSION;

/// A byte string encoded in a case file or protocol message.
///
/// Accepted prefixes are `hex:`, `base64:`, and `utf8:`. An empty string means
/// empty bytes. Serialization always uses `hex:` so reports are stable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataSpec(pub Vec<u8>);

impl DataSpec {
    pub fn empty() -> Self {
        Self(Vec::new())
    }

    pub fn parse(input: &str) -> Result<Self, String> {
        if input.is_empty() {
            return Ok(Self::empty());
        }
        if let Some(rest) = input.strip_prefix("hex:") {
            let bytes = hex::decode(rest).map_err(|e| format!("invalid hex data: {e}"))?;
            return Ok(Self(bytes));
        }
        if let Some(rest) = input.strip_prefix("base64:") {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(rest)
                .map_err(|e| format!("invalid base64 data: {e}"))?;
            return Ok(Self(bytes));
        }
        if let Some(rest) = input.strip_prefix("utf8:") {
            return Ok(Self(rest.as_bytes().to_vec()));
        }
        Err("data must use a hex:, base64:, or utf8: prefix".to_string())
    }

    pub fn to_prefixed_string(&self) -> String {
        format!("hex:{}", hex::encode(&self.0))
    }
}

impl Default for DataSpec {
    fn default() -> Self {
        Self::empty()
    }
}

impl<'de> Deserialize<'de> for DataSpec {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        DataSpec::parse(&raw).map_err(serde::de::Error::custom)
    }
}

impl Serialize for DataSpec {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_prefixed_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildSpec {
    pub name: String,
    pub path: PathBuf,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProgramSpec {
    pub name: String,
    pub id: String,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub path: Option<PathBuf>,
    #[serde(default)]
    pub sha256: Option<String>,
    /// Named builds of the same program, used by `build-diff`.
    #[serde(default)]
    pub builds: Vec<BuildSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountSpec {
    pub name: String,
    #[serde(default)]
    pub pubkey: Option<String>,
    #[serde(default)]
    pub signer_seed: Option<String>,
    #[serde(default)]
    pub lamports: u64,
    #[serde(default)]
    pub owner: Option<String>,
    #[serde(default)]
    pub executable: bool,
    #[serde(default)]
    pub data: DataSpec,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountMetaSpec {
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default)]
    pub pubkey: Option<String>,
    #[serde(default)]
    pub is_signer: bool,
    #[serde(default)]
    pub is_writable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepSpec {
    pub program: String,
    #[serde(default)]
    pub accounts: Vec<AccountMetaSpec>,
    #[serde(default)]
    pub data: DataSpec,
    /// Set the Clock sysvar to this slot before the step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock_slot: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expectations {
    #[serde(default)]
    pub max_compute_units: Option<u64>,
    #[serde(default)]
    pub cu_tolerance: Option<u64>,
    #[serde(default)]
    pub ignore_logs: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub schema_version: u32,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub payer: Option<String>,
    #[serde(default)]
    pub programs: Vec<ProgramSpec>,
    #[serde(default)]
    pub accounts: Vec<AccountSpec>,
    pub steps: Vec<StepSpec>,
    #[serde(default)]
    pub expect: Expectations,
}

#[derive(Debug, Clone)]
pub struct ResolvedBuild {
    pub name: String,
    pub path: PathBuf,
    pub sha256: String,
}

#[derive(Debug, Clone)]
pub struct ResolvedProgram {
    pub name: String,
    pub id: Address,
    pub builtin: bool,
    pub bytes: Option<Vec<u8>>,
    pub path: Option<PathBuf>,
    pub sha256: Option<String>,
    pub builds: Vec<ResolvedBuild>,
}

#[derive(Debug, Clone)]
pub struct ResolvedAccount {
    pub name: String,
    pub pubkey: Address,
    pub keypair: Option<Arc<Keypair>>,
    pub lamports: u64,
    pub owner: Address,
    pub executable: bool,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAccountMeta {
    pub pubkey: Address,
    pub is_signer: bool,
    pub is_writable: bool,
}

#[derive(Debug, Clone)]
pub struct ResolvedStep {
    pub program_id: Address,
    pub accounts: Vec<ResolvedAccountMeta>,
    pub data: Vec<u8>,
    pub clock_slot: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct WatchedAccount {
    pub name: String,
    pub pubkey: Address,
}

#[derive(Debug, Clone)]
pub struct Fixture {
    pub case_name: String,
    pub case_hash: String,
    pub payer: Address,
    pub payer_keypair: Option<Arc<Keypair>>,
    pub programs: Vec<ResolvedProgram>,
    pub accounts: Vec<ResolvedAccount>,
    pub steps: Vec<ResolvedStep>,
    pub watch: Vec<WatchedAccount>,
    pub expectations: Expectations,
    pub source: Option<PathBuf>,
}

impl Fixture {
    /// Every named build across the programs in this fixture.
    pub fn build_names(&self) -> Vec<String> {
        let mut names = BTreeSet::new();
        for program in &self.programs {
            for build in &program.builds {
                names.insert(build.name.clone());
            }
        }
        names.into_iter().collect()
    }

    /// Return a copy of the fixture with every program loaded from the named
    /// build. The case hash and account/step definitions stay the same.
    pub fn select_build(&self, name: &str) -> Result<Self, CaseError> {
        let mut selected = self.clone();
        let mut found = false;
        for program in &mut selected.programs {
            if program.builds.is_empty() {
                continue;
            }
            let build = program
                .builds
                .iter()
                .find(|build| build.name == name)
                .ok_or_else(|| {
                    CaseError::Invalid(format!(
                        "program {:?} has no build {name:?}; available: {}",
                        program.name,
                        program
                            .builds
                            .iter()
                            .map(|build| build.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))
                })?
                .clone();
            let bytes = fs::read(&build.path).map_err(|source| CaseError::Io {
                path: build.path.clone(),
                source,
            })?;
            let digest = sha256_hex(&bytes);
            if !digest.eq_ignore_ascii_case(&build.sha256) {
                return Err(CaseError::Invalid(format!(
                    "program {:?} build {name:?} sha256 mismatch: expected {}, got {digest}",
                    program.name, build.sha256
                )));
            }
            program.bytes = Some(bytes);
            program.path = Some(build.path);
            program.sha256 = Some(build.sha256);
            found = true;
        }
        if !found {
            return Err(CaseError::Invalid(format!("case has no build {name:?}")));
        }
        Ok(selected)
    }
}

#[derive(Debug, Error)]
pub enum CaseError {
    #[error("failed to read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse {path}: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
    #[error("{0}")]
    Invalid(String),
}

fn validate_digest(digest: &str, program: &str) -> Result<(), CaseError> {
    if digest.len() != 64 || !digest.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(CaseError::Invalid(format!(
            "program {:?} sha256 must be 64 hex characters",
            program
        )));
    }
    Ok(())
}

impl Case {
    pub fn load(path: impl AsRef<Path>) -> Result<Self, CaseError> {
        let path = path.as_ref();
        let raw = fs::read_to_string(path).map_err(|source| CaseError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let case: Case = toml::from_str(&raw).map_err(|source| CaseError::Parse {
            path: path.to_path_buf(),
            source,
        })?;
        case.validate()?;
        Ok(case)
    }

    pub fn from_toml_str(raw: &str) -> Result<Self, CaseError> {
        let case: Case = toml::from_str(raw).map_err(|source| CaseError::Parse {
            path: PathBuf::from("<memory>"),
            source,
        })?;
        case.validate()?;
        Ok(case)
    }

    pub fn validate(&self) -> Result<(), CaseError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(CaseError::Invalid(format!(
                "schema_version must be {SCHEMA_VERSION}, got {}",
                self.schema_version
            )));
        }
        if self.name.trim().is_empty() {
            return Err(CaseError::Invalid("name must not be empty".to_string()));
        }
        if self.steps.is_empty() {
            return Err(CaseError::Invalid(
                "a case must contain at least one step".to_string(),
            ));
        }

        let mut program_names = BTreeSet::new();
        let mut program_ids = BTreeMap::new();
        for program in &self.programs {
            if !program_names.insert(program.name.clone()) {
                return Err(CaseError::Invalid(format!(
                    "duplicate program name {:?}",
                    program.name
                )));
            }
            let id = parse_address(&program.id, "program.id")?;
            if program_ids.insert(program.name.clone(), id).is_some() {
                return Err(CaseError::Invalid(format!(
                    "duplicate program name {:?}",
                    program.name
                )));
            }
            if program.builtin && (!program.builds.is_empty() || program.path.is_some()) {
                return Err(CaseError::Invalid(format!(
                    "program {:?} is builtin and must not have a path or builds",
                    program.name
                )));
            }
            if program.builtin {
                if let Some(digest) = &program.sha256 {
                    validate_digest(digest, &program.name)?;
                }
            } else if program.builds.is_empty() {
                if program.path.is_none() {
                    return Err(CaseError::Invalid(format!(
                        "program {:?} is not builtin and needs a path or builds",
                        program.name
                    )));
                }
                if program.sha256.is_none() {
                    return Err(CaseError::Invalid(format!(
                        "program {:?} is not builtin and needs a sha256 digest",
                        program.name
                    )));
                }
                if let Some(digest) = &program.sha256 {
                    validate_digest(digest, &program.name)?;
                }
            } else {
                if program.path.is_some() || program.sha256.is_some() {
                    return Err(CaseError::Invalid(format!(
                        "program {:?} must not mix path or sha256 with builds",
                        program.name
                    )));
                }
                let mut build_names = BTreeSet::new();
                for build in &program.builds {
                    if build.name.trim().is_empty() {
                        return Err(CaseError::Invalid(format!(
                            "program {:?} has a build with an empty name",
                            program.name
                        )));
                    }
                    if !build_names.insert(build.name.clone()) {
                        return Err(CaseError::Invalid(format!(
                            "program {:?} has duplicate build {:?}",
                            program.name, build.name
                        )));
                    }
                    validate_digest(&build.sha256, &program.name)?;
                }
            }
        }

        let mut account_names = BTreeSet::new();
        for account in &self.accounts {
            if !account_names.insert(account.name.clone()) {
                return Err(CaseError::Invalid(format!(
                    "duplicate account name {:?}",
                    account.name
                )));
            }
            match (&account.pubkey, &account.signer_seed) {
                (Some(pubkey), None) => {
                    parse_address(pubkey, &format!("account {:?} pubkey", account.name))?;
                }
                (None, Some(seed)) => {
                    if seed.is_empty() {
                        return Err(CaseError::Invalid(format!(
                            "account {:?} has an empty signer_seed",
                            account.name
                        )));
                    }
                }
                (Some(pubkey), Some(seed)) => {
                    let declared =
                        parse_address(pubkey, &format!("account {:?} pubkey", account.name))?;
                    let derived = derive_keypair(seed).pubkey();
                    if declared != derived {
                        return Err(CaseError::Invalid(format!(
                            "account {:?} pubkey does not match signer_seed",
                            account.name
                        )));
                    }
                }
                (None, None) => {
                    return Err(CaseError::Invalid(format!(
                        "account {:?} needs either pubkey or signer_seed",
                        account.name
                    )));
                }
            }
            if let Some(owner) = &account.owner {
                parse_address(owner, &format!("account {:?} owner", account.name))?;
            }
        }

        let account_index: BTreeMap<&str, &AccountSpec> = self
            .accounts
            .iter()
            .map(|account| (account.name.as_str(), account))
            .collect();

        for (index, step) in self.steps.iter().enumerate() {
            if !program_names.contains(&step.program) {
                return Err(CaseError::Invalid(format!(
                    "step {index} references unknown program {:?}",
                    step.program
                )));
            }
            for meta in &step.accounts {
                match (&meta.account, &meta.pubkey) {
                    (Some(name), None) => {
                        if !account_index.contains_key(name.as_str()) {
                            return Err(CaseError::Invalid(format!(
                                "step {index} references unknown account {name:?}"
                            )));
                        }
                    }
                    (None, Some(pubkey)) => {
                        parse_address(pubkey, &format!("step {index} account"))?;
                    }
                    (Some(_), Some(_)) => {
                        return Err(CaseError::Invalid(format!(
                            "step {index} account meta must not use both account and pubkey"
                        )));
                    }
                    (None, None) => {
                        return Err(CaseError::Invalid(format!(
                            "step {index} account meta needs account or pubkey"
                        )));
                    }
                }
            }
        }

        if let Some(payer) = &self.payer {
            if !account_index.contains_key(payer.as_str()) {
                return Err(CaseError::Invalid(format!(
                    "payer {payer:?} is not a declared account"
                )));
            }
        }

        Ok(())
    }

    /// Resolve names, derive keypairs, load program bytes, and build the watch set.
    pub fn prepare(&self, base_dir: impl AsRef<Path>) -> Result<Fixture, CaseError> {
        self.validate()?;
        let base_dir = base_dir.as_ref();

        let mut programs = Vec::with_capacity(self.programs.len());
        for program in &self.programs {
            let id = parse_address(&program.id, "program.id")?;
            let (bytes, path, sha256, builds) = if program.builtin {
                (
                    None,
                    None,
                    program.sha256.as_ref().map(|s| s.to_lowercase()),
                    Vec::new(),
                )
            } else if !program.builds.is_empty() {
                let mut resolved_builds = Vec::with_capacity(program.builds.len());
                for build in &program.builds {
                    let resolved = resolve_path(base_dir, &build.path);
                    let build_path =
                        fs::canonicalize(&resolved).map_err(|source| CaseError::Io {
                            path: resolved,
                            source,
                        })?;
                    let build_bytes = fs::read(&build_path).map_err(|source| CaseError::Io {
                        path: build_path.clone(),
                        source,
                    })?;
                    let digest = sha256_hex(&build_bytes);
                    if !digest.eq_ignore_ascii_case(&build.sha256) {
                        return Err(CaseError::Invalid(format!(
                            "program {:?} build {:?} sha256 mismatch: expected {}, got {digest}",
                            program.name, build.name, build.sha256
                        )));
                    }
                    resolved_builds.push(ResolvedBuild {
                        name: build.name.clone(),
                        path: build_path,
                        sha256: digest,
                    });
                }
                let first = resolved_builds
                    .first()
                    .ok_or_else(|| {
                        CaseError::Invalid(format!(
                            "program {:?} has no builds to select",
                            program.name
                        ))
                    })?
                    .clone();
                let bytes = fs::read(&first.path).map_err(|source| CaseError::Io {
                    path: first.path.clone(),
                    source,
                })?;
                (
                    Some(bytes),
                    Some(first.path.clone()),
                    Some(first.sha256.clone()),
                    resolved_builds,
                )
            } else {
                let relative = program.path.as_ref().ok_or_else(|| {
                    CaseError::Invalid(format!("program {:?} needs a path", program.name))
                })?;
                let resolved = resolve_path(base_dir, relative);
                let path = fs::canonicalize(&resolved).map_err(|source| CaseError::Io {
                    path: resolved,
                    source,
                })?;
                let bytes = fs::read(&path).map_err(|source| CaseError::Io {
                    path: path.clone(),
                    source,
                })?;
                let digest = sha256_hex(&bytes);
                if let Some(expected) = &program.sha256 {
                    if !digest.eq_ignore_ascii_case(expected) {
                        return Err(CaseError::Invalid(format!(
                            "program {:?} sha256 mismatch: expected {expected}, got {digest}",
                            program.name
                        )));
                    }
                }
                let build = ResolvedBuild {
                    name: "default".to_string(),
                    path: path.clone(),
                    sha256: digest.clone(),
                };
                (Some(bytes), Some(path), Some(digest), vec![build])
            };
            programs.push(ResolvedProgram {
                name: program.name.clone(),
                id,
                builtin: program.builtin,
                bytes,
                path,
                sha256,
                builds,
            });
        }

        let mut accounts = Vec::with_capacity(self.accounts.len());
        for account in &self.accounts {
            let (pubkey, keypair) = match (&account.pubkey, &account.signer_seed) {
                (Some(pubkey), None) => (
                    parse_address(pubkey, &format!("account {:?} pubkey", account.name))?,
                    None,
                ),
                (None, Some(seed)) => {
                    let keypair = derive_keypair(seed);
                    (keypair.pubkey(), Some(Arc::new(keypair)))
                }
                (Some(pubkey), Some(seed)) => {
                    let declared =
                        parse_address(pubkey, &format!("account {:?} pubkey", account.name))?;
                    let keypair = derive_keypair(seed);
                    if keypair.pubkey() != declared {
                        return Err(CaseError::Invalid(format!(
                            "account {:?} pubkey does not match signer_seed",
                            account.name
                        )));
                    }
                    (declared, Some(Arc::new(keypair)))
                }
                _ => {
                    return Err(CaseError::Invalid(format!(
                        "account {:?} must declare pubkey or signer_seed",
                        account.name
                    )));
                }
            };
            let owner = match &account.owner {
                Some(owner) => parse_address(owner, &format!("account {:?} owner", account.name))?,
                None => system_program::id(),
            };
            accounts.push(ResolvedAccount {
                name: account.name.clone(),
                pubkey,
                keypair,
                lamports: account.lamports,
                owner,
                executable: account.executable,
                data: account.data.0.clone(),
            });
        }

        let account_by_name: BTreeMap<&str, &ResolvedAccount> = accounts
            .iter()
            .map(|account| (account.name.as_str(), account))
            .collect();

        let payer_name = self
            .payer
            .clone()
            .or_else(|| {
                self.accounts
                    .iter()
                    .find(|account| account.signer_seed.is_some())
                    .map(|account| account.name.clone())
            })
            .ok_or_else(|| {
                CaseError::Invalid(
                    "case needs a payer or at least one account with signer_seed".to_string(),
                )
            })?;
        let payer_account = account_by_name.get(payer_name.as_str()).ok_or_else(|| {
            CaseError::Invalid(format!("payer {payer_name:?} is not a declared account"))
        })?;
        let payer_keypair = payer_account.keypair.clone().ok_or_else(|| {
            CaseError::Invalid(format!(
                "payer {payer_name:?} must use signer_seed so it can sign transactions"
            ))
        })?;

        let mut watch: BTreeMap<String, Address> = BTreeMap::new();
        for account in &accounts {
            watch.insert(account.name.clone(), account.pubkey);
        }

        let program_by_name: BTreeMap<&str, &ResolvedProgram> = programs
            .iter()
            .map(|program| (program.name.as_str(), program))
            .collect();

        let mut steps = Vec::with_capacity(self.steps.len());
        for (index, step) in self.steps.iter().enumerate() {
            let program = program_by_name.get(step.program.as_str()).ok_or_else(|| {
                CaseError::Invalid(format!(
                    "step {index} references unknown program {:?}",
                    step.program
                ))
            })?;

            let mut metas = Vec::with_capacity(step.accounts.len());
            for meta in &step.accounts {
                let (pubkey, keypair) = match (&meta.account, &meta.pubkey) {
                    (Some(name), None) => {
                        let account = account_by_name.get(name.as_str()).ok_or_else(|| {
                            CaseError::Invalid(format!(
                                "step {index} references unknown account {name:?}"
                            ))
                        })?;
                        (account.pubkey, account.keypair.clone())
                    }
                    (None, Some(raw)) => {
                        (parse_address(raw, &format!("step {index} account"))?, None)
                    }
                    _ => {
                        return Err(CaseError::Invalid(format!(
                            "step {index} account meta must use exactly one of account or pubkey"
                        )));
                    }
                };
                if meta.is_signer && keypair.is_none() {
                    return Err(CaseError::Invalid(format!(
                        "step {index} marks account {pubkey} as a signer but no signer_seed is available"
                    )));
                }
                // A literal pubkey can repeat an account that is already watched
                // under its declared name. Watch each address once.
                if !watch.values().any(|watched| *watched == pubkey) {
                    watch.insert(format!("@{pubkey}"), pubkey);
                }
                metas.push(ResolvedAccountMeta {
                    pubkey,
                    is_signer: meta.is_signer,
                    is_writable: meta.is_writable,
                });
            }

            // A Solana message holds each account once, so every mention of an
            // account gets the strongest flags that any mention asked for. An
            // instruction-level backend never builds that message, so resolve the
            // flags here. Otherwise it would run with different privileges.
            let mut flags: BTreeMap<Address, (bool, bool)> = BTreeMap::new();
            for meta in &metas {
                let (is_signer, is_writable) = flags.entry(meta.pubkey).or_default();
                *is_signer |= meta.is_signer;
                *is_writable |= meta.is_writable;
            }
            for meta in &mut metas {
                if let Some(&(is_signer, is_writable)) = flags.get(&meta.pubkey) {
                    meta.is_signer = is_signer;
                    meta.is_writable = is_writable;
                }
            }

            steps.push(ResolvedStep {
                program_id: program.id,
                accounts: metas,
                data: step.data.0.clone(),
                clock_slot: step.clock_slot,
            });
        }

        let watch = watch
            .into_iter()
            .filter(|(_, pubkey)| !programs.iter().any(|program| program.id == *pubkey))
            .map(|(name, pubkey)| WatchedAccount { name, pubkey })
            .collect();

        let case_hash = case_hash(self)?;

        Ok(Fixture {
            case_name: self.name.clone(),
            case_hash,
            payer: payer_account.pubkey,
            payer_keypair: Some(payer_keypair),
            programs,
            accounts,
            steps,
            watch,
            expectations: self.expect.clone(),
            source: None,
        })
    }

    /// Canonical JSON used for hashing and protocol messages.
    pub fn to_canonical_json(&self) -> Result<Vec<u8>, CaseError> {
        serde_json::to_vec(self)
            .map_err(|e| CaseError::Invalid(format!("failed to serialize case: {e}")))
    }
}

pub fn derive_keypair(seed: &str) -> Keypair {
    let mut hasher = Sha256::new();
    hasher.update(b"solean/v1/signer/");
    hasher.update(seed.as_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0u8; 32];
    bytes.copy_from_slice(&digest);
    Keypair::new_from_array(bytes)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub fn parse_address(value: &str, field: &str) -> Result<Address, CaseError> {
    Address::from_str(value)
        .map_err(|e| CaseError::Invalid(format!("{field}: invalid base58 address {value:?}: {e}")))
}

fn resolve_path(base_dir: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base_dir.join(path)
    }
}

fn case_hash(case: &Case) -> Result<String, CaseError> {
    Ok(sha256_hex(&case.to_canonical_json()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYSTEM: &str = "11111111111111111111111111111111";

    fn minimal(accounts: &str, steps: &str) -> String {
        format!(
            r#"
schema_version = 1
name = "test/case"
payer = "payer"

[[programs]]
name = "system"
id = "{SYSTEM}"
builtin = true

{accounts}
{steps}
"#
        )
    }

    #[test]
    fn data_spec_accepts_all_prefixes() {
        assert_eq!(DataSpec::parse("").unwrap().0, Vec::<u8>::new());
        assert_eq!(DataSpec::parse("hex:00ff").unwrap().0, vec![0, 255]);
        assert_eq!(DataSpec::parse("base64:AAE=").unwrap().0, vec![0, 1]);
        assert_eq!(DataSpec::parse("utf8:hi").unwrap().0, b"hi".to_vec());
        assert!(DataSpec::parse("00ff").is_err());
    }

    #[test]
    fn keypair_derivation_is_stable() {
        let a = derive_keypair("payer-1");
        let b = derive_keypair("payer-1");
        let c = derive_keypair("payer-2");
        assert_eq!(a.pubkey(), b.pubkey());
        assert_ne!(a.pubkey(), c.pubkey());
    }

    #[test]
    fn parses_a_minimal_case() {
        let raw = minimal(
            r#"
[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000
"#,
            r#"
[[steps]]
program = "system"
"#,
        );
        let case = Case::from_toml_str(&raw).unwrap();
        assert_eq!(case.name, "test/case");
        let fixture = case.prepare(".").unwrap();
        assert_eq!(fixture.steps.len(), 1);
        assert_eq!(fixture.payer, derive_keypair("payer").pubkey());
        assert!(fixture.payer_keypair.is_some());
    }

    #[test]
    fn rejects_duplicate_account_names() {
        let raw = minimal(
            r#"
[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000

[[accounts]]
name = "payer"
signer_seed = "other"
lamports = 1
"#,
            r#"
[[steps]]
program = "system"
"#,
        );
        let error = Case::from_toml_str(&raw).unwrap_err().to_string();
        assert!(error.contains("duplicate account name"));
    }

    #[test]
    fn rejects_unknown_program() {
        let raw = minimal(
            r#"
[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000
"#,
            r#"
[[steps]]
program = "missing"
"#,
        );
        let error = Case::from_toml_str(&raw).unwrap_err().to_string();
        assert!(error.contains("unknown program"));
    }

    #[test]
    fn verifies_a_pinned_program_hash() {
        let dir = tempfile::tempdir().unwrap();
        let program_path = dir.path().join("fixture.so");
        fs::write(&program_path, b"not really an elf").unwrap();
        let digest = sha256_hex(b"not really an elf");
        let raw = format!(
            r#"
schema_version = 1
name = "hash/ok"
payer = "payer"

[[programs]]
name = "fixture"
id = "{SYSTEM}"
path = "fixture.so"
sha256 = "{digest}"

[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000

[[steps]]
program = "fixture"
"#
        );
        let case = Case::from_toml_str(&raw).unwrap();
        let fixture = case.prepare(dir.path()).unwrap();
        assert_eq!(
            fixture.programs[0].bytes.as_deref(),
            Some(&b"not really an elf"[..])
        );
    }

    #[test]
    fn rejects_a_program_hash_mismatch() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("fixture.so"), b"not really an elf").unwrap();
        let raw = format!(
            r#"
schema_version = 1
name = "hash/bad"
payer = "payer"

[[programs]]
name = "fixture"
id = "{SYSTEM}"
path = "fixture.so"
sha256 = "{}"

[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000

[[steps]]
program = "fixture"
"#,
            "0".repeat(64)
        );
        let case = Case::from_toml_str(&raw).unwrap();
        let error = case.prepare(dir.path()).unwrap_err().to_string();
        assert!(error.contains("sha256 mismatch"));
    }

    #[test]
    fn rejects_an_unpinned_program() {
        let raw = format!(
            r#"
schema_version = 1
name = "hash/missing"
payer = "payer"

[[programs]]
name = "fixture"
id = "{SYSTEM}"
path = "fixture.so"

[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000

[[steps]]
program = "fixture"
"#
        );
        let error = Case::from_toml_str(&raw).unwrap_err().to_string();
        assert!(error.contains("needs a sha256"));
    }

    #[test]
    fn parses_a_per_step_clock_slot() {
        let raw = minimal(
            r#"
[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000
"#,
            r#"
[[steps]]
program = "system"
clock_slot = 1_000
"#,
        );
        let case = Case::from_toml_str(&raw).unwrap();
        let fixture = case.prepare(".").unwrap();
        assert_eq!(fixture.steps[0].clock_slot, Some(1_000));
    }

    #[test]
    fn selects_named_builds() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("v0.so"), b"build v0").unwrap();
        fs::write(dir.path().join("v3.so"), b"build v3").unwrap();
        let raw = format!(
            r#"
schema_version = 1
name = "build/select"
payer = "payer"

[[programs]]
name = "fixture"
id = "{SYSTEM}"

[[programs.builds]]
name = "v0"
path = "v0.so"
sha256 = "{}"

[[programs.builds]]
name = "v3"
path = "v3.so"
sha256 = "{}"

[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000

[[steps]]
program = "fixture"
"#,
            sha256_hex(b"build v0"),
            sha256_hex(b"build v3")
        );
        let case = Case::from_toml_str(&raw).unwrap();
        let fixture = case.prepare(dir.path()).unwrap();
        assert_eq!(fixture.build_names(), vec!["v0", "v3"]);
        assert_eq!(fixture.programs[0].bytes.as_deref(), Some(&b"build v0"[..]));
        let selected = fixture.select_build("v3").unwrap();
        assert_eq!(
            selected.programs[0].bytes.as_deref(),
            Some(&b"build v3"[..])
        );
        assert!(fixture.select_build("v2").is_err());
    }

    #[test]
    fn rejects_mixing_a_path_with_named_builds() {
        let raw = format!(
            r#"
schema_version = 1
name = "build/mixed"
payer = "payer"

[[programs]]
name = "fixture"
id = "{SYSTEM}"
path = "v0.so"
sha256 = "{}"

[[programs.builds]]
name = "v0"
path = "v0.so"
sha256 = "{}"

[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000

[[steps]]
program = "fixture"
"#,
            "0".repeat(64),
            "0".repeat(64)
        );
        let error = Case::from_toml_str(&raw).unwrap_err().to_string();
        assert!(error.contains("must not mix"));
    }

    #[test]
    fn rejects_unknown_fields() {
        let raw = minimal(
            r#"
[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 1
mystery = true
"#,
            r#"
[[steps]]
program = "system"
"#,
        );
        assert!(Case::from_toml_str(&raw).is_err());
    }

    #[test]
    fn rejects_signer_without_seed() {
        let raw = minimal(
            r#"
[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000

[[accounts]]
name = "watcher"
pubkey = "9xQeWvG816bUx9EPfN7i9qE7f9x9Zk9x9Zk9x9Zk9x9Z"
lamports = 1
"#,
            r#"
[[steps]]
program = "system"

[[steps.accounts]]
account = "watcher"
is_signer = true
is_writable = true
"#,
        );
        let case = Case::from_toml_str(&raw).unwrap();
        let error = case.prepare(".").unwrap_err().to_string();
        assert!(error.contains("no signer_seed"));
    }

    #[test]
    fn repeated_step_accounts_keep_their_order_and_share_flags() {
        let payer = derive_keypair("payer").pubkey();
        let raw = minimal(
            r#"
[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000

[[accounts]]
name = "state"
pubkey = "9xQeWvG816bUx9EPfN7i9qE7f9x9Zk9x9Zk9x9Zk9x9Z"
lamports = 1
"#,
            &format!(
                r#"
[[steps]]
program = "system"

[[steps.accounts]]
account = "state"

[[steps.accounts]]
account = "payer"
is_signer = true

[[steps.accounts]]
account = "state"
is_writable = true

[[steps.accounts]]
pubkey = "{payer}"
is_writable = true

[[steps.accounts]]
pubkey = "{SYSTEM}"

[[steps.accounts]]
pubkey = "{SYSTEM}"
"#
            ),
        );
        let fixture = Case::from_toml_str(&raw).unwrap().prepare(".").unwrap();
        let state = parse_address("9xQeWvG816bUx9EPfN7i9qE7f9x9Zk9x9Zk9x9Zk9x9Z", "state").unwrap();
        let system = parse_address(SYSTEM, "system").unwrap();
        let metas: Vec<_> = fixture.steps[0]
            .accounts
            .iter()
            .map(|meta| (meta.pubkey, meta.is_signer, meta.is_writable))
            .collect();
        assert_eq!(
            metas,
            [
                (state, false, true),
                (payer, true, true),
                (state, false, true),
                (payer, true, true),
                (system, false, false),
                (system, false, false),
            ]
        );
    }

    #[test]
    fn an_account_named_and_repeated_by_pubkey_is_watched_once() {
        let payer = derive_keypair("payer").pubkey();
        let raw = minimal(
            r#"
[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000
"#,
            &format!(
                r#"
[[steps]]
program = "system"

[[steps.accounts]]
account = "payer"
is_signer = true

[[steps.accounts]]
pubkey = "{payer}"
"#
            ),
        );
        let fixture = Case::from_toml_str(&raw).unwrap().prepare(".").unwrap();
        let watched: Vec<_> = fixture.watch.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(watched, ["payer"]);
    }

    #[test]
    fn rejects_wrong_schema_version() {
        let raw = minimal("", "[[steps]]\nprogram = \"system\"\n")
            .replace("schema_version = 1", "schema_version = 2");
        let error = Case::from_toml_str(&raw).unwrap_err().to_string();
        assert!(error.contains("schema_version"));
    }

    #[test]
    fn watch_set_includes_declared_and_literal_accounts() {
        let raw = minimal(
            r#"
[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000
"#,
            r#"
[[steps]]
program = "system"

[[steps.accounts]]
account = "payer"
is_signer = true
is_writable = true

[[steps.accounts]]
pubkey = "9xQeWvG816bUx9EPfN7i9qE7f9x9Zk9x9Zk9x9Zk9x9Z"
is_writable = true
"#,
        );
        let case = Case::from_toml_str(&raw).unwrap();
        let fixture = case.prepare(".").unwrap();
        assert_eq!(fixture.watch.len(), 2);
        assert!(fixture.watch.iter().any(|w| w.name == "payer"));
        assert!(fixture.watch.iter().any(|w| w.name.starts_with("@")));
    }

    #[test]
    fn watch_set_excludes_program_accounts() {
        let raw = minimal(
            r#"
[[accounts]]
name = "payer"
signer_seed = "payer"
lamports = 10_000_000_000
"#,
            r#"
[[steps]]
program = "system"

[[steps.accounts]]
account = "payer"
is_signer = true
is_writable = true

[[steps.accounts]]
pubkey = "11111111111111111111111111111111"
is_writable = false
"#,
        );
        let case = Case::from_toml_str(&raw).unwrap();
        let fixture = case.prepare(".").unwrap();
        assert_eq!(fixture.watch.len(), 1);
        assert_eq!(fixture.watch[0].name, "payer");
    }
}
