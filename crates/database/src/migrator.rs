use omni_postgres::Database;
pub use omni_postgres::migrator::{Migration, MigrationError, MigrationSet};

/// ADR-0020: each module owns a schema named after its folder, plus the shared `platform` schema.
pub const MODULE_SCHEMAS: [&str; 7] = [
    "user",
    "todos",
    "wallet",
    "auth",
    "platform",
    "organization",
    "billing",
];

/// Shared with the TypeScript migrator, so a database it migrated is up to date here.
pub const HISTORY_TABLE: &str = "effect_sql_migrations";

macro_rules! migrations {
    ($($id:literal $prefix:literal $name:literal),* $(,)?) => {
        &[$(Migration {
            id: $id,
            name: $name,
            sql: include_str!(concat!("../migrations/", $prefix, "_", $name, ".sql")),
        }),*]
    };
}

pub const MIGRATIONS: &[Migration] = migrations![
    1 "0001" "create_schema_user",
    2 "0002" "create_schema_organization",
    3 "0003" "create_schema_todos",
    4 "0004" "create_schema_wallet",
    5 "0005" "create_schema_auth",
    6 "0006" "create_schema_platform",
    7 "0007" "create_table_user_users",
    8 "0008" "create_table_organization_organizations",
    9 "0009" "create_table_todos_todos",
    10 "0010" "create_table_wallet_wallets",
    11 "0011" "create_table_organization_memberships",
    12 "0012" "create_table_organization_invitations",
    13 "0013" "create_table_organization_organization_roles",
    14 "0014" "create_table_auth_auth_identities",
    15 "0015" "create_table_auth_sessions",
    16 "0016" "create_table_platform_roles",
    17 "0017" "create_schema_billing",
    18 "0018" "create_table_billing_subscriptions",
    19 "0019" "create_table_billing_webhook_events",
    20 "0020" "user_users_address_nullable",
    21 "0021" "create_table_auth_api_tokens",
    22 "0022" "create_table_auth_device_grants",
    23 "0023" "create_table_platform_event_outbox",
    24 "0024" "auth_identities_provider_better_auth",
    25 "0025" "create_table_platform_mail_daily_counts",
    26 "0026" "create_table_platform_event_queue",
];

/// This application's migrations, recorded where the TypeScript migrator recorded them.
pub static MIGRATION_SET: MigrationSet =
    MigrationSet::new(MIGRATIONS, &MODULE_SCHEMAS).with_history_table(HISTORY_TABLE);

/// Applies every migration above the recorded high-water mark, all in one transaction.
pub async fn run_migrations(
    database: &Database,
) -> Result<Vec<(i32, &'static str)>, MigrationError> {
    omni_postgres::migrator::run_migrations(database, &MIGRATION_SET).await
}

/// Test replay: drops every module schema and the history, then applies everything.
pub async fn reset_and_migrate(
    database: &Database,
) -> Result<Vec<(i32, &'static str)>, MigrationError> {
    omni_postgres::migrator::reset_and_migrate(database, &MIGRATION_SET).await
}
