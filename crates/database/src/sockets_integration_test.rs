#![cfg(feature = "testing")]

use crate::connection::Connect;
use crate::sockets::SocketConnect;
use crate::testing::{migrate_test_database, test_database_config};

#[tokio::test]
async fn opens_a_plaintext_connection_that_answers_a_statement() {
    migrate_test_database().await;
    let connect = SocketConnect::new(&test_database_config()).unwrap();

    let client = connect.connect().await.unwrap();
    let row = client.query_one("SELECT 1::int4", &[]).await.unwrap();

    assert_eq!(row.get::<_, i32>(0), 1);
}

#[tokio::test]
async fn refuses_a_server_without_tls_when_the_url_asks_for_it() {
    migrate_test_database().await;
    let connect = SocketConnect::new(&test_database_config().ssl(true)).unwrap();

    assert!(connect.connect().await.is_err());
}
