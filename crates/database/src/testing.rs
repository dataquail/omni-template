//! The integration-test database: under nextest, one of a pool of slot databases cloned from a
//! template migrated once per run, held by one test process at a time; a hard failure when it is
//! missing, unreachable or not a test database, never a skip.

use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::OnceCell;
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

use crate::client::Database;
use crate::config::Config;
use crate::identifier::identifier;
use crate::migrator::reset_and_migrate;

pub const TEST_DATABASE_URL_VARIABLE: &str = "DATABASE_URL_TEST";

const NEXTEST_RUN_VARIABLE: &str = "NEXTEST_RUN_ID";
const READY: &str = "ready";
const CLONE: &str = "clone";
const STALE_AFTER: Duration = Duration::from_secs(2 * 60 * 60);
const TEMPLATE_WAIT: Duration = Duration::from_secs(120);
const CLONE_ATTEMPTS: u32 = 20;
const MAX_SLOTS: i32 = 256;

static PROVISIONED: OnceCell<()> = OnceCell::const_new();
static PROCESS_DATABASE_NAME: OnceLock<String> = OnceLock::new();
static SLOT_LOCK: OnceLock<Client> = OnceLock::new();

/// This process's test database; `test_database` or `migrate_test_database` provisions it first.
#[expect(
    clippy::panic,
    reason = "naming the test database before it exists is a broken test"
)]
pub fn test_database_config() -> Config {
    let Some(name) = PROCESS_DATABASE_NAME.get() else {
        panic!("call test_database or migrate_test_database before test_database_config");
    };
    base_config().with_database_name(name)
}

/// This process's test database, provisioned and migrated on first use.
pub async fn test_database() -> Database {
    migrate_test_database().await;
    connect(test_database_config())
}

/// The client configured as the Worker runs it behind Hyperdrive.
pub async fn test_pooled_database() -> Database {
    migrate_test_database().await;
    connect(test_database_config().behind_transaction_pooler(true))
}

/// Provisions this process's database, once per process: a slot of the run's template under
/// nextest, a database of its own migrated directly otherwise.
pub async fn migrate_test_database() {
    PROVISIONED
        .get_or_init(|| async {
            let base = base_config();
            let base_name = base_database_name(&base);
            let admin = connect(base.clone());
            sweep_stale_databases(&admin, &base_name).await;
            let name = if std::env::var_os(NEXTEST_RUN_VARIABLE).is_some() {
                let template = format!("{base_name}_t_{}", run_key());
                ensure_template(&admin, &base, &template).await;
                let slot = claim_slot(&base).await;
                let name = format!("{base_name}_s_{}_{slot}", run_key());
                if !database_exists(&admin, &name).await {
                    clone_from(&admin, &template, &name).await;
                }
                name
            } else {
                let suffix: String = Uuid::new_v4()
                    .simple()
                    .to_string()
                    .chars()
                    .take(12)
                    .collect();
                let name = format!("{base_name}_c_{}_{suffix}", run_key());
                create_and_migrate(&admin, &base, &name).await;
                name
            };
            PROCESS_DATABASE_NAME.get_or_init(|| name);
            admin.close();
        })
        .await;
}

/// Empties each schema-qualified table (`"schema.table"`), cascading.
#[expect(
    clippy::panic,
    reason = "a truncate that cannot run is a broken test, not a result"
)]
pub async fn truncate(database: &Database, tables: &[&str]) {
    for table in tables {
        if table.split('.').count() != 2 {
            panic!("UnqualifiedTable: '{table}' must be schema-qualified");
        }

        if let Err(error) = database
            .batch_execute(&format!("TRUNCATE TABLE {} CASCADE", identifier(table)))
            .await
        {
            panic!("could not truncate {table}: {error}");
        }
    }
}

/// `DATABASE_URL_TEST`, refused unless the database it names contains `test`.
#[expect(
    clippy::panic,
    reason = "a misconfigured test database fails the whole run"
)]
fn base_config() -> Config {
    let Ok(url) = std::env::var(TEST_DATABASE_URL_VARIABLE) else {
        panic!("{TEST_DATABASE_URL_VARIABLE} must be set to run the integration suite");
    };

    let config = Config::new(url).ssl(false);
    let name = base_database_name(&config);

    if !name.to_lowercase().contains("test") {
        panic!(
            "refusing to operate on '{name}' — {TEST_DATABASE_URL_VARIABLE} name must contain 'test'"
        );
    }

    config
}

fn base_database_name(config: &Config) -> String {
    config.database_name().unwrap_or_default()
}

fn run_key() -> String {
    match std::env::var(NEXTEST_RUN_VARIABLE) {
        Ok(run) => run.chars().filter(|c| *c != '-').take(12).collect(),
        Err(_) => format!("p{}", std::process::id()),
    }
}

