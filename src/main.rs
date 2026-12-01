use std::fs;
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
use solean::generate::{generate_in, write_cases, GenConfig, GenProfile};
use solean::runner::{run, run_detailed, run_with_fixtures, RunOutput};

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
    /// Compare two named builds of the same program on one VM.
    BuildDiff(BuildDiffArgs),
    /// Parse and resolve a case without executing it.
    Validate(ValidateArgs),
    /// Print the exact request a process backend receives.
    Inspect(ValidateArgs),
    /// Execute every case under a directory and summarize the results.
    Corpus(CorpusArgs),
    /// Generate deterministic cases from a seed.
    Generate(GenerateArgs),
    /// Minimize a failing case while it keeps failing.
    Shrink(ShrinkArgs),
    /// Report which toolchain pieces are available.
    Doctor,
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
    /// Display name for a process candidate backend.
    #[arg(long)]
    candidate_name: Option<String>,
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
    /// Print per-step outcomes and logs to stderr.
    #[arg(long)]
    verbose: bool,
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
struct BuildDiffArgs {
    /// Path to the build-diff case TOML.
    #[arg(long)]
    case: PathBuf,
    /// Name of the baseline build.
    #[arg(long)]
    baseline_build: String,
    /// Name of the candidate build.
    #[arg(long)]
    candidate_build: String,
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
    /// Print per-step outcomes and logs to stderr.
    #[arg(long)]
    verbose: bool,
}

#[derive(Debug, clap::Args)]
struct CorpusArgs {
    /// Directory tree of case TOML files.
    #[arg(long, default_value = "cases")]
    dir: PathBuf,
    /// Only run paths whose display string contains this text.
    #[arg(long)]
    filter: Option<String>,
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
    /// Display name for a process candidate backend.
    #[arg(long)]
    candidate_name: Option<String>,
    /// Directory for per-case JSON reports.
    #[arg(long)]
    out: Option<PathBuf>,
    /// Write the aggregate JSON report to this path.
    #[arg(long)]
    summary: Option<PathBuf>,
    /// Write a static HTML dashboard to this path.
    #[arg(long)]
    html: Option<PathBuf>,
    /// Output format on stdout.
    #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
    format: OutputFormat,
    /// Compute-unit difference treated as acceptable. A nonzero value overrides
    /// each case's own tolerance; zero uses the case's tolerance.
    #[arg(long)]
    cu_tolerance: Option<u64>,
    /// Do not compare program logs.
    #[arg(long)]
    ignore_logs: bool,
    /// Do not compare compute units.
    #[arg(long)]
    ignore_cu: bool,
}

#[derive(Debug, clap::Args)]
struct GenerateArgs {
    /// Deterministic seed.
    #[arg(long, default_value_t = 0)]
    seed: u64,
    /// Number of cases to generate.
    #[arg(long, default_value_t = 10)]
    count: usize,
    /// system-transfer, system-edge, counter, or lean-counter.
    #[arg(long, default_value = "system-transfer")]
    profile: String,
    /// Directory holding the pinned program fixtures.
    #[arg(long, default_value = "programs")]
    programs_dir: PathBuf,
    /// Directory to write cases into.
    #[arg(long)]
    out: PathBuf,
}

#[derive(Debug, clap::Args)]
struct ShrinkArgs {
    /// Path to the failing case TOML.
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
    /// Write the minimized case to this path.
    #[arg(long)]
    out: PathBuf,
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
        Command::BuildDiff(args) => build_diff_command(args),
        Command::Validate(args) => validate_command(args),
        Command::Inspect(args) => inspect_command(args),
        Command::Corpus(args) => corpus_command(args),
        Command::Generate(args) => generate_command(args),
        Command::Shrink(args) => shrink_command(args),
        Command::Doctor => doctor_command(),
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

    let baseline = make_backend(&args.baseline, &args.baseline_args, None)?;
    let candidate = make_backend(
        &args.candidate,
        &args.candidate_args,
        args.candidate_name.as_deref(),
    )?;

