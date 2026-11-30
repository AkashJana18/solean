//! Independent differential conformance for Lean-on-Solana artifacts.
//!
//! `solean` runs the same scenario on two SVM implementations and reports
//! behavioral divergences. See `SPEC.md` for the contract.

pub mod backend;
pub mod backends;
pub mod case;
pub mod compare;
pub mod corpus;
pub mod doctor;
pub mod generate;
pub mod report;
pub mod runner;
pub mod shrink;

/// The JSON and TOML schema version understood by this build.
pub const SCHEMA_VERSION: u32 = 1;

/// The crate version, used in reports and `doctor`.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
