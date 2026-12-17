use async_trait::async_trait;
use http::{Request, Response};

use crate::http_client::{HttpClient, HttpClientError};

#[derive(Debug, Clone)]
pub struct ReqwestHttpClient {
    client: reqwest::Client,
}

impl ReqwestHttpClient {
    pub fn new() -> Result<Self, HttpClientError> {
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map(|client| Self { client })
            .map_err(HttpClientError::unsent)
    }

    /// The reqwest client underneath, for an exporter that speaks reqwest itself.
    pub fn client(&self) -> &reqwest::Client {
        &self.client
    }
}

#[async_trait]
impl HttpClient for ReqwestHttpClient {
    async fn fetch(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, HttpClientError> {
        let request = reqwest::Request::try_from(request.map(reqwest::Body::from))
            .map_err(HttpClientError::unsent)?;
        let response = self
            .client
            .execute(request)
            .await
            .map_err(HttpClientError::unsent)?;
        let mut builder = Response::builder().status(response.status());
        if let Some(headers) = builder.headers_mut() {
            headers.extend(response.headers().clone());
        }
        let body = response.bytes().await.map_err(HttpClientError::unsent)?;
        builder.body(body.to_vec()).map_err(HttpClientError::unsent)
    }
}
