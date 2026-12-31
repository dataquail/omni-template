//! `cargo xtask deny-probes`: the bans of the repository's `deny.toml` still refuse. Each case is
//! one dependency planted in a copy of the workspace, which cargo-deny then judges. cargo-deny
//! says nothing of a ban that no longer matches, so without this a mistyped name passes unseen.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::files::{files_under, read, write};

const DENY_CONFIG: &str = "deny.toml";

struct Case {
    /// The folder of the crate that takes the dependency.
    crate_dir: &'static str,
    takes: &'static str,
    refused: bool,
}

const fn refused(crate_dir: &'static str, takes: &'static str) -> Case {
    Case {
        crate_dir,
        takes,
        refused: true,
    }
}

const fn allowed(crate_dir: &'static str, takes: &'static str) -> Case {
    Case {
        crate_dir,
        takes,
        refused: false,
    }
}

const CASES: [Case; 11] = [
    refused("crates/modules/todos/application", "tokio-postgres"),
    refused("crates/modules/todos/infrastructure", "deadpool"),
    refused("crates/modules/todos/domain", "axum"),
    refused("crates/modules/todos/application", "axum"),
    refused("crates/modules/todos/application", "reqwest"),
    refused("crates/modules/todos/infrastructure", "reqwest"),
    refused("crates/modules/todos/application", "user-exports"),
    refused("crates/modules/todos/application", "organization-exports"),
    refused("crates/platform-infra", "openssl"),
    refused("crates/app", "worker"),
    allowed("crates/modules/todos/imports", "user-exports"),
];

/// Edges to a banned crate that the workspace already has, by package name. The workspace as it
/// stands is allowed, which says something about a wrapper only while its edge is there.
const WRAPPED: [(&str, &str); 3] = [
    ("omni-postgres", "tokio-postgres"),
    ("todos-interface", "axum"),
    ("todos-imports", "organization-exports"),
];

#[derive(Debug, Deserialize)]
struct Lock {
    package: Vec<LockedPackage>,
}

#[derive(Debug, Deserialize)]
struct LockedPackage {
    name: String,
    #[serde(default)]
    dependencies: Vec<String>,
}

impl Lock {
    fn has_edge(&self, from: &str, to: &str) -> bool {
        self.package.iter().any(|package| {
            package.name == from
                && package
                    .dependencies
                    .iter()
                    .any(|dependency| dependency.split(' ').next() == Some(to))
        })
    }
}

/// The crates cargo-deny reports as banned, from the one JSON object per line it writes.
fn banned_crates(report: &str) -> Vec<String> {
    report
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|diagnostic| {
            diagnostic
                .pointer("/fields/code")
                .and_then(serde_json::Value::as_str)
                == Some("banned")
        })
        .filter_map(|diagnostic| {
            diagnostic
                .pointer("/fields/graphs/0/Krate/name")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
        .collect()
}

/// The banned crates that the workspace in `dir` takes from where it may not; empty when
/// cargo-deny passes. A failure that is not a ban is an error, never a refusal.
fn judge(dir: &Path) -> Result<Vec<String>, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let output = Command::new(cargo)
        .current_dir(dir)
        .args(["deny", "--format", "json", "--log-level", "error"])
        .args(["check", "bans"])
        .output()
        .map_err(|error| format!("running cargo deny: {error}"))?;
    let report = String::from_utf8_lossy(&output.stderr);
    if report.contains("no such command") {
        return Err("cargo-deny is not installed: `cargo install --locked cargo-deny`".to_owned());
    }
    let banned = banned_crates(&report);
    if output.status.success() == banned.is_empty() {
        Ok(banned)
    } else {
        Err(format!("cargo deny failed, but not on a ban:\n{report}"))
    }
}

fn copy_workspace(from: &Path, to: &Path) -> Result<(), String> {
    let mut files: Vec<PathBuf> = [
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
        DENY_CONFIG,
    ]
    .iter()
    .map(|file| from.join(file))
    .collect();
    for dir in ["crates", "xtask"] {
        files.extend(files_under(&from.join(dir))?);
    }
    for file in files {
        let target = to.join(file.strip_prefix(from).map_err(|error| error.to_string())?);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        std::fs::copy(&file, &target).map_err(|error| format!("{}: {error}", file.display()))?;
    }
    Ok(())
}

/// The folder of the workspace's own crate `name`, or of an empty crate of that name, written
/// here to stand in for the one a registry would serve.
fn crate_to_take(workspace: &Path, name: &str) -> Result<PathBuf, String> {
    for file in files_under(&workspace.join("crates"))? {
        if file.file_name().is_some_and(|name| name == "Cargo.toml")
            && read(&file)?.contains(&format!("name = \"{name}\""))
            && let Some(dir) = file.parent()
        {
            return Ok(dir.to_path_buf());
        }
    }
    let stub = workspace.join("stand-ins").join(name);
    write(
        &stub.join("Cargo.toml"),
        &format!("[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n"),
    )?;
    write(&stub.join("src/lib.rs"), "")?;
    Ok(stub)
}

