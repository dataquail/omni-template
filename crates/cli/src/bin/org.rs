#![forbid(unsafe_code)]

use std::process::{ExitCode, Stdio};
use std::sync::Arc;

use clap::Parser;
use cli::{Cli, CliError, Context, Output, run};
use client::{
    Client, ClientEnvironment, Credentials, LazySecretStore, SettingsFile, TransportKind,
};
use platform_infra::config::Config;

const IN_PROCESS_BASE_URL: &str = "http://in-process";

fn open_browser(url: &str) {
    let headless = std::env::var("NO_BROWSER").is_ok_and(|value| value == "1")
        || std::env::var("CI").is_ok_and(|value| !value.is_empty());
    if headless {
        return;
    }
    let mut command = match std::env::consts::OS {
        "macos" => std::process::Command::new("open"),
        "windows" => {
            let mut start = std::process::Command::new("cmd");
            start.args(["/c", "start", ""]);
            start
        }
        _ => std::process::Command::new("xdg-open"),
    };
    // Best effort: the URL is printed too.
    let _ = command
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn client(kind: TransportKind, environment: &ClientEnvironment) -> Result<Client, CliError> {
    let failed = |error: &dyn std::fmt::Display| CliError::new(error.to_string());
    match kind {
        TransportKind::Http => omni_runtime::outbound_http_client()
            .map(|http| Client::new(http, environment.api_url.clone()))
            .map_err(|error| failed(&error)),
        TransportKind::InProcess => {
            let config = Config::from_env().map_err(|error| failed(&error))?;
            platform_native::in_process_http_client(config)
                .map(|http| Client::new(http, IN_PROCESS_BASE_URL))
                .map_err(|error| failed(&error))
        }
    }
}

async fn execute(cli: Cli, output: &mut Output) -> Result<(), CliError> {
    let environment = ClientEnvironment::from_env();
    let context = Context {
        client: client(cli.transport, &environment)?,
        credentials: Credentials::new(
            Arc::new(LazySecretStore::platform()),
            environment.config_dir.as_deref().map(SettingsFile::in_dir),
            environment.api_token.clone(),
        ),
        open_browser: Arc::new(open_browser),
    };
    run(cli, &context, output).await
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let mut output = Output::stdio(cli.json);
    let outcome = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| CliError::new(format!("starting the runtime: {error}")))
        .and_then(|runtime| runtime.block_on(execute(cli, &mut output)));
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            output.error(&error);
            ExitCode::FAILURE
        }
    }
}
