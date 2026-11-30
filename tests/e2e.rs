use std::fs;

use assert_cmd::Command;
use predicates::prelude::*;

fn solean() -> Command {
    Command::new(assert_cmd::cargo::cargo_bin!("solean"))
}

#[test]
fn validate_accepts_the_example_case() {
    solean()
        .args(["validate", "--case", "cases/system-transfer.toml"])
        .assert()
        .success()
        .stdout(predicate::str::contains("ok: system/transfer/happy-path"))
        .stdout(predicate::str::contains("watched accounts: 2"));
}

#[test]
fn identical_backends_pass_and_write_a_report() {
    let dir = tempfile::tempdir().unwrap();
    let report = dir.path().join("report.json");
    solean()
        .args([
            "run",
            "--case",
            "cases/system-transfer.toml",
            "--baseline",
            "litesvm",
            "--candidate",
            "litesvm",
            "--report",
            report.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("verdict: PASS"));

    let json = fs::read_to_string(report).unwrap();
    assert!(json.contains("\"passed\": true"));
    assert!(json.contains("\"trust\""));
    assert!(json.contains("system/transfer/happy-path"));
}

#[test]
fn a_perturbed_backend_fails_with_a_classified_divergence() {
    solean()
        .args([
            "run",
            "--case",
            "cases/system-transfer.toml",
            "--baseline",
            "litesvm",
            "--candidate",
            "perturb:lamports",
        ])
        .assert()
        .code(1)
        .stdout(predicate::str::contains("verdict: FAIL"))
        .stdout(predicate::str::contains("[lamports]"))
        .stdout(predicate::str::contains("account payer"));
}

#[test]
fn a_process_backend_is_compared_through_the_protocol() {
    let binary = assert_cmd::cargo::cargo_bin!("solean");
    let candidate = format!("cmd:{}", binary.display());
    solean()
        .args([
            "run",
            "--case",
            "cases/system-transfer.toml",
            "--baseline",
            "litesvm",
            "--candidate",
            &candidate,
            "--candidate-arg",
            "__mock-backend",
            "--candidate-arg",
            "--mode",
            "--candidate-arg",
            "error",
            "--ignore-logs",
            "--ignore-cu",
        ])
        .assert()
        .code(1)
        .stdout(predicate::str::contains("[outcome]"))
        .stdout(predicate::str::contains("custom(6001)"));
}

#[test]
fn failure_modes_are_compared_not_treated_as_errors() {
    solean()
        .args([
            "run",
            "--case",
            "cases/system-transfer-insufficient.toml",
            "--baseline",
            "litesvm",
            "--candidate",
            "litesvm",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("verdict: PASS"));
}

#[test]
fn malformed_cases_exit_with_an_error_code() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.toml");
    fs::write(&path, "schema_version = 1\nname = \"\"\nsteps = []\n").unwrap();
    solean()
        .args(["validate", "--case", path.to_str().unwrap()])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("error:"));
}

#[test]
fn json_output_is_machine_readable() {
    solean()
        .args([
            "run",
            "--case",
            "cases/system-transfer.toml",
            "--baseline",
            "litesvm",
            "--candidate",
            "litesvm",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"schema_version\": 1"));
}
