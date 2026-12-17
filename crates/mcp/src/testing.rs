//! A fake server answering by `METHOD path`, and an MCP client connected to the server in memory.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use client::{Client, Credentials, KeychainSecretStore};
use http::{Request, Response};
use keyring_core::mock;
use omni_runtime::{HttpClient, HttpClientError};
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::RunningService;
use rmcp::{RoleClient, ServiceExt};

use crate::OrgMcpServer;

pub(crate) const ORG: &str = "0191d2a4-1111-7000-8000-000000000001";
pub(crate) const TODO: &str = "0191d2a4-2222-7000-8000-000000000002";

#[derive(Default)]
pub(crate) struct FakeServer {
    answers: Mutex<HashMap<String, (u16, String)>>,
    pub(crate) authorizations: Mutex<Vec<Option<String>>>,
}

impl FakeServer {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub(crate) fn answer(self: &Arc<Self>, route: &str, status: u16, body: &str) -> Arc<Self> {
        self.answers
            .lock()
            .unwrap()
            .insert(route.to_owned(), (status, body.to_owned()));
        Arc::clone(self)
    }
}

#[async_trait]
impl HttpClient for FakeServer {
    async fn fetch(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, HttpClientError> {
        self.authorizations.lock().unwrap().push(
            request
                .headers()
                .get(http::header::AUTHORIZATION)
                .map(|value| value.to_str().unwrap().to_owned()),
        );
        let route = format!("{} {}", request.method(), request.uri().path());
        let (status, body) = self
            .answers
            .lock()
            .unwrap()
            .get(&route)
            .cloned()
            .ok_or_else(|| HttpClientError {
                message: format!("no answer for {route}"),
            })?;
        Ok(Response::builder()
            .status(status)
            .body(body.into_bytes())
            .unwrap())
    }
}

pub(crate) fn server(fake: &Arc<FakeServer>, env_token: Option<&str>) -> OrgMcpServer {
    OrgMcpServer::new(
        Client::new(Arc::<FakeServer>::clone(fake), "http://api.test"),
        Credentials::new(
            Arc::new(KeychainSecretStore::over(mock::Store::new().unwrap())),
            None,
            env_token.map(str::to_owned),
        ),
    )
}

/// An MCP client talking to `server` over an in-memory pipe.
pub(crate) async fn connect(server: OrgMcpServer) -> RunningService<RoleClient, ()> {
    let (server_side, client_side) = tokio::io::duplex(64 * 1024);
    tokio::spawn(async move {
        let running = server.serve(server_side).await.unwrap();
        let _ = running.waiting().await;
    });
    ().serve(client_side).await.unwrap()
}

/// The tool's text and whether it is an error result.
pub(crate) async fn call(
    client: &RunningService<RoleClient, ()>,
    tool: &'static str,
    arguments: serde_json::Value,
) -> (bool, String) {
    let mut params = CallToolRequestParams::new(tool);
    if let serde_json::Value::Object(arguments) = arguments {
        params = params.with_arguments(arguments);
    }
    let result: CallToolResult = client.call_tool(params).await.unwrap();
    let text = result
        .content
        .iter()
        .filter_map(|block| block.as_text().map(|text| text.text.clone()))
        .collect::<Vec<_>>()
        .join("\n");
    (result.is_error.unwrap_or(false), text)
}
