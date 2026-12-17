use std::sync::Arc;

use client::Client;
use database::Database;
use database::testing::{test_database, truncate};
use omni_runtime::ReqwestHttpClient;
use platform_infra::config::Config;
use platform_native::{InProcessHttpClient, compose_in_process};
use pretty_assertions::assert_eq;
use uuid::Uuid;

use crate::testing::{FakeServer, Session};

const TOKEN: &str = "pat_cli_in_process_integration";

async fn seeded_database() -> (Database, Uuid) {
    let database = test_database().await;
    truncate(
        &database,
        &[
            "user.users",
            "organization.organizations",
            "auth.api_tokens",
            "todos.todos",
        ],
    )
    .await;
    let (user, organization, token) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let statements: [(&str, &[&dyn database::SqlParam]); 4] = [
        (
            r#"INSERT INTO "user".users (id, email, country, street, postal_code)
               VALUES ($1, 'cli@test.local', 'USA', '1 St', '00000')"#,
            &[&user],
        ),
        (
            "INSERT INTO organization.organizations (id, name) VALUES ($1, 'Acme')",
            &[&organization],
        ),
        (
            "INSERT INTO organization.memberships (user_id, organization_id) VALUES ($1, $2)",
            &[&user, &organization],
        ),
        (
            "INSERT INTO auth.api_tokens (id, user_id, token_hash, prefix, label, expires_at)
             VALUES ($1, $2, encode(sha256(convert_to($3, 'UTF8')), 'hex'), 'pat_cli', 'cli',
                     now() + interval '1 day')",
            &[&token, &user, &TOKEN],
        ),
    ];
    for (sql, params) in statements {
        database.exec(sql, params).await.unwrap();
    }
    (database, organization)
}

#[tokio::test]
async fn the_commands_run_against_the_application_in_process() {
    let (database, organization) = seeded_database().await;
    let host = compose_in_process(
        Config::for_tests(),
        database,
        Arc::new(ReqwestHttpClient::new().unwrap()),
    )
    .unwrap();
    let mut session = Session::new(FakeServer::new());
    session.context.client = Client::new(
        Arc::new(InProcessHttpClient::new(host)),
        "http://in-process",
    );
    session.context.credentials.save_token(TOKEN).unwrap();
    let org = organization.to_string();

    let set = session.run(&["config", "set-org", &org]).await;
    let created = session.run(&["--json", "todos", "create", "Ship it"]).await;
    let listed = session.run(&["todos", "list"]).await;
    let organizations = session.run(&["orgs", "list"]).await;

    assert!(set.ok, "{set:?}");
    let todo: serde_json::Value = serde_json::from_str(&created.stdout).unwrap();
    assert_eq!(
        (todo["title"].as_str(), todo["completed"].as_bool()),
        (Some("Ship it"), Some(false))
    );
    assert_eq!(
        listed.stdout,
        format!("[ ] {}  Ship it\n", todo["id"].as_str().unwrap())
    );
    assert_eq!(organizations.stdout, format!("{org}  Acme\n"));
}
