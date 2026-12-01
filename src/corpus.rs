//! Corpus discovery and aggregate runs.
//!
//! A corpus is a directory tree of case TOML files. Each case is executed against
//! the same backend pair, and per-case errors do not abort the rest of the run.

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

        match run(&fixture, baseline, candidate, config) {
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
        assert_eq!(report.summary.total, 8);
        assert_eq!(report.summary.passed, 8);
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
        assert_eq!(report.summary.total, 4);
        assert_eq!(report.summary.passed, 4);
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
