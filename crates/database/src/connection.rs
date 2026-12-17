//! Where a statement's connection comes from: a pool over clients a `Connect` opens. The host
//! decides how — tokio's sockets in a process (the `sockets` feature), a socket to Hyperdrive in
//! a Worker.

use std::collections::HashMap;
use std::future::Future;
use std::ops::Deref;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};

use deadpool::managed::{self, Metrics, RecycleError, RecycleResult};
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Statement};

use crate::error::{DatabaseFailure, DatabaseUnavailable, map_sql_error};

/// Why a connection could not be opened: the socket itself, or the Postgres handshake.
#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    #[error("the socket did not open: {0}")]
    Socket(String),
    #[error(transparent)]
    Postgres(#[from] tokio_postgres::Error),
}

pub type ConnectFuture = Pin<Box<dyn Future<Output = Result<Client, ConnectError>> + Send>>;

/// Opens one connection; whoever implements it drives the driver's `Connection` itself.
pub trait Connect: Send + Sync + 'static {
    fn connect(&self) -> ConnectFuture;
}

type StatementKey = (String, Vec<Type>);

/// A client and the statements prepared on it, so a cached statement is parsed once per
/// connection.
pub(crate) struct Connection {
    client: Client,
    statements: Mutex<HashMap<StatementKey, Statement>>,
}

impl Connection {
    fn new(client: Client) -> Self {
        Self {
            client,
            statements: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) async fn prepare_cached(
        &self,
        sql: &str,
        types: &[Type],
    ) -> Result<Statement, tokio_postgres::Error> {
        let key = (sql.to_owned(), types.to_vec());
        if let Some(statement) = self.cached(&key) {
            return Ok(statement);
        }
        let statement = self.client.prepare_typed(sql, types).await?;
        self.statements
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, statement.clone());
        Ok(statement)
    }

    fn cached(&self, key: &StatementKey) -> Option<Statement> {
        self.statements
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .cloned()
    }
}

impl Deref for Connection {
    type Target = Client;

    fn deref(&self) -> &Client {
        &self.client
    }
}

pub(crate) struct Manager {
    pub(crate) connect: Arc<dyn Connect>,
}

impl managed::Manager for Manager {
    type Type = Connection;
    type Error = ConnectError;

    async fn create(&self) -> Result<Connection, ConnectError> {
        self.connect.connect().await.map(Connection::new)
    }

    async fn recycle(
        &self,
        connection: &mut Connection,
        _: &Metrics,
    ) -> RecycleResult<ConnectError> {
        if connection.is_closed() {
            return Err(RecycleError::message("the connection is closed"));
        }
        Ok(())
    }
}

pub(crate) type Pool = managed::Pool<Manager>;
pub(crate) type Pooled = managed::Object<Manager>;
pub(crate) type PoolError = managed::PoolError<ConnectError>;

pub(crate) fn map_backend_error(error: ConnectError) -> DatabaseFailure {
    match error {
        ConnectError::Postgres(error) => map_sql_error(error),
        ConnectError::Socket(message) => {
            DatabaseFailure::Unavailable(DatabaseUnavailable::new(message))
        }
    }
}

/// Closes the connection instead of returning it to the pool.
pub(crate) fn discard(connection: Pooled) {
    drop(managed::Object::take(connection));
}
