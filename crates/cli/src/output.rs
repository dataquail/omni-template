use std::io::Write;

use serde::Serialize;

use crate::cli_error::CliError;

/// Where a command's results go: one human line each, or the JSON value under `--json`.
pub struct Output {
    json: bool,
    out: Box<dyn Write + Send>,
    err: Box<dyn Write + Send>,
}

impl Output {
    pub fn new(json: bool, out: Box<dyn Write + Send>, err: Box<dyn Write + Send>) -> Self {
        Self { json, out, err }
    }

    pub fn stdio(json: bool) -> Self {
        Self::new(
            json,
            Box::new(std::io::stdout()),
            Box::new(std::io::stderr()),
        )
    }

    /// The command's result: `lines` for a person, `value` under `--json`.
    pub(crate) fn result<T: Serialize>(&mut self, lines: &[String], value: &T) {
        if self.json {
            let encoded = serde_json::to_string_pretty(value).unwrap_or_default();
            write_line(&mut self.out, &encoded);
        } else {
            for line in lines {
                write_line(&mut self.out, line);
            }
        }
    }

    /// Progress a person reads while the command runs; on stderr under `--json`, so stdout
    /// stays one JSON value.
    pub(crate) fn notice(&mut self, text: &str) {
        if self.json {
            write_line(&mut self.err, text);
        } else {
            write_line(&mut self.out, text);
        }
    }

    /// A failed command, on stderr: the message, or `{"_tag", "message"}` under `--json`.
    pub fn error(&mut self, error: &CliError) {
        if self.json {
            let body = serde_json::json!({
                "_tag": error.tag.as_deref().unwrap_or("CliError"),
                "message": error.message,
            });
            write_line(&mut self.err, &body.to_string());
        } else {
            write_line(&mut self.err, &error.message);
        }
    }
}

fn write_line(sink: &mut Box<dyn Write + Send>, line: &str) {
    // A closed pipe (`org … | head`) is not the command's failure.
    let _ = writeln!(sink, "{line}");
}