fn with_dependency(manifest: &str, name: &str, dir: &Path) -> Result<String, String> {
    let mut table: toml::Table = manifest.parse().map_err(|error| format!("{error}"))?;
    let dependencies = table
        .entry("dependencies")
        .or_insert_with(|| toml::Value::Table(toml::Table::new()))
        .as_table_mut()
        .ok_or("`dependencies` is not a table")?;
    if dependencies.contains_key(name) {
        return Err(format!(
            "it already takes {name}, so planting it proves nothing"
        ));
    }
    let mut taken = toml::Table::new();
    taken.insert(
        "path".to_owned(),
        toml::Value::String(dir.to_string_lossy().into_owned()),
    );
    dependencies.insert(name.to_owned(), toml::Value::Table(taken));
    toml::to_string(&table).map_err(|error| error.to_string())
}

/// Whether cargo-deny answers `case` as it should, with the workspace left as it was.
fn holds(workspace: &Path, lock: &str, case: &Case) -> Result<bool, String> {
    let path = workspace.join(case.crate_dir).join("Cargo.toml");
    let manifest = read(&path)?;
    let taken = crate_to_take(workspace, case.takes)?;
    let planted = with_dependency(&manifest, case.takes, &taken)
        .map_err(|error| format!("{}: {error}", case.crate_dir))?;
    write(&path, &planted)?;
    let banned = judge(workspace);
    write(&path, &manifest)?;
    write(&workspace.join("Cargo.lock"), lock)?;
    let expected: &[&str] = if case.refused { &[case.takes] } else { &[] };
    Ok(banned? == expected)
}

fn probe(workspace: &Path, out: &mut impl Write) -> Result<bool, String> {
    let lock_text = read(&workspace.join("Cargo.lock"))?;
    let lock: Lock = toml::from_str(&lock_text).map_err(|error| format!("Cargo.lock: {error}"))?;
    if let Some((from, to)) = WRAPPED.iter().find(|(from, to)| !lock.has_edge(from, to)) {
        return Err(format!(
            "{from} no longer takes {to}, so the workspace does not show that it may"
        ));
    }
    let banned = judge(workspace)?;
    if !banned.is_empty() {
        return Err(format!(
            "deny.toml refuses the workspace as it stands: {}",
            banned.join(", ")
        ));
    }
    let mut failed = 0;
    for case in &CASES {
        let verdict = if case.refused { "refused" } else { "allowed" };
        let held = holds(workspace, &lock_text, case)?;
        if !held {
            failed += 1;
        }
        let mark = if held { "" } else { "FAILED, not " };
        writeln!(
            out,
            "{mark}{verdict}: {} takes {}",
            case.crate_dir, case.takes
        )
        .map_err(|error| error.to_string())?;
    }
    writeln!(
        out,
        "deny-probes: {} dependencies planted, {failed} failed",
        CASES.len()
    )
    .map_err(|error| error.to_string())?;
    Ok(failed == 0)
}

pub(crate) fn run(root: &Path, out: &mut impl Write) -> Result<bool, String> {
    let scratch = root
        .join("target/deny-probes")
        .join(std::process::id().to_string());
    let result = copy_workspace(root, &scratch).and_then(|()| probe(&scratch, out));
    let _ = std::fs::remove_dir_all(&scratch);
    result
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use pretty_assertions::assert_eq;

    use super::{Lock, banned_crates, with_dependency};

    #[test]
    fn a_report_names_the_banned_crate_and_not_its_parents() {
        let report = concat!(
            r#"{"fields":{"code":"banned","graphs":[{"Krate":{"name":"axum"},"parents":[{"Krate":{"name":"app"}}]}]},"type":"diagnostic"}"#,
            "\n",
            r#"{"fields":{"code":"duplicate","graphs":[{"Krate":{"name":"syn"}}]},"type":"diagnostic"}"#,
            "\n",
            r#"{"fields":{"bans":{"errors":1}},"type":"summary"}"#,
        );
        assert_eq!(banned_crates(report), ["axum"]);
    }

    #[test]
    fn a_dependency_the_crate_already_has_is_not_planted() {
        let manifest = "[dependencies]\naxum = \"1\"\n";
        assert!(with_dependency(manifest, "axum", Path::new("a")).is_err());
        assert!(with_dependency(manifest, "worker", Path::new("a")).is_ok());
    }

    #[test]
    fn an_edge_is_found_whether_or_not_the_lock_names_its_version() {
        let lock: Lock = toml::from_str(
            "[[package]]\nname = \"a\"\ndependencies = [\"b\", \"c 1.0.0\"]\n[[package]]\nname = \"b\"\n",
        )
        .unwrap_or_else(|error| panic!("{error}"));
        assert!(lock.has_edge("a", "b"));
        assert!(lock.has_edge("a", "c"));
        assert!(!lock.has_edge("b", "a"));
    }
}