    let output = run_detailed(&fixture, baseline.as_ref(), candidate.as_ref(), config)
        .with_context(|| format!("run failed for {}", fixture.case_name))?;

    if args.verbose {
        print_steps(&output, fixture.steps.len());
    }

    let report = output.report;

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

fn build_diff_command(args: BuildDiffArgs) -> Result<ExitCode> {
    let case = Case::load(&args.case)
        .with_context(|| format!("failed to load case {}", args.case.display()))?;
    let base_dir = args.case.parent().unwrap_or_else(|| Path::new("."));
    let fixture = case
        .prepare(base_dir)
        .with_context(|| format!("failed to prepare case {}", args.case.display()))?;

    let baseline_fixture = fixture
        .select_build(&args.baseline_build)
        .with_context(|| format!("failed to select build {}", args.baseline_build))?;
    let candidate_fixture = fixture
        .select_build(&args.candidate_build)
        .with_context(|| format!("failed to select build {}", args.candidate_build))?;

    let config = CompareConfig {
        cu_tolerance: args.cu_tolerance.or(case.expect.cu_tolerance).unwrap_or(0),
        ignore_logs: args.ignore_logs || case.expect.ignore_logs.unwrap_or(false),
        ignore_cu: args.ignore_cu,
    };

    let backend = LiteSvmBackend::new();
    let output = run_with_fixtures(
        &baseline_fixture,
        &candidate_fixture,
        &backend,
        &backend,
        config,
    )
    .with_context(|| format!("build diff failed for {}", fixture.case_name))?;

    if args.verbose {
        print_steps(&output, fixture.steps.len());
    }

    let report = output.report.with_builds(
        &args.baseline_build,
        &baseline_fixture,
        &args.candidate_build,
        &candidate_fixture,
    );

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

fn print_steps(output: &RunOutput, count: usize) {
    for index in 0..count {
        let baseline = &output.baseline_steps[index];
        let candidate = &output.candidate_steps[index];
        eprintln!(
            "step {index}: baseline {} [{} CU]; candidate {} [{} CU]",
            baseline.outcome.label(),
            baseline
                .compute_units
                .map(|value| value.to_string())
                .unwrap_or_else(|| "-".to_string()),
            candidate.outcome.label(),
            candidate
                .compute_units
                .map(|value| value.to_string())
                .unwrap_or_else(|| "-".to_string())
        );
        for log in &baseline.logs {
            eprintln!("  baseline log: {log}");
        }
        for log in &candidate.logs {
            eprintln!("  candidate log: {log}");
        }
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

fn inspect_command(args: ValidateArgs) -> Result<ExitCode> {
    let case = Case::load(&args.case)
        .with_context(|| format!("failed to load case {}", args.case.display()))?;
    let base_dir = args.case.parent().unwrap_or_else(|| Path::new("."));
    let fixture = case
        .prepare(base_dir)
        .with_context(|| format!("failed to prepare case {}", args.case.display()))?;
    let request = solean::backends::cmd::CmdRequest::from_fixture(&fixture);
    println!(
        "{}",
        serde_json::to_string_pretty(&request).context("failed to serialize the request")?
    );
    Ok(ExitCode::SUCCESS)
}

fn corpus_command(args: CorpusArgs) -> Result<ExitCode> {
    let baseline = make_backend(&args.baseline, &args.baseline_args, None)?;
    let candidate = make_backend(
        &args.candidate,
        &args.candidate_args,
        args.candidate_name.as_deref(),
    )?;
    let config = CompareConfig {
        cu_tolerance: args.cu_tolerance.unwrap_or(0),
        ignore_logs: args.ignore_logs,
        ignore_cu: args.ignore_cu,
    };

    let report = solean::corpus::run_corpus_filtered(
        &args.dir,
        args.filter.as_deref(),
        baseline.as_ref(),
        candidate.as_ref(),
        config,
    )
    .with_context(|| format!("failed to scan corpus {}", args.dir.display()))?;

    if let Some(dir) = &args.out {
        for (index, case) in report.cases.iter().enumerate() {
            if let Some(case_report) = &case.report {
                let path = dir.join(format!("{index:03}-{}.json", slug(&case.name)));
                case_report
                    .write_json(&path)
                    .with_context(|| format!("failed to write {}", path.display()))?;
            }
        }
    }
    if let Some(path) = &args.summary {
        report
            .write_json(path)
            .with_context(|| format!("failed to write {}", path.display()))?;
    }
    if let Some(path) = &args.html {
        report
            .write_html(path)
            .with_context(|| format!("failed to write {}", path.display()))?;
    }

    match args.format {
        OutputFormat::Human => print!("{}", report.render_human()),
        OutputFormat::Json => {
            println!(
                "{}",
                report
                    .to_json()
                    .context("failed to serialize the corpus report")?
            );
        }
    }

    Ok(ExitCode::from(report.exit_code()))
}

fn slug(value: &str) -> String {
    value
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

fn generate_command(args: GenerateArgs) -> Result<ExitCode> {
    let profile = GenProfile::parse(&args.profile)
        .ok_or_else(|| anyhow::anyhow!("unknown profile {:?}", args.profile))?;
    let cases = generate_in(
        GenConfig {
            seed: args.seed,
            count: args.count,
            profile,
        },
        &args.programs_dir,
    );
    let written = write_cases(&args.out, &cases)
        .with_context(|| format!("failed to write cases to {}", args.out.display()))?;
    println!(
        "wrote {} case(s) to {} (seed {}, profile {})",
        written.len(),
        args.out.display(),
        args.seed,
        profile.as_str()
    );
    Ok(ExitCode::SUCCESS)
}

fn shrink_command(args: ShrinkArgs) -> Result<ExitCode> {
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
    let baseline = make_backend(&args.baseline, &args.baseline_args, None)?;
    let candidate = make_backend(&args.candidate, &args.candidate_args, None)?;

    let original = run(&fixture, baseline.as_ref(), candidate.as_ref(), config)
        .with_context(|| format!("run failed for {}", fixture.case_name))?;
    if original.verdict.passed {
        bail!(
            "case {} passes on the selected backends; nothing to shrink",
            fixture.case_name
        );
    }

    let minimized = solean::shrink::shrink(&case, |candidate_case| {
        match candidate_case.prepare(base_dir) {
            Ok(candidate_fixture) => run(
                &candidate_fixture,
                baseline.as_ref(),
                candidate.as_ref(),
                config,
            )
            .map(|report| !report.verdict.passed)
            .unwrap_or(false),
            Err(_) => false,
        }
    })
    .with_context(|| format!("failed to shrink {}", fixture.case_name))?;

    if let Some(parent) = args.out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create {}", parent.display()))?;
        }
    }
    let raw = toml::to_string_pretty(&minimized).context("failed to serialize minimized case")?;
    fs::write(&args.out, raw).with_context(|| format!("failed to write {}", args.out.display()))?;

    println!(
        "minimized {} -> {} step(s), {} account(s), {} program(s); wrote {}",
        fixture.case_name,
        minimized.steps.len(),
        minimized.accounts.len(),
        minimized.programs.len(),
        args.out.display()
    );

    let minimized_fixture = minimized
        .prepare(base_dir)
        .context("minimized case no longer prepares")?;
    let report = run(
        &minimized_fixture,
        baseline.as_ref(),
        candidate.as_ref(),
        config,
    )
    .context("minimized case no longer runs")?;
    print!("{}", report.render_human());
    Ok(ExitCode::SUCCESS)
}

fn doctor_command() -> Result<ExitCode> {
    print!("{}", solean::doctor::render(&solean::doctor::checks()));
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

fn make_backend(spec: &str, args: &[String], name: Option<&str>) -> Result<Box<dyn Backend>> {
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
        let backend = CmdBackend::with_args(command, args.to_vec());
        return Ok(Box::new(match name {
            Some(name) => backend.with_name(name),
            None => backend,
        }));
    }
    bail!("unknown backend {spec:?}; use litesvm, perturb:<mode>, or cmd:<path>")
}
