//! Corpus discovery and aggregate runs.
//!
//! A corpus is a directory tree of case TOML files. Each case is executed against
//! the same backend pair, and per-case errors do not abort the rest of the run.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::backend::Backend;
use crate::case::Case;
use crate::compare::CompareConfig;
use crate::report::{BackendInfo, RunReport, ToolInfo, TRUST_BOUNDARY};
use crate::runner::run;
use crate::{version, SCHEMA_VERSION};

#[derive(Debug, Clone, Serialize)]
pub struct CorpusSummary {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub errors: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct CorpusCaseResult {
    pub path: String,
    pub name: String,
    pub status: String,
    pub divergences: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report: Option<RunReport>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CorpusReport {
    pub schema_version: u32,
    pub tool: ToolInfo,
    pub baseline: BackendInfo,
    pub candidate: BackendInfo,
    pub summary: CorpusSummary,
    pub cases: Vec<CorpusCaseResult>,
    pub trust: String,
}

impl CorpusReport {
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn write_json(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let json = self
            .to_json()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, json)
    }

    pub fn exit_code(&self) -> u8 {
        if self.summary.errors > 0 {
            2
        } else if self.summary.failed > 0 {
            1
        } else {
            0
        }
    }

    pub fn write_html(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(path, self.render_html())
    }

