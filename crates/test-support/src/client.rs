//! A typed client over the served router, the `HttpApiClient.make(Api)` of the TS tests: it
//! builds each request from the contracts' endpoint table over omni-testing's in-memory client
//! and answers with the decoded success or the error response.

use axum::Router;
use axum::http::Method;
use contracts::TaggedApiError;
use contracts::endpoints::{self, Endpoint};
use omni_testing::http::{InMemoryClient, InMemoryRequest};
use serde::Serialize;
use serde::de::DeserializeOwned;

pub use omni_testing::http::RawResponse;

/// A response that was not a success: its status and raw body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorResponse {
    pub status: u16,
    pub body: String,
}

impl ErrorResponse {
    /// The body decoded as `E`, when the status and `_tag` are `E`'s.
    pub fn decode<E: TaggedApiError + DeserializeOwned>(&self) -> Option<E> {
        omni_testing::http::ErrorResponse {
            status: self.status,
            body: self.body.clone(),
        }
        .decode_tagged(E::TAG, E::STATUS)
    }
}

impl From<omni_testing::http::ErrorResponse> for ErrorResponse {
    fn from(error: omni_testing::http::ErrorResponse) -> Self {
        Self {
            status: error.status,
            body: error.body,
        }
    }
}

#[derive(Clone)]
pub struct ApiClient {
    client: InMemoryClient,
}

impl ApiClient {
    pub fn new(router: Router) -> Self {
        Self {
            client: InMemoryClient::new(router),
        }
    }

    /// A request to the endpoint `group.name` of the contracts' table.
    #[expect(
        clippy::panic,
        reason = "an endpoint the contracts do not declare is a broken test, not a result"
    )]
    pub fn endpoint(&self, group: &str, name: &str) -> ApiRequest {
        let label = format!("{group}.{name}");
        let Some(endpoint) = endpoints::find(group, name) else {
            panic!("{label}: no such endpoint in the contracts");
        };
        ApiRequest {
            request: self
                .client
                .request(method(endpoint), endpoint.path)
                .label(label),
        }
    }
}

fn method(endpoint: &Endpoint) -> Method {
    match endpoint.method {
        endpoints::Method::Get => Method::GET,
        endpoints::Method::Post => Method::POST,
        endpoints::Method::Put => Method::PUT,
        endpoints::Method::Delete => Method::DELETE,
    }
}

pub struct ApiRequest {
    request: InMemoryRequest,
}

impl ApiRequest {
    /// A request header, such as the `Cookie` or `Authorization` a browser or CLI sends.
    #[must_use]
    pub fn header(self, name: &str, value: impl Into<String>) -> Self {
        Self {
            request: self.request.header(name, value),
        }
    }

    #[must_use]
    pub fn path(self, key: &str, value: impl ToString) -> Self {
        Self {
            request: self.request.path(key, value),
        }
    }

    /// Form-encodes the fields of `params`, as `HttpApiClient` does with an endpoint's query.
    #[must_use]
    pub fn query(self, params: &impl Serialize) -> Self {
        Self {
            request: self.request.query(params),
        }
    }

    #[must_use]
    pub fn payload(self, payload: &impl Serialize) -> Self {
        Self {
            request: self.request.payload(payload),
        }
    }

    /// A body sent as is, with no content type: what a webhook sender posts for a signature check.
    #[must_use]
    pub fn raw_body(self, body: impl Into<String>) -> Self {
        Self {
            request: self.request.raw_body(body),
        }
    }

    /// The raw response: status and body.
    pub async fn send_raw(self) -> (u16, String) {
        self.request.send_raw().await
    }

    /// The whole response, headers included.
    pub async fn send_response(self) -> RawResponse {
        self.request.send_response().await
    }

    /// The decoded success body, or the error response.
    pub async fn send<T: DeserializeOwned>(self) -> Result<T, ErrorResponse> {
        self.request.send().await.map_err(ErrorResponse::from)
    }

    /// A void success (an empty 200), or the error response.
    pub async fn send_empty(self) -> Result<(), ErrorResponse> {
        self.request.send_empty().await.map_err(ErrorResponse::from)
    }
}
