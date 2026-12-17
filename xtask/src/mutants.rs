use std::io::Write;
use std::path::Path;
use std::process::Command;

use serde::Deserialize;

const CONFIG: &str = "mutants-rust.toml";
const OUTPUT: &str = "target/mutants";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MutantsConfig {
    floor: u8,
}

#[derive(Debug, Deserialize)]
struct Outcomes {
    caught: u32,
    missed: u32,
    timeout: u32,
    unviable: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    NothingToJudge,
    Score(u32),
}

pub(crate) fn verdict(caught: u32, missed: u32, timeout: u32) -> Verdict {
    (caught * 100)
        .checked_div(caught + missed + timeout)
        .map_or(Verdict::NothingToJudge, Verdict::Score)
}

/// Runs cargo-mutants (over `--in-diff` when given) and holds the caught ratio to the floor.
pub(crate) fn run(root: &Path, args: &[String], out: &mut impl Write) -> Result<bool, String> {
    let text = std::fs::read_to_string(root.join(CONFIG))
        .map_err(|error| format!("reading {CONFIG}: {error}"))?;
    let config: MutantsConfig =
        toml::from_str(&text).map_err(|error| format!("{CONFIG}: {error}"))?;
    let report = root.join(OUTPUT).join("mutants.out");
    match std::fs::remove_dir_all(&report) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("{}: {error}", report.display()));
        }
        _ => {}
    }
    let mut command = Command::new("cargo");
    command
        .args(["mutants", "--no-shuffle", "--output", OUTPUT])
        .args(args)
        .current_dir(root);
    let status = command
        .status()
        .map_err(|error| format!("running cargo mutants: {error}"))?;
    let outcomes_path = report.join("outcomes.json");
    let outcomes: Outcomes = match std::fs::read_to_string(&outcomes_path) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|error| format!("{}: {error}", outcomes_path.display()))?,
        Err(_) if status.success() => return Ok(true),
        Err(error) => return Err(format!("{}: {error}", outcomes_path.display())),
    };
    let summary = format!(
        "mutants: {} caught, {} missed, {} timeout, {} unviable",
        outcomes.caught, outcomes.missed, outcomes.timeout, outcomes.unviable
    );
    match verdict(outcomes.caught, outcomes.missed, outcomes.timeout) {
        Verdict::NothingToJudge => {
            writeln!(out, "{summary}; no viable mutant to judge").map_err(|e| e.to_string())?;
            Ok(true)
        }
        Verdict::Score(score) => {
            writeln!(out, "{summary}; score {score}% (floor {}%)", config.floor)
                .map_err(|e| e.to_string())?;
            if score < u32::from(config.floor) {
                writeln!(
                    out,
                    "below the floor: kill the mutants listed in {OUTPUT}/mutants.out/missed.txt with a test"
                )
                .map_err(|e| e.to_string())?;
                return Ok(false);
            }
            Ok(true)
        }
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::{Verdict, verdict};

    #[test]
    fn the_score_is_caught_over_viable_rounded_down() {
        assert_eq!(verdict(2, 1, 0), Verdict::Score(66));
        assert_eq!(verdict(3, 0, 1), Verdict::Score(75));
    }

    #[test]
    fn a_run_with_only_unviable_mutants_has_nothing_to_judge() {
        assert_eq!(verdict(0, 0, 0), Verdict::NothingToJudge);
    }
}
