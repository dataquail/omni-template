#![forbid(unsafe_code)]

use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use client::{
    Client, ClientEnvironment, Credentials, LazySecretStore, SettingsFile, TransportKind,
};
use mcp::{OrgMcpServer, serve_stdio, serve_streamable_http};
use platform_infra::config::Config;
use tokio::net::TcpListener;

const IN_PROCESS_BASE_URL: &str = "http://in-process";

/// MCP server exposing the CLI surface (organizations, todos) as tools. stdout is the JSON-RPC
/// channel on stdio; diagnostics go to stderr.
#[derive(Debug, Parser)]
#[command(name = "org-mcp", version)]
struct Args {
    /// Serve streamable HTTP at `http://<ADDR>/mcp` instead of stdio.
    #[arg(long, value_name = "ADDR")]
    http: Option<SocketAddr>,
    /// How to reach the application: `http` (`APP_API_URL`) or `in-process` (`DATABASE_URL` and the
    /// server's environment).
    #[arg(long, env = "APP_TRANSPORT", default_value = "http")]
    transport: TransportKind,
}

fn client(kind: TransportKind, environment: &ClientEnvironment) -> Result<Client, String> {
    match kind {
        TransportKind::Http => omni_runtime::outbound_http_client()
            .map(|http| Client::new(http, environment.api_url.clone()))
            .map_err(|error| error.to_string()),
        TransportKind::InProcess => {
            let config = Config::from_env().map_err(|error| error.to_string())?;
            platform_native::in_process_http_client(config)
                .map(|http| Client::new(http, IN_PROCESS_BASE_URL))
                .map_err(|error| error.to_string())
        }
    }
}

async fn serve(args: Args) -> Result<(), String> {
    let environment = ClientEnvironment::from_env();
    let server = OrgMcpServer::new(
        client(args.transport, &environment)?,
        Credentials::new(
            Arc::new(LazySecretStore::platform()),
            environment.config_dir.as_deref().map(SettingsFile::in_dir),
            environment.api_token.clone(),
        ),
    );
    match args.http {
        None => {
            eprintln!("org-mcp: ready on stdio");
            serve_stdio(server).await
        }
        Some(address) => {
            let listener = TcpListener::bind(address)
                .await
                .map_err(|error| format!("binding {address}: {error}"))?;
            eprintln!("org-mcp: ready on http://{address}/mcp");
            serve_streamable_http(listener, server, async {
                tokio::signal::ctrl_c().await.unwrap_or_default();
            })
            .await
            .map_err(|error| error.to_string())
        }
    }
}

fn main() -> ExitCode {
    let args = Args::parse();
    let outcome = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("starting the runtime: {error}"))
        .and_then(|runtime| runtime.block_on(serve(args)));
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("org-mcp: fatal {error}");
            ExitCode::FAILURE
        }
    }
}
