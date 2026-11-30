//! Toolchain discovery for `solean doctor`.

use std::process::Command;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ToolCheck {
    pub name: String,
    pub available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub required: bool,
}

pub fn checks() -> Vec<ToolCheck> {
    [
        ("git", &["--version"][..], true),
        ("cargo", &["--version"][..], true),
        ("lean", &["--version"][..], false),
        ("lake", &["--version"][..], false),
        ("cargo-build-sbf", &["--version"][..], false),
        ("solana", &["--version"][..], false),
        ("qedsvm", &["--version"][..], false),
        ("leansol", &["--version"][..], false),
    ]
    .into_iter()
    .map(|(name, args, required)| check(name, args, required))
    .collect()
}

fn check(name: &str, args: &[&str], required: bool) -> ToolCheck {
    match Command::new(name).args(args).output() {
        Ok(output) if output.status.success() => {
            let raw = String::from_utf8_lossy(&output.stdout);
            let version = raw
                .lines()
                .next()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(ToOwned::to_owned);
            ToolCheck {
                name: name.to_string(),
                available: true,
                version,
                required,
            }
        }
        _ => ToolCheck {
            name: name.to_string(),
            available: false,
            version: None,
            required,
        },
    }
}

pub fn render(checks: &[ToolCheck]) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{:<18} {:<10} {}\n",
        "tool", "available", "version"
    ));
    for check in checks {
        out.push_str(&format!(
            "{:<18} {:<10} {}\n",
            check.name,
            if check.available { "yes" } else { "no" },
            check.version.as_deref().unwrap_or("-")
        ));
    }
    let missing: Vec<&ToolCheck> = checks
        .iter()
        .filter(|check| check.required && !check.available)
        .collect();
    if !missing.is_empty() {
        out.push_str("\nmissing required tools: ");
        out.push_str(
            &missing
                .iter()
                .map(|check| check.name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        );
        out.push('\n');
    }
    if !checks
        .iter()
        .any(|check| check.name == "lean" && check.available)
    {
        out.push_str(
            "\nnote: Lean is not installed. The LiteSVM baseline and process backends still work.\n",
        );
    }
    if !checks
        .iter()
        .any(|check| check.name == "qedsvm" && check.available)
    {
        out.push_str(
            "note: qedsvm is not installed. Provide a wrapper command to use it as a candidate.\n",
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_tools_are_reported() {
        let checks = checks();
        assert!(checks
            .iter()
            .any(|check| check.name == "cargo" && check.required));
        assert!(checks.iter().any(|check| check.name == "lean"));
    }

    #[test]
    fn render_has_a_header_and_notes() {
        let rendered = render(&checks());
        assert!(rendered.contains("tool"));
        assert!(rendered.contains("available"));
    }
}
