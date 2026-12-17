#![forbid(unsafe_code)]
//! This application's database: omni-postgres (re-exported whole, so the app names one crate for
//! Postgres), the read-model rows, and the app's migrations.

pub mod migrator;
pub mod rows;
#[cfg(feature = "testing")]
pub mod testing;

#[cfg(feature = "sockets")]
pub use omni_postgres::SocketConnect;
pub use omni_postgres::{
    ColumnMap, Config, Connect, ConnectError, ConnectFuture, ConnectionScope, Database,
    DatabaseDefect, DatabaseError, DatabaseErrorKind, DatabaseFailure, DatabaseUnavailable,
    FromRow, FromSql, Jsonb, PgError, PoolSettings, Row, Savepoint, SqlParam, SqlValue,
    StatementMode, StaticPgType, TextArray, ToSql, Transaction, Type, UnmappedCriteriaField,
    UuidArray, WhereFragment, criteria_to_where, identifier, impl_from_row, jsonb, map_pool_error,
    map_sql_error, requires_tls, text_array, translate_database_errors,
    translate_persistence_unavailable, uuid_array,
};

#[cfg(test)]
mod decode_integration_test;
#[cfg(test)]
mod migrator_integration_test;
#[cfg(test)]
mod migrator_test;
