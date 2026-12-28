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
            "--candidate-name",
            "leanclient",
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
        .stdout(predicate::str::contains("candidate: leanclient"))
        .stdout(predicate::str::contains("[outcome]"))
        .stdout(predicate::str::contains("custom(6001)"));
}

#[test]
fn build_diff_compares_v0_and_v3() {
    solean()
        .args([
            "build-diff",
            "--case",
            "build-diff/counter-v0-v3.toml",
            "--baseline-build",
            "v0",
            "--candidate-build",
            "v3",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("baseline build: v0"))
        .stdout(predicate::str::contains("candidate build: v3"))
        .stdout(predicate::str::contains("4 tolerated delta(s)"));
}

#[test]
fn anchor_vault_build_diff_compares_v0_and_v3() {
    solean()
        .args([
            "build-diff",
            "--case",
            "build-diff/anchor-vault-v0-v3.toml",
            "--baseline-build",
            "v0",
            "--candidate-build",
            "v3",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("baseline build: v0"))
        .stdout(predicate::str::contains("candidate build: v3"))
        .stdout(predicate::str::contains("3 tolerated delta(s)"));
}

#[test]
fn an_anchor_build_diff_accepts_repeated_program_accounts() {
    // Anchor marks every empty optional account with the program's own ID, so a
    // step with two of them lists that ID twice.
    let program = "7Ygt9ghxooFNu4aH8TbsNpvXVTZUxQx45Dm6dvYQHKYJ";
    let meta = format!("[[steps.accounts]]\npubkey = \"{program}\"\n\n");
    let root = env!("CARGO_MANIFEST_DIR");
    let case = fs::read_to_string("build-diff/anchor-vault-v0-v3.toml")
        .unwrap()
        .replace("../programs", &format!("{root}/programs"))
        .replace("[expect]", &format!("{meta}{meta}[expect]"));
    assert_eq!(case.matches(&meta).count(), 2);

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("repeated.toml");
    fs::write(&path, case).unwrap();
    solean()
        .args(["build-diff", "--case", path.to_str().unwrap()])
        .args(["--baseline-build", "v0", "--candidate-build", "v3"])
        .assert()
        .success()
        .stdout(predicate::str::contains("steps: 3 executed, 3 compared"))
        .stdout(predicate::str::contains("verdict: PASS"));
}

#[test]
fn build_diff_rejects_an_unknown_build() {
    solean()
        .args([
            "build-diff",
            "--case",
            "build-diff/counter-v0-v3.toml",
            "--baseline-build",
            "v0",
            "--candidate-build",
            "v9",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("no build"));
}

#[test]
fn inspect_prints_the_process_request() {
    solean()
        .args(["inspect", "--case", "cases/qedsvm/lean-counter.toml"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"schema_version\": 1"))
        .stdout(predicate::str::contains(
            "\"case_name\": \"lean/counter/transitions\"",
        ))
        .stdout(predicate::str::contains("\"program_id\":"));
}

#[test]
fn a_corpus_run_summarizes_every_case() {
    let dir = tempfile::tempdir().unwrap();
    let summary = dir.path().join("summary.json");
    solean()
        .args([
            "corpus",
            "--dir",
            "cases",
            "--baseline",
            "litesvm",
            "--candidate",
            "litesvm",
            "--summary",
            summary.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("summary:"))
        .stdout(predicate::str::contains("0 failed"))
        .stdout(predicate::str::contains("0 errors"));

    let json = fs::read_to_string(summary).unwrap();
    assert!(json.contains("\"failed\": 0"));
    assert!(json.contains("\"passed\": 34"));
}

#[test]
fn a_corpus_run_writes_an_html_dashboard() {
    let dir = tempfile::tempdir().unwrap();
    let html = dir.path().join("dashboard.html");
    solean()
        .args([
            "corpus",
            "--dir",
            "cases/qedsvm",
            "--baseline",
            "litesvm",
            "--candidate",
            "litesvm",
            "--html",
            html.to_str().unwrap(),
        ])
        .assert()
        .success();

    let page = fs::read_to_string(html).unwrap();
    assert!(page.contains("<title>solean corpus dashboard</title>"));
    assert!(page.contains("passed"));
    assert!(page.contains("lean/counter/transitions"));
}

#[test]
fn a_corpus_run_returns_one_when_a_case_diverges() {
    solean()
        .args([
            "corpus",
            "--dir",
            "cases",
            "--baseline",
            "litesvm",
            "--candidate",
            "perturb:lamports",
        ])
        .assert()
        .code(1)
        .stdout(predicate::str::contains("failed"));
}

#[test]
fn a_corpus_run_returns_two_when_a_case_is_broken() {
    let dir = tempfile::tempdir().unwrap();
    fs::copy("cases/system-transfer.toml", dir.path().join("valid.toml")).unwrap();
    fs::write(
        dir.path().join("broken.toml"),
        "schema_version = 1\nname = \"\"\nsteps = []\n",
    )
    .unwrap();
    solean()
        .args([
            "corpus",
            "--dir",
            dir.path().to_str().unwrap(),
            "--baseline",
            "litesvm",
            "--candidate",
            "litesvm",
        ])
        .assert()
        .code(2)
        .stdout(predicate::str::contains("errors"));
}

#[test]
fn a_custom_sbpf_program_agrees_with_itself() {
    solean()
        .args([
            "run",
            "--case",
            "cases/counter-increment.toml",
            "--baseline",
            "litesvm",
            "--candidate",
            "litesvm",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("steps: 4 executed"))
        .stdout(predicate::str::contains("verdict: PASS"));
}

#[test]
fn new_lean_examples_agree_with_agave() {
    for case in [
        "cases/qedsvm/lean-noop.toml",
        "cases/qedsvm/lean-vault.toml",
        "cases/qedsvm/lean-hashcheck.toml",
    ] {
        solean()
            .args([
                "run",
                "--case",
                case,
                "--baseline",
                "litesvm",
                "--candidate",
                "litesvm",
            ])
            .assert()
            .success()
            .stdout(predicate::str::contains("verdict: PASS"));
    }
}

#[test]
fn percolator_init_dex_agrees_with_agave() {
    solean()
        .args([
            "run",
            "--case",
            "cases/percolator-init-dex.toml",
            "--baseline",
            "litesvm",
            "--candidate",
            "litesvm",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("steps: 1 executed"))
        .stdout(predicate::str::contains("verdict: PASS"));
}

#[test]
fn a_lean_compiled_program_agrees_with_agave() {
    solean()
        .args([
            "run",
            "--case",
            "cases/qedsvm/lean-counter.toml",
            "--baseline",
            "litesvm",
            "--candidate",
            "litesvm",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("steps: 5 executed"))
        .stdout(predicate::str::contains("verdict: PASS"));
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
fn generated_cases_are_reproducible_and_runnable() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();

    for dir in [first.path(), second.path()] {
        solean()
            .args([
                "generate",
                "--seed",
                "42",
                "--count",
                "3",
                "--out",
                dir.to_str().unwrap(),
            ])
            .assert()
            .success()
            .stdout(predicate::str::contains("wrote 3 case(s)"));
    }

    let mut first_files: Vec<_> = fs::read_dir(first.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    let mut second_files: Vec<_> = fs::read_dir(second.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    first_files.sort();
    second_files.sort();
    assert_eq!(first_files.len(), 3);
    for (a, b) in first_files.iter().zip(second_files.iter()) {
        assert_eq!(
            fs::read_to_string(a).unwrap(),
            fs::read_to_string(b).unwrap()
        );
    }

    solean()
        .args([
            "run",
            "--case",
            first_files[0].to_str().unwrap(),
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
fn a_failing_case_can_be_minimized() {
    let dir = tempfile::tempdir().unwrap();
    solean()
        .args([
            "generate",
            "--seed",
            "42",
            "--count",
            "2",
            "--out",
            dir.path().to_str().unwrap(),
        ])
        .assert()
        .success();

    let mut cases: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    cases.sort();
    let minimized = dir.path().join("minimized.toml");

    solean()
        .args([
            "shrink",
            "--case",
            cases[0].to_str().unwrap(),
            "--baseline",
            "litesvm",
            "--candidate",
            "perturb:lamports",
            "--out",
            minimized.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("minimized"))
        .stdout(predicate::str::contains("verdict: FAIL"));

    assert!(minimized.exists());
    solean()
        .args([
            "run",
            "--case",
            minimized.to_str().unwrap(),
            "--baseline",
            "litesvm",
            "--candidate",
            "perturb:lamports",
        ])
        .assert()
        .code(1);
}

#[test]
fn doctor_reports_the_toolchain() {
    solean()
        .arg("doctor")
        .assert()
        .success()
        .stdout(predicate::str::contains("tool"))
        .stdout(predicate::str::contains("cargo"));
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