    pub fn render_html(&self) -> String {
        let mut out = String::new();
        let _ = write!(
            out,
            r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>solean corpus dashboard</title>
<style>
:root {{ color-scheme: light dark; }}
body {{ margin: 0; padding: 2rem; font: 15px/1.5 system-ui, -apple-system, Segoe UI, sans-serif; background: #f6f7f9; color: #16181d; }}
h1 {{ margin: 0 0 .25rem; font-size: 1.6rem; }}
.sub {{ color: #5b6472; margin-bottom: 1.5rem; }}
.cards {{ display: flex; gap: .75rem; flex-wrap: wrap; margin-bottom: 1.5rem; }}
.card {{ background: #fff; border: 1px solid #e2e6ec; border-radius: 10px; padding: .75rem 1rem; min-width: 8rem; }}
.card b {{ display: block; font-size: 1.5rem; }}
.pass {{ color: #0b7a3b; }}
.fail {{ color: #b42318; }}
.error {{ color: #8a4b00; }}
table {{ width: 100%; border-collapse: collapse; background: #fff; border: 1px solid #e2e6ec; border-radius: 10px; overflow: hidden; }}
th, td {{ text-align: left; padding: .6rem .75rem; border-bottom: 1px solid #eef1f5; vertical-align: top; }}
th {{ background: #f0f3f7; font-size: .8rem; text-transform: uppercase; letter-spacing: .04em; }}
tr:last-child td {{ border-bottom: 0; }}
.badge {{ display: inline-block; padding: .1rem .5rem; border-radius: 999px; font-size: .8rem; font-weight: 600; }}
.badge.pass {{ background: #e6f6ec; }}
.badge.fail {{ background: #fdecea; }}
.badge.error {{ background: #fff2df; }}
code {{ font: 13px ui-monospace, SFMono-Regular, Menlo, monospace; }}
details {{ margin-top: .35rem; }}
ul {{ margin: .35rem 0 0; padding-left: 1.2rem; }}
footer {{ margin-top: 2rem; color: #5b6472; font-size: .9rem; max-width: 70rem; }}
</style>
</head>
<body>
<h1>solean corpus</h1>
<div class="sub">{} · baseline {} · candidate {}</div>
<div class="cards">
<div class="card"><b>{}</b>total</div>
<div class="card"><b class="pass">{}</b>passed</div>
<div class="card"><b class="fail">{}</b>failed</div>
<div class="card"><b class="error">{}</b>errors</div>
</div>
<table>
<thead><tr><th>status</th><th>case</th><th>path</th><th>divergences</th></tr></thead>
<tbody>
"#,
            esc(&self.tool.version),
            esc(&self.baseline.name),
            esc(&self.candidate.name),
            self.summary.total,
            self.summary.passed,
            self.summary.failed,
            self.summary.errors
        );

        for case in &self.cases {
            let _ = writeln!(
                out,
                "<tr><td><span class=\"badge {}\">{}</span></td><td>{}</td><td><code>{}</code>{}</td><td>{}</td></tr>",
                esc(&case.status),
                esc(&case.status),
                esc(&case.name),
                esc(&case.path),
                case_details(case),
                case.divergences
            );
        }

        let _ = write!(
            out,
            r#"</tbody>
</table>
<footer>{}</footer>
</body>
</html>
"#,
            esc(&self.trust)
        );
        out
    }

    pub fn render_human(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "solean {} corpus\nbaseline: {} {}\ncandidate: {} {}\n\n",
            version(),
            self.baseline.name,
            self.baseline.version,
            self.candidate.name,
            self.candidate.version
        ));
        for case in &self.cases {
            out.push_str(&format!(
                "{:<6} {:<48} {}\n",
                case.status, case.name, case.path
            ));
            if let Some(error) = &case.error {
                out.push_str(&format!("       error: {error}\n"));
            }
        }
        out.push_str(&format!(
            "\nsummary: {} total, {} passed, {} failed, {} errors\n",
            self.summary.total, self.summary.passed, self.summary.failed, self.summary.errors
        ));
        out
    }
}

/// Recursively collect `*.toml` files under `root`, sorted for determinism.
pub fn discover(root: impl AsRef<Path>) -> std::io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    visit(root.as_ref(), &mut paths)?;
    paths.sort();
    Ok(paths)
}

fn visit(dir: &Path, paths: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if name.starts_with('.') || name == "target" {
                continue;
            }
            visit(&path, paths)?;
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("toml") {
            paths.push(path);
        }
    }
    Ok(())
}

fn esc(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn case_details(case: &CorpusCaseResult) -> String {
    if let Some(error) = &case.error {
        return format!(
            "<details><summary>error</summary><code>{}</code></details>",
            esc(error)
        );
    }
    let Some(report) = &case.report else {
        return String::new();
    };
    if report.divergences.is_empty() {
        return String::new();
    }
    let mut out = format!(
        "<details><summary>{} divergence(s)</summary><ul>",
        report.divergences.len()
    );
    for divergence in &report.divergences {
        let mut line = format!("<b>{}</b>", esc(divergence.kind.as_str()));
        if let Some(step) = divergence.step {
            let _ = write!(line, " step {step}");
        }
        if let Some(account) = &divergence.account {
            let _ = write!(line, " {}", esc(account));
        }
        let _ = write!(
            line,
            ": expected <code>{}</code>, actual <code>{}</code>",
            esc(&divergence.expected),
            esc(&divergence.actual)
        );
        if let Some(detail) = &divergence.detail {
            let _ = write!(line, "<br><small>{}</small>", esc(detail));
        }
        let _ = write!(out, "<li>{line}</li>");
    }
    out.push_str("</ul></details>");
    out
}

fn config_for(fixture: &crate::case::Fixture, config: CompareConfig) -> CompareConfig {
    CompareConfig {
        cu_tolerance: if config.cu_tolerance == 0 {
            fixture.expectations.cu_tolerance.unwrap_or(0)
        } else {
            config.cu_tolerance
        },
        ignore_logs: config.ignore_logs || fixture.expectations.ignore_logs.unwrap_or(false),
        ignore_cu: config.ignore_cu,
    }
}

pub fn run_corpus(
    root: impl AsRef<Path>,
    baseline: &dyn Backend,
    candidate: &dyn Backend,
    config: CompareConfig,
) -> std::io::Result<CorpusReport> {
    run_corpus_filtered(root, None, baseline, candidate, config)
}

/// Like [`run_corpus`] but only includes paths whose display string contains
/// `filter`.
pub fn run_corpus_filtered(
    root: impl AsRef<Path>,
    filter: Option<&str>,
    baseline: &dyn Backend,
    candidate: &dyn Backend,
    config: CompareConfig,
) -> std::io::Result<CorpusReport> {
    let paths: Vec<PathBuf> = discover(root)?
        .into_iter()
        .filter(|path| filter.is_none_or(|needle| path.to_string_lossy().contains(needle)))
        .collect();
    let mut cases = Vec::with_capacity(paths.len());
    let mut summary = CorpusSummary {
        total: paths.len(),
        passed: 0,
        failed: 0,
        errors: 0,
    };

    for path in paths {
        let display = path.display().to_string();
        let case = match Case::load(&path) {
            Ok(case) => case,
            Err(error) => {
                summary.errors += 1;
                cases.push(CorpusCaseResult {
                    path: display,
                    name: "<unparsed>".to_string(),
                    status: "error".to_string(),
                    divergences: 0,
                    error: Some(error.to_string()),
                    report: None,
                });
                continue;
            }
        };
        let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
        let fixture = match case.prepare(base_dir) {
            Ok(fixture) => fixture,
            Err(error) => {
                summary.errors += 1;
                cases.push(CorpusCaseResult {
                    path: display,
                    name: case.name.clone(),
                    status: "error".to_string(),
                    divergences: 0,
                    error: Some(error.to_string()),
                    report: None,
                });
                continue;
            }
        };

        match run(&fixture, baseline, candidate, config_for(&fixture, config)) {
            Ok(report) => {
                if report.verdict.passed {
                    summary.passed += 1;
                } else {
                    summary.failed += 1;
                }
                cases.push(CorpusCaseResult {
                    path: display,
                    name: case.name.clone(),
                    status: if report.verdict.passed {
                        "pass".to_string()
                    } else {
                        "fail".to_string()
                    },
                    divergences: report.verdict.divergence_count,
                    error: None,
                    report: Some(report),
                });
            }
            Err(error) => {
                summary.errors += 1;
                cases.push(CorpusCaseResult {
                    path: display,
                    name: case.name.clone(),
                    status: "error".to_string(),
                    divergences: 0,
                    error: Some(error.to_string()),
                    report: None,
                });
            }
        }
    }

    Ok(CorpusReport {
        schema_version: SCHEMA_VERSION,
        tool: ToolInfo {
            name: "solean".to_string(),
            version: version().to_string(),
        },
        baseline: BackendInfo::from_backend(baseline),
        candidate: BackendInfo::from_backend(candidate),
        summary,
        cases,
        trust: TRUST_BOUNDARY.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::litesvm::LiteSvmBackend;
    use crate::backends::perturb::{PerturbBackend, PerturbMode};

    #[test]
    fn discovers_example_cases() {
        let paths = discover("cases").unwrap();
        assert!(paths.len() >= 3);
        assert!(paths.iter().all(|p| p.extension().unwrap() == "toml"));
    }

    #[test]
    fn corpus_passes_on_agreeing_backends() {
        let report = run_corpus(
            "cases",
            &LiteSvmBackend::new(),
            &LiteSvmBackend::new(),
            CompareConfig::default(),
        )
        .unwrap();
        assert_eq!(report.summary.errors, 0);
        assert_eq!(report.summary.failed, 0);
        assert!(report.summary.passed >= 3);
        assert_eq!(report.exit_code(), 0);
    }

    #[test]
    fn corpus_filter_selects_the_lean_cases() {
        let report = run_corpus_filtered(
            "cases",
            Some("lean"),
            &LiteSvmBackend::new(),
            &LiteSvmBackend::new(),
            CompareConfig::default(),
        )
        .unwrap();
        assert_eq!(report.summary.total, 12);
        assert_eq!(report.summary.passed, 12);
        assert_eq!(report.summary.errors, 0);
    }

    #[test]
    fn corpus_qedsvm_directory_selects_the_compatible_cases() {
        let report = run_corpus(
            "cases/qedsvm",
            &LiteSvmBackend::new(),
            &LiteSvmBackend::new(),
            CompareConfig::default(),
        )
        .unwrap();
        assert_eq!(report.summary.total, 11);
        assert_eq!(report.summary.passed, 11);
    }

    #[test]
    fn corpus_applies_case_cu_tolerance() {
        let dir = tempfile::tempdir().unwrap();
        let raw = r#"
schema_version = 1
name = "tolerance/case"
payer = "payer"

[[programs]]
name = "system"
id = "11111111111111111111111111111111"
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
data = "hex:020000000100000000000000"

[[steps.accounts]]
account = "payer"
is_signer = true
is_writable = true

[[steps.accounts]]
account = "recipient"
is_signer = false
is_writable = true

[expect]
cu_tolerance = 1
"#;
        std::fs::write(dir.path().join("case.toml"), raw).unwrap();

        let report = run_corpus(
            dir.path(),
            &LiteSvmBackend::new(),
            &PerturbBackend::new(PerturbMode::ComputeUnits),
            CompareConfig::default(),
        )
        .unwrap();
        assert_eq!(report.summary.total, 1);
        assert_eq!(report.summary.passed, 1);
        assert_eq!(report.exit_code(), 0);
    }

    #[test]
    fn corpus_fails_on_a_perturbed_candidate() {
        let report = run_corpus(
            "cases",
            &LiteSvmBackend::new(),
            &PerturbBackend::new(PerturbMode::Lamports),
            CompareConfig::default(),
        )
        .unwrap();
        assert!(report.summary.failed >= 1);
        assert_eq!(report.exit_code(), 1);
    }
}
