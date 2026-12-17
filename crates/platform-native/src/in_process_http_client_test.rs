use axum::http::{Request, StatusCode};
use platform_infra::config::{Config, Redacted};
use pretty_assertions::assert_eq;

use crate::{HostError, in_process_http_client};

fn config(database_url: &str) -> Config {
    let mut config = Config::for_tests();
    config.database_url = Redacted::new(database_url);
    config
}

#[tokio::test]
async fn composes_the_application_without_opening_a_connection_until_a_statement_runs() {
    let client = in_process_http_client(config("postgres://nobody@127.0.0.1:1/omni")).unwrap();

    let response = client
        .fetch(
            Request::get("http://in-process/healthz")
                .body(Vec::new())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(
        (response.status(), response.into_body()),
        (StatusCode::OK, b"ok".to_vec())
    );
}

#[tokio::test]
async fn a_database_url_that_does_not_parse_is_a_database_error() {
    let refused = in_process_http_client(config("not a url"));

    assert!(
        matches!(refused, Err(HostError::Database(_))),
        "{:?}",
        refused.err()
    );
}
