//! workers-rs marks `Fetcher` and JS futures `Send` only through its safe `SendWrapper` /
//! `SendFuture`, so no `unsafe` is written here.

use async_trait::async_trait;
use http_body_util::BodyExt;
use worker::send::{SendFuture, SendWrapper};
use worker::{Fetch, Fetcher, Headers, Method, RequestInit, RequestRedirect};

use crate::http_client::{HttpClient, HttpClientError};

/// Where a request goes: the platform's own `fetch`, or a service binding to another Worker.
enum FetchTarget {
    Global,
    Binding(SendWrapper<Fetcher>),
}

/// `HttpClient` over workerd's fetch: Stripe and Mailpit over the global one, the identity issuer
/// over the `IDENTITY` service binding. A redirect is returned, never followed.
pub struct FetchHttpClient {
    target: FetchTarget,
}

impl FetchHttpClient {
    pub fn global() -> Self {
        Self {
            target: FetchTarget::Global,
        }
    }

    pub fn service_binding(binding: Fetcher) -> Self {
        Self {
            target: FetchTarget::Binding(SendWrapper::new(binding)),
        }
    }
}

fn request_init(parts: &http::request::Parts, body: &[u8]) -> RequestInit {
    let mut init = RequestInit::new();
    init.with_method(Method::from(parts.method.to_string()))
        .with_headers(Headers::from(&parts.headers))
        .with_redirect(RequestRedirect::Manual);
    if !body.is_empty() {
        init.with_body(Some(worker::js_sys::Uint8Array::from(body).into()));
    }
    init
}

async fn through_global_fetch(
    url: String,
    init: RequestInit,
) -> Result<http::Response<Vec<u8>>, HttpClientError> {
    let request = worker::Request::new_with_init(&url, &init).map_err(HttpClientError::unsent)?;
    let mut response = Fetch::Request(request)
        .send()
        .await
        .map_err(HttpClientError::unsent)?;
    let mut builder = http::Response::builder().status(response.status_code());
    for (name, value) in response.headers().entries() {
        builder = builder.header(name, value);
    }
    let body = response.bytes().await.map_err(HttpClientError::unsent)?;
    builder.body(body).map_err(HttpClientError::unsent)
}

async fn through_binding(
    binding: &Fetcher,
    url: String,
    init: RequestInit,
) -> Result<http::Response<Vec<u8>>, HttpClientError> {
    let response = binding
        .fetch(url, Some(init))
        .await
        .map_err(HttpClientError::unsent)?;
    let (parts, body) = response.into_parts();
    let bytes = body
        .collect()
        .await
        .map_err(HttpClientError::unsent)?
        .to_bytes();
    Ok(http::Response::from_parts(parts, bytes.to_vec()))
}

#[async_trait]
impl HttpClient for FetchHttpClient {
    async fn fetch(
        &self,
        request: http::Request<Vec<u8>>,
    ) -> Result<http::Response<Vec<u8>>, HttpClientError> {
        let target = &self.target;
        SendFuture::new(async move {
            let (parts, body) = request.into_parts();
            let init = request_init(&parts, &body);
            let url = parts.uri.to_string();
            match target {
                FetchTarget::Global => through_global_fetch(url, init).await,
                FetchTarget::Binding(binding) => through_binding(binding, url, init).await,
            }
        })
        .await
    }
}
