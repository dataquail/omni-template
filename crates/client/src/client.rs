use std::sync::Arc;

use contracts::cli_auth::{DeviceStartResponse, DeviceTokenPayload, DeviceTokenResponse};
use contracts::cli_organization::CliOrganization;
use contracts::cli_todos::{CliCreateTodoPayload, CliTodo};
use contracts::endpoints::{self, Endpoint};
use contracts::ids::{OrganizationId, TodoId};
use http::{Request, header};
use omni_runtime::HttpClient;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::client_error::ClientError;

/// One call: the endpoint `group.name`, its path parameters and its JSON payload.
struct Call {
    group: &'static str,
    name: &'static str,
    params: Vec<(&'static str, String)>,
    payload: Option<Vec<u8>>,
}

impl Call {
    fn to(group: &'static str, name: &'static str) -> Self {
        Self {
            group,
            name,
            params: Vec::new(),
            payload: None,
        }
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "a builder argument reads `.param(\"id\", organization_id)`, as `impl Into<String>` would"
    )]
    fn param(mut self, name: &'static str, value: impl ToString) -> Self {
        self.params.push((name, value.to_string()));
        self
    }

    fn payload(self, payload: &impl Serialize) -> Result<Self, ClientError> {
        let body = serde_json::to_vec(payload)
            .map_err(|error| ClientError::InvalidRequest(error.to_string()))?;
        Ok(Self {
            payload: Some(body),
            ..self
        })
    }
}

pub(crate) fn find_endpoint(
    group: &'static str,
    name: &'static str,
) -> Result<&'static Endpoint, ClientError> {
    endpoints::find(group, name)
        .ok_or_else(|| ClientError::InvalidRequest(format!("no endpoint {group}.{name}")))
}

/// The endpoint's path template with each `:name` segment replaced by its parameter.
pub(crate) fn fill_path(template: &str, params: &[(&'static str, String)]) -> String {
    template
        .split('/')
        .map(|segment| {
            segment
                .strip_prefix(':')
                .and_then(|name| params.iter().find(|(key, _)| *key == name))
                .map_or(segment, |(_, value)| value.as_str())
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// The typed `CliApi`: each method is one endpoint of the contracts' table, answering with its
/// decoded success or a [`ClientError`].
#[derive(Clone)]
pub struct Client {
    http: Arc<dyn HttpClient>,
    base_url: String,
    token: Option<String>,
}

impl Client {
    pub fn new(http: Arc<dyn HttpClient>, base_url: impl Into<String>) -> Self {
        Self {
            http,
            base_url: base_url.into().trim_end_matches('/').to_owned(),
            token: None,
        }
    }

    /// Sends `Authorization: Bearer <token>` with every request.
    #[must_use]
    pub fn with_token(self, token: impl Into<String>) -> Self {
        Self {
            token: Some(token.into()),
            ..self
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Starts a device grant: the codes, and the URL the user opens to approve it.
    pub async fn device_start(&self) -> Result<DeviceStartResponse, ClientError> {
        self.json(Call::to("cliAuth", "deviceStart")).await
    }

    /// Exchanges an approved device code for a bearer token; `DeviceAuthorizationPending` until
    /// the user approves.
    pub async fn device_token(
        &self,
        device_code: &str,
    ) -> Result<DeviceTokenResponse, ClientError> {
        let payload = DeviceTokenPayload {
            device_code: device_code.to_owned(),
        };
        self.json(Call::to("cliAuth", "deviceToken").payload(&payload)?)
            .await
    }

    pub async fn list_my_organizations(&self) -> Result<Vec<CliOrganization>, ClientError> {
        self.json(Call::to("cliOrganization", "listMine")).await
    }

    pub async fn list_todos(&self, org: OrganizationId) -> Result<Vec<CliTodo>, ClientError> {
        self.json(Call::to("cliTodos", "list").param("orgId", org))
            .await
    }

    pub async fn create_todo(
        &self,
        org: OrganizationId,
        title: &str,
    ) -> Result<CliTodo, ClientError> {
        let payload = CliCreateTodoPayload {
            title: title.to_owned(),
        };
        self.json(
            Call::to("cliTodos", "create")
                .param("orgId", org)
                .payload(&payload)?,
        )
        .await
    }

    pub async fn complete_todo(
        &self,
        org: OrganizationId,
        todo: TodoId,
    ) -> Result<CliTodo, ClientError> {
        self.json(
            Call::to("cliTodos", "complete")
                .param("orgId", org)
                .param("id", todo),
        )
        .await
    }

    pub async fn remove_todo(&self, org: OrganizationId, todo: TodoId) -> Result<(), ClientError> {
        self.send(
            Call::to("cliTodos", "remove")
                .param("orgId", org)
                .param("id", todo),
        )
        .await
        .map(drop)
    }

    async fn json<T: DeserializeOwned>(&self, call: Call) -> Result<T, ClientError> {
        let body = self.send(call).await?;
        serde_json::from_slice(&body).map_err(|error| ClientError::Decode(error.to_string()))
    }

    /// The success body, or the error the response declares.
    async fn send(&self, call: Call) -> Result<Vec<u8>, ClientError> {
        let request = self.request(call)?;
        let response =
            self.http
                .fetch(request)
                .await
                .map_err(|error| ClientError::Unreachable {
                    base_url: self.base_url.clone(),
                    reason: error.message,
                })?;
        let status = response.status();
        let body = response.into_body();
        if status.is_success() {
            Ok(body)
        } else {
            Err(ClientError::from_error_response(status.as_u16(), &body))
        }
    }

    fn request(&self, call: Call) -> Result<Request<Vec<u8>>, ClientError> {
        let endpoint = find_endpoint(call.group, call.name)?;
        let url = format!(
            "{}{}",
            self.base_url,
            fill_path(endpoint.path, &call.params)
        );
        let mut builder = Request::builder()
            .method(endpoint.method.as_str())
            .uri(url)
            .header(header::ACCEPT, "application/json");
        if call.payload.is_some() {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
        }
        if let Some(token) = &self.token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        builder
            .body(call.payload.unwrap_or_default())
            .map_err(|error| ClientError::InvalidRequest(error.to_string()))
    }
}
