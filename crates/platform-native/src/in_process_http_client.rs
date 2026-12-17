use std::sync::Arc;

use async_trait::async_trait;
use axum::body::{Body, to_bytes};
use axum::http::{Request, Response};
use database::requires_tls;
use platform_infra::config::Config;
use platform_infra::runtime::{HttpClient, HttpClientError};
use runtime::ReqwestHttpClient;
use tower::ServiceExt;

use crate::{HostError, NativeHost, compose_in_process};

/// The client crate's in-process transport (ADR-0047): each request goes through the composed
/// router in memory, so authentication, authorization and the contract mapping are production's.
pub struct InProcessHttpClient {
    host: NativeHost,
}

impl InProcessHttpClient {
    pub fn new(host: NativeHost) -> Self {
        Self { host }
    }
}

#[async_trait]
impl HttpClient for InProcessHttpClient {
    async fn fetch(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, HttpClientError> {
        let response = self
            .host
            .router
            .clone()
            .oneshot(request.map(Body::from))
            .await
            .unwrap_or_else(|never| match never {});
        let (parts, body) = response.into_parts();
        let body = to_bytes(body, usize::MAX)
            .await
            .map_err(|error| HttpClientError {
                message: error.to_string(),
            })?;
        // A process that exits after one call must not drop the work the call scheduled.
        self.host.application.execution_context.drain().await;
        Ok(Response::from_parts(parts, body.to_vec()))
    }
}

/// The application composed over `config`'s database, as the in-process transport.
pub fn in_process_http_client(config: Config) -> Result<Arc<dyn HttpClient>, HostError> {
    let url = config.database_url.expose().to_owned();
    let database =
        runtime::connect_database(&database::Config::new(url.clone()).ssl(requires_tls(&url)))
            .map_err(|error| HostError::Database(error.to_string()))?;
    let http: Arc<dyn HttpClient> = Arc::new(ReqwestHttpClient::new()?);
    let host = compose_in_process(config, database, http)?;
    Ok(Arc::new(InProcessHttpClient::new(host)))
}