/// Holds the first free slot's session advisory lock on a connection kept open until the
/// process exits, so no other test process takes the same slot meanwhile.
#[expect(
    clippy::panic,
    reason = "a test process that cannot claim a slot fails the whole run"
)]
async fn claim_slot(base: &Config) -> i32 {
    let (client, connection) = match tokio_postgres::connect(&base.driver_url(), NoTls).await {
        Ok(connected) => connected,
        Err(error) => panic!("the test database does not connect: {error}"),
    };
    tokio::spawn(connection);
    let run = run_lock_class();
    let deadline = tokio::time::Instant::now() + TEMPLATE_WAIT;
    loop {
        for slot in 0..MAX_SLOTS {
            let claimed = client
                .query_one("SELECT pg_try_advisory_lock($1, $2)", &[&run, &slot])
                .await
                .is_ok_and(|row| row.get::<_, bool>(0));
            if claimed {
                SLOT_LOCK.get_or_init(|| client);
                return slot;
            }
        }
        if tokio::time::Instant::now() > deadline {
            panic!("no free test database slot within {TEMPLATE_WAIT:?}");
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn run_lock_class() -> i32 {
    run_key().bytes().fold(0_i32, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(i32::from(byte))
    })
}

async fn database_exists(admin: &Database, name: &str) -> bool {
    admin
        .exec("SELECT 1 FROM pg_database WHERE datname = $1", &[&name])
        .await
        .is_ok_and(|rows| rows > 0)
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[expect(
    clippy::panic,
    reason = "a template that never becomes ready fails the whole run"
)]
async fn ensure_template(admin: &Database, base: &Config, template: &str) {
    let created = admin
        .batch_execute(&format!("CREATE DATABASE {}", identifier(template)))
        .await
        .is_ok();

    if created {
        migrate(base, template).await;
        mark(admin, template, READY).await;
        return;
    }

    let deadline = tokio::time::Instant::now() + TEMPLATE_WAIT;
    while !is_marked(admin, template, READY).await {
        if tokio::time::Instant::now() > deadline {
            panic!("the test template {template} was not ready within {TEMPLATE_WAIT:?}");
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[expect(
    clippy::panic,
    reason = "a test database that cannot be cloned fails the whole run"
)]
async fn clone_from(admin: &Database, template: &str, name: &str) {
    let statement = format!(
        "CREATE DATABASE {} TEMPLATE {}",
        identifier(name),
        identifier(template)
    );
    let mut attempt = 0;
    loop {
        match admin.batch_execute(&statement).await {
            Ok(()) => break,
            Err(error) if attempt + 1 >= CLONE_ATTEMPTS => {
                panic!("could not clone {template} into {name}: {error}")
            }
            Err(_) => {
                attempt += 1;
                tokio::time::sleep(Duration::from_millis(50 * u64::from(attempt))).await;
            }
        }
    }
    mark(admin, name, CLONE).await;
}

#[expect(
    clippy::panic,
    reason = "a test database that cannot be created fails the whole run"
)]
async fn create_and_migrate(admin: &Database, base: &Config, name: &str) {
    if let Err(error) = admin
        .batch_execute(&format!("CREATE DATABASE {}", identifier(name)))
        .await
    {
        panic!("could not create the test database {name}: {error}");
    }
    migrate(base, name).await;
    mark(admin, name, CLONE).await;
}

#[expect(
    clippy::panic,
    reason = "an unmigratable test database fails the whole run"
)]
async fn migrate(base: &Config, name: &str) {
    let database = connect(base.with_database_name(name));
    if let Err(error) = reset_and_migrate(&database).await {
        panic!("the test database {name} does not migrate: {error}");
    }
    database.close();
}

#[expect(
    clippy::panic,
    reason = "an unmarked test database is never swept and never becomes ready"
)]
async fn mark(admin: &Database, name: &str, state: &str) {
    let comment = format!("{state}:{}", now_seconds());
    if let Err(error) = admin
        .batch_execute(&format!(
            "COMMENT ON DATABASE {} IS '{comment}'",
            identifier(name)
        ))
        .await
    {
        panic!("could not mark the test database {name}: {error}");
    }
}

async fn is_marked(admin: &Database, name: &str, state: &str) -> bool {
    let pattern = format!("{state}:%");
    admin
        .exec(
            "SELECT 1 FROM pg_database WHERE datname = $1 AND shobj_description(oid, 'pg_database') LIKE $2",
            &[&name, &pattern],
        )
        .await
        .is_ok_and(|rows| rows > 0)
}

/// Drops the templates and clones of earlier runs once they are older than any run in flight.
async fn sweep_stale_databases(admin: &Database, base: &str) {
    let Ok(databases) = admin
        .rows::<(String, Option<String>)>(
            "SELECT datname, shobj_description(oid, 'pg_database') FROM pg_database",
            &[],
        )
        .await
    else {
        return;
    };
    let cutoff = now_seconds().saturating_sub(STALE_AFTER.as_secs());
    let owned = |name: &str| {
        ["_c_", "_s_", "_t_"]
            .iter()
            .any(|kind| name.starts_with(&format!("{base}{kind}")))
    };
    for (name, comment) in databases {
        let marked_at = comment
            .as_deref()
            .and_then(|text| text.split_once(':'))
            .and_then(|(_, seconds)| seconds.parse::<u64>().ok());
        if owned(&name) && marked_at.is_some_and(|seconds| seconds < cutoff) {
            drop_database(admin, &name).await;
        }
    }
}

/// Best effort: a database that cannot be dropped now is swept again by the next run.
async fn drop_database(admin: &Database, name: &str) {
    admin
        .batch_execute(&format!(
            "DROP DATABASE IF EXISTS {} WITH (FORCE)",
            identifier(name)
        ))
        .await
        .unwrap_or_default();
}

#[expect(
    clippy::panic,
    reason = "an unusable test database URL fails the whole run"
)]
fn connect(config: Config) -> Database {
    match Database::connect(&config) {
        Ok(database) => database,
        Err(error) => panic!("the test database does not connect: {error}"),
    }
}
