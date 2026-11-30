use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use solean::backend::Backend;
use solean::backends::cmd::{mock_response, CmdBackend, CmdRequest, MockMode};
use solean::backends::litesvm::LiteSvmBackend;
use solean::backends::perturb::{PerturbBackend, PerturbMode};
use solean::case::Case;
use solean::compare::CompareConfig;
use solean::runner::run;

#[derive(Debug, Parser)]
#[command(
    name = "solean",
    version,
    about = "Independent differential conformance for Lean-on-Solana artifacts",
    long_about = None
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Execute a case on a baseline and a candidate backend.
    Run(RunArgs),
    /// Parse and resolve a case without executing it.
    Validate(ValidateArgs),
    /// Read a backend-protocol request and write a synthetic response.
    #[command(name = "__mock-backend", hide = true)]
    MockBackend(MockArgs),
}

#[derive(Debug, clap::Args)]
struct RunArgs {
    /// Path to the case TOML.
    #[arg(long)]
    case: PathBuf,
    /// Baseline backend: litesvm, perturb:<mode>, or cmd:<path>.
    #[arg(long, default_value = "litesvm")]
    baseline: String,
    /// Candidate backend: litesvm, perturb:<mode>, or cmd:<path>.
    #[arg(long)]
    candidate: String,
    /// Extra argument passed to the baseline command, repeatable.
    #[arg(long = "baseline-arg", allow_hyphen_values = true)]
    baseline_args: Vec<String>,
    /// Extra argument passed to the candidate command, repeatable.
    #[arg(long = "candidate-arg", allow_hyphen_values = true)]
    candidate_args: Vec<String>,
    /// Write the JSON report to this path.
    #[arg(long)]
    report: Option<PathBuf>,
    /// Output format on stdout.
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    format: OutputFormat,
    /// Compute-unit difference treated as acceptable.
    #[arg(long)]
    cu_tolerance: Option<u64>,
    /// Do not compare program logs.
    #[arg(long)]
    ignore_logs: bool,
    /// Do not compare compute units.
    #[arg(long)]
    ignore_cu: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum OutputFormat {
    Human,
    Json,
}

#[derive(Debug, clap::Args)]
struct ValidateArgs {
    /// Path to the case TOML.
    #[arg(long)]
    case: PathBuf,
}

#[derive(Debug, clap::Args)]
struct MockArgs {
    /// pass, lamports, data, cu, error, or drop.
    #[arg(long, default_value = "pass")]
    mode: String,
}

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .with_writer(std::io::stderr)
        .init();

    match dispatch() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::from(2)
        }
    }
}

fn dispatch() -> Result<ExitCode> {
    match Cli::parse().command {
        Command::Run(args) => run_command(args),
        Command::Validate(args) => validate_command(args),
        Command::MockBackend(args) => mock_backend_command(args),
    }
}

fn run_command(args: RunArgs) -> Result<ExitCode> {
    let case = Case::load(&args.case)
        .with_context(|| format!("failed to load case {}", args.case.display()))?;
    let base_dir = args.case.parent().unwrap_or_else(|| Path::new("."));
    let fixture = case
        .prepare(base_dir)
        .with_context(|| format!("failed to prepare case {}", args.case.display()))?;

    let config = CompareConfig {
        cu_tolerance: args.cu_tolerance.or(case.expect.cu_tolerance).unwrap_or(0),
        ignore_logs: args.ignore_logs || case.expect.ignore_logs.unwrap_or(false),
        ignore_cu: args.ignore_cu,
    };

    let baseline = make_backend(&args.baseline, &args.baseline_args)?;
    let candidate = make_backend(&args.candidate, &args.candidate_args)?;

    let report = run(&fixture, baseline.as_ref(), candidate.as_ref(), config)
        .with_context(|| format!("run failed for {}", fixture.case_name))?;

    if let Some(path) = &args.report {
        report
            .write_json(path)
            .with_context(|| format!("failed to write report to {}", path.display()))?;
    }

    match args.format {
        OutputFormat::Human => print!("{}", report.render_human()),
        OutputFormat::Json => {
            println!(
                "{}",
                report
                    .to_json()
                    .context("failed to serialize the JSON report")?
            );
        }
    }

    if report.verdict.passed {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::from(1))
    }
}

fn validate_command(args: ValidateArgs) -> Result<ExitCode> {
    let case = Case::load(&args.case)
        .with_context(|| format!("failed to load case {}", args.case.display()))?;
    let base_dir = args.case.parent().unwrap_or_else(|| Path::new("."));
    let fixture = case
        .prepare(base_dir)
        .with_context(|| format!("failed to prepare case {}", args.case.display()))?;

    println!("ok: {}", fixture.case_name);
    println!("hash: {}", fixture.case_hash);
    println!(
        "programs: {} ({} builtin)",
        fixture.programs.len(),
        fixture.programs.iter().filter(|p| p.builtin).count()
    );
    println!("accounts: {}", fixture.accounts.len());
    println!("steps: {}", fixture.steps.len());
    println!("watched accounts: {}", fixture.watch.len());
    Ok(ExitCode::SUCCESS)
}

fn mock_backend_command(args: MockArgs) -> Result<ExitCode> {
    let mode = MockMode::parse(&args.mode)
        .ok_or_else(|| anyhow::anyhow!("unknown mock mode {:?}", args.mode))?;
    let mut raw = String::new();
    std::io::stdin()
        .read_to_string(&mut raw)
        .context("failed to read backend request from stdin")?;
    let request: CmdRequest =
        serde_json::from_str(&raw).context("failed to parse backend request")?;
    let response = mock_response(&request, mode);
    println!(
        "{}",
        serde_json::to_string(&response).context("failed to serialize backend response")?
    );
    Ok(ExitCode::SUCCESS)
}

fn make_backend(spec: &str, args: &[String]) -> Result<Box<dyn Backend>> {
    if spec == "litesvm" {
        return Ok(Box::new(LiteSvmBackend::new()));
    }
    if let Some(mode) = spec.strip_prefix("perturb:") {
        let mode = PerturbMode::parse(mode)
            .ok_or_else(|| anyhow::anyhow!("unknown perturbation mode {mode:?}"))?;
        return Ok(Box::new(PerturbBackend::new(mode)));
    }
    if let Some(command) = spec.strip_prefix("cmd:") {
        if command.is_empty() {
            bail!("cmd backend needs a command path");
        }
        return Ok(Box::new(CmdBackend::with_args(command, args.to_vec())));
    }
    bail!("unknown backend {spec:?}; use litesvm, perturb:<mode>, or cmd:<path>")
}
