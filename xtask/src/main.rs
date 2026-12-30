#![forbid(unsafe_code)]

mod coverage;
mod deny_probes;
mod files;
mod mutants;
mod scaffold;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut stderr = std::io::stderr();
    let result = match args.first().map(String::as_str) {
        Some("coverage") => coverage::run(&repo_root()),
        Some("deny-probes") => deny_probes::run(&repo_root(), &mut stderr),
        Some("new") => scaffold::run(
            &repo_root(),
            args.get(1..).unwrap_or_default(),
            &mut std::io::stdout(),
        ),
        Some("mutants") => mutants::run(
            &repo_root(),
            args.get(1..).unwrap_or_default(),
            &mut std::io::stdout(),
        ),
        other => Err(format!(
            "unknown xtask {other:?}; expected one of: coverage, deny-probes, mutants [CARGO-MUTANTS ARGS], new <command|query> <module> <name>"
        )),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            let _ = writeln!(stderr, "error: {error}");
            ExitCode::FAILURE
        }
    }
}
