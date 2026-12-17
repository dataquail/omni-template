//! A process's own connections: tokio's TCP sockets, with rustls when the URL asks for TLS.

use std::future::Future;
use std::str::FromStr;
use std::sync::Arc;

use tokio_postgres::NoTls;
use tokio_postgres::config::SslMode;
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::config::Config;
use crate::connection::{Connect, ConnectError, ConnectFuture};
use crate::error::{DatabaseDefect, DatabaseFailure};

/// Opens each connection over a socket of its own and drives it on a task of its own.
pub struct SocketConnect {
    config: tokio_postgres::Config,
    tls: Option<MakeRustlsConnect>,
}

impl SocketConnect {
    pub fn new(config: &Config) -> Result<Self, DatabaseFailure> {
        let settings = config.pool_settings();
        let mut pg_config = tokio_postgres::Config::from_str(&config.driver_url())
            .map_err(|error| DatabaseDefect::caused_by("the database URL does not parse", error))?;
        pg_config.connect_timeout(settings.connect_timeout);
        let tls = if settings.verify_certificates {
            pg_config.ssl_mode(SslMode::Require);
            Some(tls_connector()?)
        } else {
            pg_config.ssl_mode(SslMode::Disable);
            None
        };
        Ok(Self {
            config: pg_config,
            tls,
        })
    }
}

impl Connect for SocketConnect {
    fn connect(&self) -> ConnectFuture {
        let config = self.config.clone();
        let tls = self.tls.clone();
        Box::pin(async move {
            let client = match tls {
                Some(tls) => {
                    let (client, connection) = config.connect(tls).await?;
                    tokio::spawn(drive(connection));
                    client
                }
                None => {
                    let (client, connection) = config.connect(NoTls).await?;
                    tokio::spawn(drive(connection));
                    client
                }
            };
            Ok::<_, ConnectError>(client)
        })
    }
}

// A connection that breaks surfaces as its client's next statement failing.
async fn drive<F>(connection: F)
where
    F: Future<Output = Result<(), tokio_postgres::Error>>,
{
    connection.await.unwrap_or_default();
}

fn tls_connector() -> Result<MakeRustlsConnect, DatabaseFailure> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };

    let config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|error| DatabaseDefect::caused_by("TLS does not configure", error))?
    .with_root_certificates(roots)
    .with_no_client_auth();

    Ok(MakeRustlsConnect::new(config))
}
