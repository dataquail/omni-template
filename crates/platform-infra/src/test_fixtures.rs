use database::Database;
use database::testing::{test_database, truncate};

pub(crate) async fn emptied(tables: &[&str]) -> Database {
    let database = test_database().await;
    truncate(&database, tables).await;
    database
}
