use std::sync::Arc;

use client::{Client, ClientError};
use contracts::cli_organization::CliOrganization;
use contracts::ids::OrganizationId;
use database::Database;
use database::testing::{test_database, truncate};
use omni_runtime::ReqwestHttpClient;
use platform_infra::config::Config;
use platform_infra::runtime::HttpClient;
use pretty_assertions::assert_eq;
use tokio::net::TcpListener;
use tokio::sync::watch;
use uuid::Uuid;

use crate::{InProcessHttpClient, Schedule, compose, compose_in_process, serve};

const TOKEN: &str = "pat_in_process_integration_token";

/// A member of one organization, holding the bearer token [`TOKEN`].
struct Seeded {
    organization: OrganizationId,
}

async fn seed(database: &Database) -> Seeded {
    let (user, organization, token_id) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    database
        .exec(
            r#"INSERT INTO "user".users (id, email, country, street, postal_code)
               VALUES ($1, 'in-process@test.local', 'USA', '1 St', '00000')"#,
            &[&user],
        )
        .await
        .unwrap();
    database
        .exec(
            "INSERT INTO organization.organizations (id, name) VALUES ($1, 'Acme')",
            &[&organization],
        )
        .await
        .unwrap();
    database
        .exec(
            "INSERT INTO organization.memberships (user_id, organization_id) VALUES ($1, $2)",
            &[&user, &organization],
        )
        .await
        .unwrap();
    database
        .exec(
            "INSERT INTO auth.api_tokens (id, user_id, token_hash, prefix, label, expires_at)
             VALUES ($1, $2, encode(sha256(convert_to($3, 'UTF8')), 'hex'), 'pat_in_pr', 'test',
                     now() + interval '1 day')",
            &[&token_id, &user, &TOKEN],
        )
        .await
        .unwrap();
    Seeded {
        organization: organization.into(),
    }
}

async fn database() -> Database {
    let database = test_database().await;
    truncate(
        &database,
        &[
            "user.users",
            "organization.organizations",
            "organization.memberships",
            "auth.api_tokens",
            "todos.todos",
            "platform.event_outbox",
            "platform.event_deliveries",
            "platform.event_queue",
        ],
    )
    .await;
    database
}

fn reqwest() -> Arc<dyn HttpClient> {
    Arc::new(ReqwestHttpClient::new().unwrap())
}

fn in_process(database: Database) -> Client {
    let host = compose_in_process(Config::for_tests(), database, reqwest()).unwrap();
    Client::new(
        Arc::new(InProcessHttpClient::new(host)),
        "http://in-process",
    )
}

/// The same calls, in order, as one transcript.
async fn transcript(client: &Client, organization: OrganizationId) -> Vec<String> {
    let created = client.create_todo(organization, "Ship it").await.unwrap();
    let completed = client
        .complete_todo(organization, created.id)
        .await
        .unwrap();
    let listed = client.list_todos(organization).await.unwrap();
    client.remove_todo(organization, created.id).await.unwrap();
    let after = client.list_todos(organization).await.unwrap();
    vec![
        format!("created {} {}", created.title, created.completed),
        format!("completed {}", completed.completed),
        format!("listed {}", listed.len()),
        format!("after removal {}", after.len()),
    ]
}

fn expected_transcript() -> Vec<String> {
    vec![
        "created Ship it false".to_owned(),
        "completed true".to_owned(),
        "listed 1".to_owned(),
        "after removal 0".to_owned(),
    ]
}

#[tokio::test]
async fn the_in_process_transport_authenticates_the_bearer_token_and_runs_the_use_cases() {
    let database = database().await;
    let seeded = seed(&database).await;
    let client = in_process(database).with_token(TOKEN);

    let organizations = client.list_my_organizations().await;
    let transcript = transcript(&client, seeded.organization).await;

    assert_eq!(
        organizations,
        Ok(vec![CliOrganization {
            id: seeded.organization,
            name: "Acme".to_owned(),
            is_admin: false,
        }])
    );
    assert_eq!(transcript, expected_transcript());
}

#[tokio::test]
async fn the_in_process_transport_answers_with_the_contract_errors() {
    let database = database().await;
    let seeded = seed(&database).await;
    let anonymous = in_process(database.clone());
    let member = in_process(database).with_token(TOKEN);

    let unauthorized = anonymous.list_my_organizations().await;
    let missing = member
        .complete_todo(seeded.organization, Uuid::new_v4().into())
        .await;

    assert_eq!(
        unauthorized.map_err(|error| error.tag().map(str::to_owned)),
        Err(Some("Unauthorized".to_owned()))
    );
    assert!(
        matches!(&missing, Err(ClientError::Api { status: 404, tag, .. }) if tag == "CliTodoNotFoundError"),
        "{missing:?}"
    );
}

#[tokio::test]
async fn the_in_process_transport_starts_a_device_grant_against_the_database() {
    let client = in_process(database().await);

    let started = client.device_start().await.unwrap();
    let pending = client.device_token(&started.device_code).await;

    assert_eq!(
        (
            started.verification_uri.as_str(),
            pending.map_err(|error| error.tag().map(str::to_owned))
        ),
        (
            "http://localhost:3000/device",
            Err(Some("DeviceAuthorizationPending".to_owned()))
        )
    );
}

#[tokio::test]
async fn the_http_transport_runs_the_same_calls_against_a_served_host() {
    let database = database().await;
    let seeded = seed(&database).await;
    let host = compose(Config::for_tests(), database, reqwest()).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, shutdown) = watch::channel(false);
    let client = Client::new(reqwest(), format!("http://{address}")).with_token(TOKEN);

    let (served, transcript) =
        tokio::join!(serve(listener, host, Schedule::WORKER, shutdown), async {
            let transcript = transcript(&client, seeded.organization).await;
            stop.send(true).unwrap();
            transcript
        });

    served.unwrap();
    assert_eq!(transcript, expected_transcript());
}
