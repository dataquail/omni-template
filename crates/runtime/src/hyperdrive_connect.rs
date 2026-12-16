use std::str::FromStr;
use std::sync::Arc;

use database::{Connect, ConnectError, ConnectFuture, Database, DatabaseDefect, DatabaseFailure};
use worker::Socket;
use worker::postgres_tls::PassthroughTls;
use worker::send::SendFuture;

/// One connection per call, over a socket to Hyperdrive; its `Connection` is driven on the
/// invocation's event loop.
pub struct HyperdriveConnect {
    host: String,
    port: u16,
    config: tokio_postgres::Config,
}

impl HyperdriveConnect {
    /// Hyperdrive's connection string names a host and port the Worker opens a socket to; the
    /// handshake goes over that socket in plaintext (Hyperdrive terminates TLS to the origin).
    pub fn new(connection_string: &str) -> Result<Self, DatabaseFailure> {
        let config = tokio_postgres::Config::from_str(connection_string).map_err(|error| {
            DatabaseDefect::caused_by("the Hyperdrive connection string does not parse", error)
        })?;
        let host = match config.get_hosts().first() {
            Some(tokio_postgres::config::Host::Tcp(host)) => host.clone(),
            _ => {
                return Err(DatabaseFailure::defect(
                    "no TCP host in the connection string",
                ));
            }
        };
        let port = config.get_ports().first().copied().unwrap_or(5432);
        Ok(Self { host, port, config })
    }
}

impl Connect for HyperdriveConnect {
    fn connect(&self) -> ConnectFuture {
        let socket = Socket::builder()
            .connect(self.host.clone(), self.port)
            .map_err(|error| ConnectError::Socket(error.to_string()));
        let config = self.config.clone();
        Box::pin(SendFuture::new(async move {
            let (client, connection) = config.connect_raw(socket?, PassthroughTls).await?;
            worker::wasm_bindgen_futures::spawn_local(async move {
                if let Err(error) = connection.await {
                    tracing::error!(%error, "the database connection failed");
                }
            });
            Ok(client)
        }))
    }
}

/// The invocation's database: a pool of at most two connections through Hyperdrive, which pools
/// in transaction mode itself.
pub fn connect_database(connection_string: &str) -> Result<Database, DatabaseFailure> {
    let connect = HyperdriveConnect::new(connection_string)?;
    Database::connect_with(
        &database::Config::new(connection_string).behind_transaction_pooler(true),
        Arc::new(connect),
    )
}
