use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use contracts::cli_auth::{DeviceTokenResponse, TokenType};
use contracts::cli_organization::CliOrganization;
use contracts::cli_todos::CliTodo;
use contracts::ids::{OrganizationId, TodoId};
use http::{Request, Response};
use omni_runtime::{HttpClient, HttpClientError};
use pretty_assertions::assert_eq;
use uuid::Uuid;

use crate::client::{fill_path, find_endpoint};
use crate::{Client, ClientError};

#[derive(Debug, Clone, PartialEq, Eq)]
struct Sent {
    method: String,
    uri: String,
    authorization: Option<String>,
    content_type: Option<String>,
    body: String,
}

/// Answers every request with one canned response and remembers what it was sent.
struct CannedHttp {
    status: u16,
    body: String,
    sent: Mutex<Vec<Sent>>,
}

impl CannedHttp {
    fn answering(status: u16, body: &str) -> Arc<Self> {
        Arc::new(Self {
            status,
            body: body.to_owned(),
            sent: Mutex::new(Vec::new()),
        })
    }

    fn last(&self) -> Sent {
        self.sent
            .lock()
            .unwrap()
            .last()
            .cloned()
            .expect("a request was sent")
    }
}

#[async_trait]
impl HttpClient for CannedHttp {
    async fn fetch(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, HttpClientError> {
        let header = |name: http::HeaderName| {
            request
                .headers()
                .get(name)
                .map(|value| value.to_str().unwrap().to_owned())
        };
        self.sent.lock().unwrap().push(Sent {
            method: request.method().to_string(),
            uri: request.uri().to_string(),
            authorization: header(http::header::AUTHORIZATION),
            content_type: header(http::header::CONTENT_TYPE),
            body: String::from_utf8(request.body().clone()).unwrap(),
        });
        Ok(Response::builder()
            .status(self.status)
            .body(self.body.clone().into_bytes())
            .unwrap())
    }
}

struct Unreachable;

#[async_trait]
impl HttpClient for Unreachable {
    async fn fetch(&self, _: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, HttpClientError> {
        Err(HttpClientError {
            message: "connection refused".to_owned(),
        })
    }
}

const ORG: &str = "0191d2a4-1111-7000-8000-000000000001";
const TODO: &str = "0191d2a4-2222-7000-8000-000000000002";

fn org() -> OrganizationId {
    ORG.parse().unwrap()
}

fn todo() -> TodoId {
    TODO.parse().unwrap()
}

fn client(http: &Arc<CannedHttp>) -> Client {
    Client::new(Arc::<CannedHttp>::clone(http), "http://api.test/").with_token("pat_secret")
}

#[tokio::test]
async fn lists_my_organizations_with_the_bearer_token() {
    let http = CannedHttp::answering(
        200,
        &format!(r#"[{{"id":"{ORG}","name":"Acme","isAdmin":true}}]"#),
    );

    let organizations = client(&http).list_my_organizations().await;

    assert_eq!(
        organizations,
        Ok(vec![CliOrganization {
            id: org(),
            name: "Acme".to_owned(),
            is_admin: true,
        }])
    );
    assert_eq!(
        http.last(),
        Sent {
            method: "GET".to_owned(),
            uri: "http://api.test/cli/orgs".to_owned(),
            authorization: Some("Bearer pat_secret".to_owned()),
            content_type: None,
            body: String::new(),
        }
    );
}

#[tokio::test]
async fn lists_an_organizations_todos_at_its_path() {
    let http = CannedHttp::answering(
        200,
        &format!(r#"[{{"id":"{TODO}","title":"Ship","completed":false}}]"#),
    );

    let todos = client(&http).list_todos(org()).await;

    assert_eq!(
        todos,
        Ok(vec![CliTodo {
            id: todo(),
            title: "Ship".to_owned(),
            completed: false,
        }])
    );
    assert_eq!(
        http.last().uri,
        format!("http://api.test/cli/orgs/{ORG}/todos")
    );
}

#[tokio::test]
async fn creates_a_todo_with_a_json_payload() {
    let http = CannedHttp::answering(
        200,
        &format!(r#"{{"id":"{TODO}","title":"Ship","completed":false}}"#),
    );

    let created = client(&http).create_todo(org(), "Ship").await;

    assert_eq!(created.map(|todo| todo.title), Ok("Ship".to_owned()));
    let sent = http.last();
    assert_eq!(
        (
            sent.method.as_str(),
            sent.content_type.as_deref(),
            sent.body.as_str()
        ),
        ("POST", Some("application/json"), r#"{"title":"Ship"}"#)
    );
}

#[tokio::test]
async fn completes_a_todo_at_its_path() {
    let http = CannedHttp::answering(
        200,
        &format!(r#"{{"id":"{TODO}","title":"Ship","completed":true}}"#),
    );

    let completed = client(&http).complete_todo(org(), todo()).await;

    assert_eq!(completed.map(|todo| todo.completed), Ok(true));
    let sent = http.last();
    assert_eq!(
        (sent.method.as_str(), sent.uri),
        (
            "POST",
            format!("http://api.test/cli/orgs/{ORG}/todos/{TODO}/complete")
        )
    );
}

#[tokio::test]
async fn removes_a_todo_and_ignores_the_empty_body() {
    let http = CannedHttp::answering(200, "");

    let removed = client(&http).remove_todo(org(), todo()).await;

    assert_eq!(removed, Ok(()));
    let sent = http.last();
    assert_eq!(
        (sent.method.as_str(), sent.uri),
        (
            "DELETE",
            format!("http://api.test/cli/orgs/{ORG}/todos/{TODO}")
        )
    );
}

#[tokio::test]
async fn starts_a_device_grant_without_a_token() {
    let http = CannedHttp::answering(
        200,
        r#"{"device_code":"dc","user_code":"ABCD-EFGH","verification_uri":"http://app/device","verification_uri_complete":"http://app/device?code=ABCD-EFGH","interval":5,"expires_in":600}"#,
    );

    let started = Client::new(Arc::<CannedHttp>::clone(&http), "http://api.test")
        .device_start()
        .await
        .unwrap();

    assert_eq!(
        (started.user_code.as_str(), started.interval),
        ("ABCD-EFGH", 5)
    );
    let sent = http.last();
    assert_eq!(
        (sent.method.as_str(), sent.uri.as_str(), sent.authorization),
        ("POST", "http://api.test/cli/device/start", None)
    );
}

#[tokio::test]
async fn exchanges_a_device_code_for_a_token() {
    let http = CannedHttp::answering(
        200,
        r#"{"access_token":"pat_new","token_type":"Bearer","expires_at":null}"#,
    );

    let token = Client::new(Arc::<CannedHttp>::clone(&http), "http://api.test")
        .device_token("dc")
        .await;

    assert_eq!(
        token,
        Ok(DeviceTokenResponse {
            access_token: "pat_new".to_owned(),
            token_type: TokenType::Bearer,
            expires_at: None,
        })
    );
    assert_eq!(http.last().body, r#"{"device_code":"dc"}"#);
}

#[tokio::test]
async fn a_tagged_error_body_is_the_contract_error() {
    let http = CannedHttp::answering(
        400,
        r#"{"_tag":"DeviceAuthorizationPending","message":"authorization_pending"}"#,
    );

    let pending = client(&http).device_token("dc").await;

    assert_eq!(
        pending,
        Err(ClientError::Api {
            status: 400,
            tag: "DeviceAuthorizationPending".to_owned(),
            message: "authorization_pending".to_owned(),
        })
    );
}

#[tokio::test]
async fn an_error_status_without_a_tagged_body_is_unexpected() {
    let http = CannedHttp::answering(500, "");

    let failed = client(&http).list_my_organizations().await;

    assert_eq!(failed, Err(ClientError::Unexpected { status: 500 }));
}

#[tokio::test]
async fn a_success_that_does_not_decode_is_a_decode_error() {
    let http = CannedHttp::answering(200, "{}");

    let failed = client(&http).list_my_organizations().await;

    assert!(matches!(failed, Err(ClientError::Decode(_))), "{failed:?}");
}

#[tokio::test]
async fn a_transport_failure_names_the_server() {
    let failed = Client::new(Arc::new(Unreachable), "http://api.test")
        .list_my_organizations()
        .await;

    assert_eq!(
        failed,
        Err(ClientError::Unreachable {
            base_url: "http://api.test".to_owned(),
            reason: "connection refused".to_owned(),
        })
    );
}

#[tokio::test]
async fn a_base_url_that_is_not_a_uri_fails_to_build_the_request() {
    let http = CannedHttp::answering(200, "[]");

    let failed = Client::new(http, "not a url").list_my_organizations().await;

    assert!(
        matches!(failed, Err(ClientError::InvalidRequest(_))),
        "{failed:?}"
    );
}

#[test]
fn the_base_url_loses_its_trailing_slash() {
    let client = Client::new(Arc::new(Unreachable), "http://api.test/");

    assert_eq!(client.base_url(), "http://api.test");
}

#[test]
fn fills_each_named_segment_and_leaves_an_unknown_one() {
    let id = Uuid::nil().to_string();

    let path = fill_path("/cli/orgs/:orgId/todos/:id", &[("orgId", id.clone())]);

    assert_eq!(path, format!("/cli/orgs/{id}/todos/:id"));
}

#[test]
fn an_endpoint_the_contracts_do_not_declare_is_refused() {
    assert_eq!(
        find_endpoint("cliTodos", "archive").map(|endpoint| endpoint.path),
        Err(ClientError::InvalidRequest(
            "no endpoint cliTodos.archive".to_owned()
        ))
    );
}
