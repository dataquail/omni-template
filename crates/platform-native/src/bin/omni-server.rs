#![forbid(unsafe_code)]

use std::net::{Ipv4Addr, SocketAddr};
use std::process::ExitCode;
use std::sync::Arc;

use database::requires_tls;
use platform_infra::config::Config;
use platform_infra::observability::init_tracing;
use runtime::ReqwestHttpClient;
use tokio::net::TcpListener;
use tokio::sync::watch;

const DEFAULT_PORT: u16 = 3001;

fn port() -> u16 {
    std::env::var("PORT")
        .ok()
        .and_then(|port| port.parse().ok())
        .unwrap_or(DEFAULT_PORT)
}

/// SIGINT or SIGTERM, whichever comes first.
async fn termination() {
    let interrupt = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        let terminate = async {
            match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
                Ok(mut signal) => {
                    signal.recv().await;
                }
                Err(_) => std::future::pending().await,
            }
        };
        tokio::select! {
            _ = interrupt => {}
            () = terminate => {}
        }
    }
    #[cfg(not(unix))]
    interrupt.await.unwrap_or_default();
}

async fn run() -> Result<(), String> {
    let config = Config::from_env().map_err(|error| error.to_string())?;
    let http = ReqwestHttpClient::new().map_err(|error| error.to_string())?;
    let telemetry =
        init_tracing(&config, http.client().clone()).map_err(|error| error.to_string())?;
    let url = config.database_url.expose().to_owned();
    let database =
        runtime::connect_database(&database::Config::new(url.clone()).ssl(requires_tls(&url)))
            .map_err(|error| error.to_string())?;
    let host = platform_native::compose(config, database, Arc::new(http))
        .map_err(|error| error.to_string())?;

    let address = SocketAddr::from((Ipv4Addr::UNSPECIFIED, port()));
    let listener = TcpListener::bind(address)
        .await
        .map_err(|error| format!("binding {address}: {error}"))?;
    tracing::info!(%address, "listening");

    let (stop, shutdown) = watch::channel(false);
    tokio::spawn(async move {
        termination().await;
        tracing::info!("shutting down");
        stop.send(true).unwrap_or_default();
    });
    let served =
        platform_native::serve(listener, host, platform_native::Schedule::WORKER, shutdown).await;
    telemetry.shutdown().await;
    served.map_err(|error| error.to_string())
}

fn main() -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("starting the runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(run()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
