//! The integration-test database, migrated with this application's migrations.

use omni_postgres::Database;
pub use omni_postgres::testing::{TEST_DATABASE_URL_VARIABLE, test_database_config, truncate};

use crate::migrator::MIGRATION_SET;

/// This process's test database, provisioned and migrated on first use.
pub async fn test_database() -> Database {
    omni_postgres::testing::test_database(&MIGRATION_SET).await
}

/// The client configured as the Worker runs it behind Hyperdrive.
pub async fn test_pooled_database() -> Database {
    omni_postgres::testing::test_pooled_database(&MIGRATION_SET).await
}

/// Provisions this process's database, once per process.
pub async fn migrate_test_database() {
    omni_postgres::testing::migrate_test_database(&MIGRATION_SET).await;
}
